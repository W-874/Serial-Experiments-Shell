//! BlueZ only receives user-initiated writes. The optional local agent is
//! scoped to one explicit pairing. Trust always requires a distinct confirmation.
use super::{
    Bus, Publisher, Request, Result, Service, Settings, Signals,
    agent::{Action, Guard},
    bus::PROPS,
    radio::{Call, Objects, Path, View, deadline},
};
use crate::{
    backend::{BluetoothSnapshot, Command, Device, DeviceKind, Feedback, Status, label},
    config::Module,
};
use bond::{Bond, Change, Edit};
use dbus::arg::{PropMap, Variant, prop_cast};
use std::time::Duration;
use tokio::time::{Instant, sleep};

mod bond;
#[cfg(test)]
mod tests;

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const DISCOVERY: Duration = Duration::from_secs(12);

fn keep(interface: &str, key: &str) -> bool {
    match interface {
        ADAPTER => matches!(key, "Powered" | "Address"),
        DEVICE => matches!(
            key,
            "Adapter"
                | "Address"
                | "AddressType"
                | "Alias"
                | "Name"
                | "Icon"
                | "Class"
                | "Paired"
                | "Trusted"
                | "Connected"
        ),
        BATTERY => key == "Percentage",
        _ => false,
    }
}

fn device_kind(props: &PropMap) -> DeviceKind {
    let icon = prop_cast::<String>(props, "Icon").map(String::as_str);
    let class = prop_cast::<u32>(props, "Class").copied().unwrap_or(0);
    match icon {
        Some("audio-headset" | "audio-headphones") => DeviceKind::Headphones,
        Some("audio-speakers" | "audio-speaker") => DeviceKind::Speaker,
        Some("input-keyboard") => DeviceKind::Keyboard,
        Some("phone") => DeviceKind::Phone,
        _ => match class & 0x1f00 {
            0x0200 => DeviceKind::Phone,
            0x0400 if matches!(class & 0xfc, 0x04 | 0x08 | 0x18) => DeviceKind::Headphones,
            0x0400 if class & 0xfc == 0x14 => DeviceKind::Speaker,
            0x0500 if class & 0x40 != 0 => DeviceKind::Keyboard,
            _ => DeviceKind::Other,
        },
    }
}

fn device_name(props: &PropMap) -> String {
    // BlueZ falls back to an address for unnamed peers. Avoid presenting
    // this identifier as a name, including its dash-separated variant.
    ["Alias", "Name"]
        .into_iter()
        .filter_map(|key| prop_cast::<String>(props, key))
        .map(|name| label(name.trim()))
        .find(|name| {
            !name.is_empty()
                && !(name.len() == 17
                    && name.bytes().enumerate().all(|(i, c)| {
                        if i % 3 == 2 {
                            matches!(c, b':' | b'-')
                        } else {
                            c.is_ascii_hexdigit()
                        }
                    }))
        })
        .unwrap_or_else(|| "未命名设备".into())
}

#[derive(Default, PartialEq)]
struct Targets {
    adapter: Option<Path>,
    powered: bool,
    devices: Vec<Target>,
}

#[derive(PartialEq)]
struct Target {
    path: Path,
    paired: bool,
    connected: bool,
    // A change of bond identity invalidates even an identically named row.
    bond: Option<Bond>,
    trusted: Option<bool>,
}

