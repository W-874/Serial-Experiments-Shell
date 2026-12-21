//! Bounded, nonblocking stream clients. The socket tracks client lifetime,
//! so a disconnected reader or key binding immediately loses demand.
use super::{
    App, Demand, Generic, Interest, LoopHandle, Mode, Module, PostAction, RegistrationToken, Shell,
};
use crate::{
    backend::{Feedback, Provider, Shortcut, Status},
    ipc::observe::{LIMIT, Operation, Query, TIMEOUT},
};
use rustix::net::sockopt::{set_socket_send_buffer_size, socket_peercred};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    time::Instant,
};

const MAX_CLIENTS: usize = 32;

#[derive(Default)]
pub(super) struct Readers {
    next: u64,
    clients: BTreeMap<u64, Client>,
}

struct Client {
    stream: UnixStream,
    token: RegistrationToken,
    deadline: Option<Instant>,
    input: Vec<u8>,
    query: Option<(Query, Module)>,
    last: Option<Value>,
    ticket: Option<(u64, u64)>,
}

fn send(mut stream: &UnixStream, id: u64, data: Value) -> bool {
    let mut response = data;
    response["v"] = json!(1);
    response["requestId"] = json!(id);
    let mut bytes = response.to_string().into_bytes();
    bytes.push(b'\n');
    // Disconnect a slow reader rather than queueing device state indefinitely.
    bytes.len() <= 4096 && stream.write(&bytes).is_ok_and(|n| n == bytes.len())
}
fn reject(stream: &UnixStream, id: u64, reason: &str) -> bool {
    send(stream, id, json!({"ok":false,"error":reason}));
    false
}
fn allowed(shell: &Shell, kind: Module) -> bool {
    shell.cfg.enabled(kind)
        && match kind {
            Module::Notifications | Module::Tray => shell.available(kind),
            _ => true,
        }
}

// Use only the same redacted, scalar data exported by the service diagnostics.
// No names, image data, commands, paths, auth requests or raw backend errors.
fn snapshot(shell: &Shell, kind: Module, topic: &str) -> Value {
    use Module::*;
    let state = shell.state();
    let mut result = if state.is_mock() {
        let mut fields = match kind {
            Audio => {
                json!({"volume":state.volume, "muted":state.muted, "outputs":state.outputs.len(),"apps":state.apps.len()})
            }
            Mic => json!({"micOn":state.mic_on}),
            Brightness => json!({"percent":state.brightness}),
            Battery => json!({"percent":state.battery,"charging":state.charging}),
            Network => {
                json!({"powered":state.wifi_on,"connected":state.network().is_some(),"count":state.networks.len()})
            }
            Bluetooth => {
                json!({"powered":state.bluetooth_on,"connected":state.devices.iter().any(|d|d.connected),"count":state.devices.len()})
            }
            Media => {
                json!({"hasTrack":state.track.is_some(),"playing":state.track.as_ref().is_some_and(|t|t.playing)})
            }
            Notifications => json!({"count":state.notifications.len(),"quiet":state.quiet}),
            Power => json!({"active":true}),
            PowerProfiles => json!({"active":state.mode.id(), "count":3, "degraded":false}),
            _ => json!({}),
        };
        fields["mode"] = json!("mock");
        fields["status"] = json!("ready");
        fields
    } else {
        let mut services = shell.diagnostics();
        let key = if kind == Mic { "audio" } else { topic };
        let mut fields = services[key].take();
        if fields["status"] != "ready" {
            fields = json!({"status":fields["status"]});
        } else if let Some(object) = fields.as_object_mut() {
            if kind == Mic {
                object.retain(|key, _| {
                    matches!(key.as_str(), "status" | "inputs" | "micOn" | "micVolume")
                });
            } else if kind == Audio {
                object.retain(|key, _| !matches!(key.as_str(), "inputs" | "micOn" | "micVolume"));
            }
        }
        fields["mode"] = services["mode"].take();
        fields
    };
    result["topic"] = json!(topic);
    result
}

