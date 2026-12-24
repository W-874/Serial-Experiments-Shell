//! Optional session notification server. Never queue behind, replace, or
//! activate another desktop's service. Its history is private to that owner.
mod protocol;
mod store;
#[cfg(test)]
mod tests;

use super::{
    Bus, Request, Result, Service, Signals,
    bus::{self, DBUS, DBUS_PATH},
    revision,
};
use crate::{
    backend::{Command, Feedback, Notice, NoticeUrgency, NotificationsSnapshot, Status},
    config::NotificationConfig,
};
use dbus::{
    channel::{MatchingReceiver, Token},
    message::MatchRule,
};
use protocol::Call;
use std::{future::pending, sync::atomic::Ordering, time::Instant};
use store::Store;
use tokio::sync::mpsc;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const DO_NOT_QUEUE: u32 = 4;

pub(super) async fn run(
    service: &mut Service<NotificationsSnapshot>,
    bus: &Bus,
    _owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    if service.settings.borrow().read_only {
        return Err(Feedback::Denied);
    }
    // Subscribe first so a release during arbitration cannot be missed.
    signals.add(bus::owners(), None).await?;
    loop {
        if bus
            .owner(NAME)
            .await?
            .is_none_or(|owner| owner == *bus.connection.unique_name())
        {
            // A rapid disable/enable can reuse the session connection. Do
            // not mistake its previous ReleaseName signal for a new loss.
            // RequestName still resolves races with other desktops atomically.
            signals.discard_pending();
            let settings = *service.settings.borrow_and_update();
            if settings.read_only {
                return Err(Feedback::Denied);
            }
            let mut lease = Lease::install(bus, settings.notifications);
            lease.state.viewing(settings.panel);
            // The guard covers cancellation even before the RequestName
            // response arrives. The bus processes our ReleaseName in order.
            let (code,): (u32,) = bus
                .call(DBUS, DBUS_PATH, DBUS, "RequestName", (NAME, DO_NOT_QUEUE))
                .await?;
            match code {
                1 | 4 => return lease.serve(service, signals, settings.resume).await,
                3 => lease.release = false, // Another server won the race.
                _ => return Err(Feedback::Failed),
            }
        }
        service.tx.publish(
            revision(),
            Status::Unavailable,
            NotificationsSnapshot::default(),
            Feedback::Idle,
        );
        loop {
            let signal = signals.recv().await?;
            if let Ok((NAME, _, "")) = signal.read3::<&str, &str, &str>() {
                break;
            }
        }
    }
}

struct Lease<'a> {
    bus: &'a Bus,
    listener: Token,
    calls: mpsc::Receiver<Call>,
    release: bool,
    state: Store,
}

impl<'a> Lease<'a> {
    fn install(bus: &'a Bus, config: NotificationConfig) -> Self {
        let (tx, calls) = mpsc::channel(32);
        // Install before RequestName. A fast caller can send its first
        // Notify before this task wakes to see the acquisition reply.
        let listener = bus.connection.start_receive(
            MatchRule::new_method_call().with_path(PATH),
            Box::new(move |message, connection| {
                Call::receive(message, connection, &tx);
                true
            }),
        );
        bus.counts.matches.fetch_add(1, Ordering::Relaxed);
        Self {
            bus,
            listener,
            calls,
            release: true,
            state: Store::new(config),
        }
    }

    fn process_pending(&mut self, limit: usize) -> bool {
        let mut changed = false;
        for _ in 0..limit {
            let Ok(call) = self.calls.try_recv() else {
                break;
            };
            changed |= call.handle(&mut self.state, &self.bus.connection);
        }
        changed
    }