fn snapshot(cache: &Objects, previous: &Targets, panel: bool) -> (Targets, BluetoothSnapshot) {
    // The UI has one adapter switch. Prefer a powered controller on initial
    // discovery, then keep controlling that same adapter until unplugged.
    let selected = previous
        .adapter
        .as_ref()
        .and_then(|path| Some((path, cache.get(path, ADAPTER)?)))
        .or_else(|| {
            cache
                .iter(ADAPTER)
                .min_by_key(|(_, p)| prop_cast(p, "Powered") != Some(&true))
        });
    let Some((adapter, controller)) = selected else {
        return Default::default();
    };
    let powered = prop_cast(controller, "Powered") == Some(&true);
    let mut devices = Vec::new();
    for (path, props) in cache.iter(DEVICE) {
        if prop_cast(props, "Adapter") != Some(adapter) {
            continue;
        }
        let paired = prop_cast(props, "Paired") == Some(&true);
        let connected = powered && prop_cast(props, "Connected") == Some(&true);
        if !paired && !connected && !panel {
            continue;
        }
        let battery = cache
            .property::<u8>(path, BATTERY, "Percentage")
            .copied()
            .filter(|value| *value <= 100);
        devices.push((
            Target {
                path: path.clone(),
                paired,
                connected,
                bond: Bond::paired(adapter, controller, path, props),
                trusted: prop_cast(props, "Trusted").copied(),
            },
            Device {
                name: device_name(props),
                kind: device_kind(props),
                battery,
                paired,
                trusted: prop_cast(props, "Trusted") == Some(&true),
                connected,
            },
        ));
    }
    devices.sort_by(|(_, a), (_, b)| {
        (!a.connected, !a.paired, &a.name).cmp(&(!b.connected, !b.paired, &b.name))
    });
    let (ids, devices): (Vec<_>, _) = devices.into_iter().take(128).unzip();
    let mut details = crate::backend::BluetoothDetails::default();
    for (i, target) in ids.iter().enumerate().filter(|(_, d)| d.bond.is_some()) {
        if target.trusted.is_some() {
            details.can_set_trust.push(i);
        }
        if !target.connected {
            details.can_remove.push(i);
        }
    }
    (
        Targets {
            adapter: Some(adapter.clone()),
            powered,
            devices: ids,
        },
        BluetoothSnapshot {
            details,
            bluetooth_on: powered,
            devices,
        },
    )
}

/// Discovery sessions belong to the D-Bus connection, which outlives this
/// adapter. Release only our own session, even if the supervisor drops run().
struct Discovery<'a> {
    bus: &'a Bus,
    owner: &'a str,
    path: &'a str,
    armed: bool,
}

impl Drop for Discovery<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.bus
                .send_no_reply(self.owner, self.path, ADAPTER, "StopDiscovery");
        }
    }
}