impl Client {
    fn receive(&mut self) -> bool {
        let mut bytes = [0u8; LIMIT + 1];
        let len = match self.stream.read(&mut bytes) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return true,
            Ok(n) if n > 0 => n,
            _ => return false,
        };
        if self.query.is_some() || self.input.len() + len > LIMIT {
            return reject(&self.stream, 0, "invalid-frame");
        }
        self.input.extend_from_slice(&bytes[..len]);
        let Some(end) = self.input.iter().position(|b| *b == b'\n') else {
            return true;
        };
        if end + 1 != self.input.len() {
            return reject(&self.stream, 0, "invalid-frame");
        }
        let Ok(query) = serde_json::from_slice::<Query>(&self.input) else {
            return reject(&self.stream, 0, "invalid-frame");
        };
        let kind = match query.module() {
            Err(msg) => return reject(&self.stream, query.request_id, msg),
            Ok(kind) => kind,
        };
        self.query = Some((query, kind));
        self.deadline = Some(Instant::now() + TIMEOUT);
        true
    }

    fn key(&mut self, shell: &mut Shell, key: Shortcut, busy: &mut bool) -> bool {
        let query = &self.query.as_ref().unwrap().0;
        let id = query.request_id;
        let state = shell.state();
        if state.read_only() || shell.cfg.services.read_only {
            return reject(&self.stream, id, "read-only");
        }
        if *busy {
            return true;
        }
        let sys = state.system.as_deref();
        let health = sys.map(|sys| sys.health(key.provider()));
        let result = if let Some((ticket, generation)) = self.ticket {
            match shell.shortcut_result(key, ticket) {
                Some(Feedback::Success) => "acknowledged",
                Some(Feedback::Denied) => return reject(&self.stream, id, "denied"),
                Some(Feedback::Timeout) => return reject(&self.stream, id, "timeout"),
                Some(Feedback::Cancelled | Feedback::Stale) => {
                    return reject(&self.stream, id, "stale");
                }
                Some(_) => return reject(&self.stream, id, "failed"),
                None if health
                    .is_some_and(|h| h.revision == generation && h.status == Status::Ready) =>
                {
                    *busy = true;
                    return true;
                }
                None => return reject(&self.stream, id, "stale"),
            }
        } else {
            // On a cold start the sysfs snapshot can precede discovery of logind.
            if let Some(health) = health {
                match health.status {
                    Status::Ready
                        if key.provider() == Provider::Backlight
                            && sys.is_some_and(|s| !s.backlight.writable) =>
                    {
                        return true;
                    }
                    Status::Ready => {}
                    Status::Loading => return true,
                    Status::Unsupported => return reject(&self.stream, id, "unsupported"),
                    _ => return reject(&self.stream, id, "unavailable"),
                }
            }
            match shell.shortcut(key) {
                Err(reason) => return reject(&self.stream, id, reason),
                Ok(Some(ticket)) => {
                    self.ticket = Some((ticket, health.unwrap().revision));
                    *busy = true;
                    return true;
                }
                Ok(None) if health.is_none() => "simulated",
                Ok(None) => "unchanged",
            }
        };
        send(
            &self.stream,
            id,
            json!({"ok":true,"result":{"key":query.topic,"status":result}}),
        );
        false
    }

    fn update(
        &mut self,
        shell: &mut Shell,
        now: Instant,
        busy: &mut [bool; Provider::ALL.len()],
    ) -> bool {
        if self.deadline.is_some_and(|d| d <= now) {
            let id = self.query.as_ref().map_or(0, |(q, _)| q.request_id);
            return reject(&self.stream, id, "timeout");
        }
        let Some((query, kind)) = &self.query else {
            return true;
        };
        let id = query.request_id;
        if !allowed(shell, *kind) {
            return reject(&self.stream, id, "disabled");
        }
        if query.op == Operation::Key {
            let key = Shortcut::parse(&query.topic).expect("validated key");
            return self.key(shell, key, &mut busy[key.provider() as usize]);
        }
        let value = snapshot(shell, *kind, &query.topic);
        if self.last.is_none() && value["status"] == "loading" {
            return true;
        }
        if query.op == Operation::Get && value["status"] != "ready" {
            return reject(
                &self.stream,
                id,
                value["status"].as_str().unwrap_or("unavailable"),
            );
        }
        if self.last.as_ref() == Some(&value) {
            return true;
        }
        if !send(&self.stream, id, json!({"ok":true,"result":value})) {
            return false;
        }
        self.last = Some(value);
        self.deadline = None;
        query.op == Operation::Subscribe
    }
}