    async fn serve(
        &mut self,
        service: &mut Service<NotificationsSnapshot>,
        signals: &mut Signals,
        mut resume: u64,
    ) -> Result<()> {
        let mut feedback = Feedback::Idle;
        let mut publish = true;
        let mut reply = None;
        // Keep the bus responsive while the application handles activation.
        let (opened, mut results) = mpsc::channel(1);
        let mut opening = false;
        // One bounded lookup at a time. Theme misses never stall the bus.
        let (tx, mut rx) = mpsc::channel(1);
        let mut resolving = false;
        loop {
            protocol::flush(&mut self.state, &self.bus.connection);
            if publish {
                let snapshot = self.state.snapshot();
                if !resolving && let Some((key, names, desktop_id)) = self.state.next_lookup() {
                    let send = tx.clone();
                    resolving = true;
                    tokio::task::spawn_blocking(move || {
                        let images = names
                            .iter()
                            .map(|name| crate::icons::resolve(name, 32))
                            .collect();
                        let app = desktop_id
                            .as_deref()
                            .and_then(crate::launcher::NoticeApp::resolve);
                        let _ = send.blocking_send((key, images, app));
                    });
                }
                service.tx.publish_reply(
                    self.state.revision,
                    Status::Ready,
                    snapshot,
                    feedback,
                    reply.take(),
                );
            }
            publish = true;
            feedback = Feedback::Idle;
            let next = self.state.deadline();
            let timer = async {
                match next {
                    Some(at) => tokio::time::sleep_until(at.into()).await,
                    None => pending().await,
                }
            };
            tokio::select! {
                biased;
                event = signals.recv() => {
                    let event = event?;
                    if let Ok((NAME, old, _)) = event.read3::<&str, &str, &str>()
                        && old == &*self.bus.connection.unique_name()
                        && self.bus.owner(NAME).await?.as_deref() != Some(&*self.bus.connection.unique_name())
                    {
                        self.release = false;
                        return Err(Feedback::Stale);
                    }
                    publish = if let Ok((sender,_, ""))=event.read3::<&str,&str,&str>() {sender.starts_with(':') && self.state.departed(sender)}else{false};
                }
                changed = service.settings.changed() => {
                    if changed.is_err() { return Ok(()); }
                    let settings = *service.settings.borrow_and_update();
                    if settings.read_only { return Err(Feedback::Denied); }
                    self.state.viewing(settings.panel);
                    self.state.configure(settings.notifications, settings.resume != resume);
                    resume = settings.resume;
                }
                _ = timer => self.state.expire(Instant::now()),
                request = service.commands.recv() => {
                    let Some(request) = request else { return Ok(()); };
                    if service.tx.inbox.lock().epochs[service.tx.kind as usize] != service.tx.epoch {
                        return Err(Feedback::Cancelled);
                    }
                    // Apply already-delivered withdrawals and replacements
                    // before checking the revision of an indexed UI action.
                    self.process_pending(self.calls.len());
                    self.state.expire(Instant::now());
                    let ticket = request.ticket;
                    let token = service.tx.inbox.lock().activation.take_if(|(t,_)| *t == ticket).map(|(_,v)| v);
                    if let Command::OpenNoticeApp(key) = request.command {
                        if !opening && let Some(app) = self.state.app(key) {
                            opening = true;
                            let done = opened.clone();
                            tokio::task::spawn_blocking(move || {
                                let ok = app.open(token.as_deref());
                                let _ = done.blocking_send((ticket, key, ok));
                            });
                        } else {
                            feedback = Feedback::Stale;
                            reply = Some((ticket, feedback));
                        }
                    } else {
                        let i = self.state.events.len();
                        feedback = self.state.command(request).err().unwrap_or(Feedback::Success);
                        if let Some(token) = token && let Some((sender,id,store::Event::Action(_))) = self.state.events.get(i) {
                            self.state.events.insert(i,(sender.clone(),*id,store::Event::Activation(token)));
                        }
                        reply = Some((ticket, feedback));
                    }
                }
                Some((ticket, key, ok)) = results.recv() => {
                    opening = false;
                    feedback = if ok {
                        self.state.opened(key);
                        Feedback::Success
                    } else {
                        Feedback::Failed
                    };
                    reply = Some((ticket, feedback));
                }
                Some((generation,images,app))=rx.recv()=>{
                    resolving=false;
                    self.state.resolved(generation,images,app);
                }
                incoming = self.calls.recv() => {
                    let call = incoming.ok_or(Feedback::Stale)?;
                    publish = call.handle(&mut self.state, &self.bus.connection);
                    // Amortize history snapshots on bursts while still giving
                    // timers, commands and service teardown a turn.
                    publish |= self.process_pending(15);
                }
            }
        }
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.bus.connection.stop_receive(self.listener);
        self.bus.counts.matches.fetch_sub(1, Ordering::Relaxed);
        while let Ok(call) = self.calls.try_recv() {
            call.cancel(&self.bus.connection);
        }
        if self.release {
            self.state.clear(false);
            protocol::flush(&mut self.state, &self.bus.connection);
            self.bus.cleanup(bus::method_call(
                DBUS,
                DBUS_PATH,
                DBUS,
                "ReleaseName",
                (NAME,),
            ));
        }
    }
}