async fn discover(bus: &Bus, owner: &str, path: &str) -> Result<()> {
    let mut session = Discovery {
        bus,
        owner,
        path,
        armed: true,
    };
    if let Err(error) = bus
        .call::<()>(owner, path, ADAPTER, "StartDiscovery", ())
        .await
    {
        // A timed out request may still have been accepted by BlueZ.
        session.armed = error == Feedback::Timeout;
        return Err(error);
    }
    sleep(DISCOVERY).await;
    bus.call::<()>(owner, path, ADAPTER, "StopDiscovery", ())
        .await?;
    session.armed = false;
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Goal {
    Discovery,
    Power(bool),
    Connection(bool),
    Pair,
    Edit(Edit),
}

impl Goal {
    fn feedback(self) -> Feedback {
        match self {
            Self::Discovery => Feedback::Scanning,
            Self::Power(_) | Self::Edit(_) => Feedback::Applying,
            Self::Connection(true) | Self::Pair => Feedback::Connecting,
            Self::Connection(false) => Feedback::Disconnecting,
        }
    }

    fn timeout(self) -> Duration {
        Duration::from_secs(match self {
            Self::Pair => 90,
            Self::Power(_) => 8,
            Self::Edit(_) => 12,
            Self::Discovery | Self::Connection(_) => 25,
        })
    }

    async fn execute(
        self,
        bus: &Bus,
        owner: &str,
        path: Path,
        adapter: Path,
        tx: &Publisher<BluetoothSnapshot>,
    ) -> Result<()> {
        let method = match self {
            Self::Discovery => return discover(bus, owner, &path).await,
            Self::Power(on) => {
                return bus
                    .call(
                        owner,
                        &path,
                        PROPS,
                        "Set",
                        (ADAPTER, "Powered", Variant(on)),
                    )
                    .await;
            }
            Self::Connection(true) => "Connect",
            Self::Connection(false) => "Disconnect",
            Self::Pair => "Pair",
            Self::Edit(edit) => return edit.execute(bus, owner, adapter, path, tx).await,
        };
        bus.call_timeout(owner, &path, DEVICE, method, (), self.timeout())
            .await
    }
}

struct Operation {
    goal: Goal,
    path: Path,
    adapter: Path,
    due: Instant,
    revision: u64,
}

impl Operation {
    fn new(
        view: &View<BluetoothSnapshot, Targets>,
        settings: Settings,
        request: Request,
    ) -> Result<Self> {
        if settings.read_only {
            return Err(Feedback::Denied);
        }
        if request.revision != view.revision {
            return Err(Feedback::Stale);
        }
        let ids = &view.targets;
        let adapter = ids.adapter.clone().ok_or(Feedback::Stale)?;
        let mut path = adapter.clone();
        let goal = match request.command {
            Command::Bluetooth => Goal::Power(!ids.powered),
            Command::Scan(Module::Bluetooth) if settings.panel && ids.powered => Goal::Discovery,
            Command::ToggleDevice(i)
            | Command::Pair(i)
            | Command::Trust(i)
            | Command::Remove(i)
                if ids.powered =>
            {
                let target = ids.devices.get(i).ok_or(Feedback::Stale)?;
                path = target.path.clone();
                match request.command {
                    Command::ToggleDevice(_) if target.paired => {
                        Goal::Connection(!target.connected)
                    }
                    Command::Remove(_) if settings.panel && target.paired && !target.connected => {
                        Goal::Edit(Edit::new(
                            target.bond.ok_or(Feedback::Stale)?,
                            Change::Remove,
                        ))
                    }
                    Command::Trust(_) if settings.panel && target.paired => {
                        let desired = !target.trusted.ok_or(Feedback::Stale)?;
                        Goal::Edit(Edit::new(
                            target.bond.ok_or(Feedback::Stale)?,
                            Change::SetTrust(desired),
                        ))
                    }
                    Command::Pair(_)
                        if !target.paired
                            && settings.panel
                            && (settings.native_agent || settings.external_agents) =>
                    {
                        Goal::Pair
                    }
                    Command::Pair(_) if !settings.native_agent && !settings.external_agents => {
                        return Err(Feedback::AgentRequired);
                    }
                    _ => return Err(Feedback::Stale),
                }
            }
            _ => return Err(Feedback::Stale),
        };
        Ok(Self {
            goal,
            path,
            adapter,
            due: Instant::now() + goal.timeout(),
            revision: request.revision,
        })
    }

    // Method completion acknowledges a request. Only a property change
    // confirms the new state, and it may precede the method's reply.
    fn observed(&mut self, cache: &Objects, pending: bool, started: bool) -> Option<Feedback> {
        if matches!(self.goal, Goal::Pair | Goal::Connection(true)) {
            let adapter = cache.property::<Path>(&self.path, DEVICE, "Adapter");
            if adapter != Some(&self.adapter)
                || cache.property(&self.adapter, ADAPTER, "Powered") != Some(&true)
            {
                return Some(Feedback::Stale);
            }
        }
        let (interface, key, expected) = match self.goal {
            Goal::Discovery => (ADAPTER, "Powered", true),
            Goal::Power(on) => (ADAPTER, "Powered", on),
            Goal::Connection(on) => (DEVICE, "Connected", on),
            Goal::Pair => (DEVICE, "Paired", true),
            Goal::Edit(ref mut edit) => {
                return edit.observed(cache, &self.adapter, &self.path, pending, started);
            }
        };
        let Some(value) = cache.property::<bool>(&self.path, interface, key) else {
            return Some(Feedback::Stale);
        };
        if self.goal == Goal::Discovery && !value {
            Some(Feedback::Cancelled)
        } else {
            (!pending && *value == expected).then_some(Feedback::Success)
        }
    }

    fn action<'a>(
        &self,
        bus: &'a Bus,
        owner: &'a str,
        cache: &Objects,
        settings: Settings,
        tx: &'a Publisher<BluetoothSnapshot>,
    ) -> Result<Action<'a, ()>> {
        let register: Option<Call<'a, Guard>> = if self.goal == Goal::Pair && settings.native_agent
        {
            let peer = cache.get(&self.path, DEVICE).ok_or(Feedback::Stale)?;
            Some(Box::pin(Guard::bluetooth(
                bus,
                owner,
                self.path.to_string(),
                device_name(peer),
            )))
        } else {
            None
        };
        Ok(Action::new(
            bus,
            Box::pin(
                self.goal
                    .execute(bus, owner, self.path.clone(), self.adapter.clone(), tx),
            ),
            register,
        ))
    }
}