impl Readers {
    pub(super) fn install(
        handle: LoopHandle<'_, App>,
        listener: UnixListener,
    ) -> Result<(), String> {
        let weak = handle.downgrade();
        handle
            .insert_source(
                Generic::new(listener, Interest::READ, Mode::Level),
                move |_, listener, app| {
                    let Some(handle) = weak.upgrade() else {
                        return Ok(PostAction::Remove);
                    };
                    for _ in 0..MAX_CLIENTS {
                        let Ok((stream, _)) = listener.accept() else {
                            break;
                        };
                        if stream.set_nonblocking(true).is_err()
                            || !socket_peercred(&stream)
                                .is_ok_and(|c| c.uid == rustix::process::geteuid())
                        {
                            continue;
                        }
                        if app.readers.clients.len() >= MAX_CLIENTS {
                            reject(&stream, 0, "busy");
                            continue;
                        }
                        let _ = set_socket_send_buffer_size(&stream, 8192);
                        let Ok(source) = stream.try_clone() else {
                            continue;
                        };
                        let id = app.readers.next;
                        app.readers.next = id.wrapping_add(1);
                        let token = handle.insert_source(
                            Generic::new(source, Interest::READ, Mode::Level),
                            move |_, _, app| {
                                let Some(client) = app.readers.clients.get_mut(&id) else {
                                    return Ok(PostAction::Remove);
                                };
                                let keep = client.receive();
                                app.dirty |= client.query.is_some();
                                if keep {
                                    return Ok(PostAction::Continue);
                                }
                                app.readers.clients.remove(&id);
                                Ok(PostAction::Remove)
                            },
                        );
                        if let Ok(token) = token {
                            app.readers.clients.insert(
                                id,
                                Client {
                                    stream,
                                    token,
                                    deadline: Some(Instant::now() + TIMEOUT),
                                    input: Vec::new(),
                                    query: None,
                                    last: None,
                                    ticket: None,
                                },
                            );
                        }
                    }
                    Ok(PostAction::Continue)
                },
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub(super) fn demand(&self, shell: &Shell, demand: &mut Demand) {
        for client in self.clients.values() {
            if let Some((query, kind)) = &client.query
                && allowed(shell, *kind)
                && !(query.op == Operation::Key
                    && (shell.state().read_only() || shell.cfg.services.read_only))
            {
                demand.request(*kind, false);
            }
        }
    }
    pub(super) fn publish(
        &mut self,
        shell: &mut Shell,
        handle: LoopHandle<'_, App>,
        now: Instant,
    ) -> bool {
        let mut removed = false;
        // Finish submitted keys before accepting any more for that device.
        // A burst of relative volume changes must use the acknowledged levels.
        let mut busy = [false; Provider::ALL.len()];
        for submitted in [true, false] {
            self.clients.retain(|_, client| {
                if client.ticket.is_some() != submitted || client.update(shell, now, &mut busy) {
                    return true;
                }
                handle.remove(client.token);
                removed |= client.query.is_some();
                false
            });
        }
        removed
    }
    pub(super) fn close(&self) {
        for client in self.clients.values() {
            if let Some((q, _)) = &client.query {
                if q.op == Operation::Subscribe {
                    send(&client.stream, q.request_id, json!({"ok":true,"end":true}));
                } else {
                    reject(&client.stream, q.request_id, "cancelled");
                }
            }
        }
    }
    pub(super) fn len(&self) -> usize {
        self.clients.len()
    }
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.clients.values().filter_map(|c| c.deadline).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_reader_is_dropped_at_the_socket_limit() {
        let (source, _stalled) = UnixStream::pair().unwrap();
        set_socket_send_buffer_size(&source, 4096).unwrap();
        source.set_nonblocking(true).unwrap();
        let data = || json!({"ok":true,"result":{"topic":"audio","volume":1}});
        assert!(send(&source, 1, data()));
        assert!(
            (0..256).any(|_| !send(&source, 1, data())),
            "unbounded send queue"
        );
    }
}