// CancelPairing and Disconnect apply to the whole device. BlueZ does not
// expose an operation token proving a pending request is ours. Stop waiting,
// reject our outstanding challenge, and unregister without risking another
// client's bond or link. Explicit disconnect remains a separate user action.
fn abort(op: &mut Option<Operation>, action: &mut Action<'_, ()>) {
    *action = Action::default();
    *op = None;
}

pub(super) async fn run(
    service: &mut Service<BluetoothSnapshot>,
    bus: &Bus,
    owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let mut settings = *service.settings.borrow_and_update();
    let mut cache = Objects::load(bus, owner, "/", keep).await?;
    let mut view = View::new();
    let mut feedback = Feedback::Idle;
    let mut op: Option<Operation> = None;
    let mut action = Action::default();
    let mut dirty = true;
    loop {
        if let Some(done) = op.as_mut().and_then(|p| {
            if !action.started()
                && p.goal == Goal::Pair
                && cache.property(&p.path, DEVICE, "Paired") != Some(&false)
            {
                Some(Feedback::Stale)
            } else {
                p.observed(&cache, action.pending(), action.started())
            }
        }) {
            feedback = done;
            abort(&mut op, &mut action);
        }
        if dirty {
            let (targets, data) = snapshot(&cache, &view.targets, settings.panel);
            let status = if targets.adapter.is_some() {
                Status::Ready
            } else {
                Status::Unsupported
            };
            if view.update(targets, data, status, feedback) {
                service
                    .tx
                    .publish(view.revision, status, view.data.clone(), feedback);
            }
        }
        dirty = true;
        // A fresh read can race hotplug, a reordered list, or a closing
        // panel. Re-enter the biased select before polling the write.
        if let Some(p) = &op
            && let Goal::Edit(edit) = p.goal
            && edit.before_write(action.started())
            && (!settings.panel || settings.read_only || p.revision != view.revision)
        {
            abort(&mut op, &mut action);
            feedback = if settings.panel {
                Feedback::Stale
            } else {
                Feedback::Cancelled
            };
            continue;
        }
        tokio::select! {
            // Process queued cancellation and hotplug before dispatch.
            biased;
            _ = deadline(op.as_ref().map(|p| p.due)) => {
                abort(&mut op, &mut action);
                feedback = Feedback::Timeout;
            }
            changed = service.settings.changed() => {
                if changed.is_err() {
                    return Ok(());
                }
                let next = *service.settings.borrow_and_update();
                if next.resume != settings.resume {
                    abort(&mut op, &mut action);
                    feedback = Feedback::Idle;
                    view = View::new();
                    cache = Objects::load(bus, owner, "/", keep).await?;
                }
                settings = next;
                if action.expired() || (action.native() && (!settings.native_agent || !settings.panel || settings.read_only))
                    || (!settings.panel && op.as_ref().is_some_and(|p| p.goal == Goal::Discovery)) {
                    abort(&mut op, &mut action);
                    feedback = Feedback::Cancelled;
                } else if !settings.panel && op.is_none() {
                    feedback = Feedback::Idle;
                }
            }
            event = signals.recv() => {
                dirty = cache.update(bus, owner, &event?).await?;
            }
            request = service.commands.recv() => {
                let Some(request) = request else { return Ok(()) };
                if let Some(p) = &op {
                    if request.command == Command::Cancel(Module::Bluetooth)
                        && (request.revision == p.revision || request.revision == view.revision)
                    {
                        abort(&mut op, &mut action);
                        feedback = Feedback::Cancelled;
                    }
                } else if request.command != Command::Cancel(Module::Bluetooth) {
                    match Operation::new(&view, settings, request).and_then(|next| {
                        let call = next.action(bus, owner, &cache, settings, &service.tx)?;
                        Ok((next, call))
                    }) {
                        Ok((next, call)) => {
                            feedback = next.goal.feedback();
                            action = call;
                            op = Some(next);
                        }
                        Err(error) => feedback = error,
                    }
                }
            }
            result = action.progress() => {
                match result {
                    Err(error) => {
                        abort(&mut op, &mut action);
                        feedback = error;
                    }
                    Ok(Some(())) => {
                        if let Some(p) = &mut op
                            && let Goal::Edit(edit) = &mut p.goal
                            && edit.checked()
                        {
                            action = p.action(bus, owner, &cache, settings, &service.tx)?;
                        }
                    }
                    Ok(None) => {}
                }
            }
        }
    }
}
