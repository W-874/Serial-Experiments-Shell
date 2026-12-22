//! Transient agents, installed only during a user-approved operation. Both
//! daemons can direct unrelated calls to a registered client. Reject those
//! calls without asking the user or retaining a copy of the request.
mod bluez;
mod reply;
#[cfg(test)]
mod tests;
mod wifi;

use super::{
    Bus, Feedback, Provider, Result,
    bus::method_call,
    prompt::{Answer, Challenge},
    radio::Call,
    revision,
};
use dbus::{
    Message,
    channel::{MatchingReceiver, Sender, Token},
    message::MatchRule,
    strings::BusName,
};
use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{sync::watch, task::JoinHandle};

type Path = dbus::Path<'static>;

const PROMPT_LIMIT: Duration = Duration::from_secs(60);
const OPERATION_LIMIT: Duration = Duration::from_secs(90);

pub(super) fn valid_input(challenge: &Challenge, text: &str) -> bool {
    reply::Expected::for_challenge(challenge).is_some_and(|expected| expected.valid(text))
}

/// Registration and the write are separate steps. The actor always returns
/// to its select loop after registration to process queued cancellation,
/// panel loss or identity changes before allowing the first poll of the write.
pub(super) struct Action<'a, T> {
    scope: Option<(&'a Bus, u64)>,
    register: Option<Call<'a, Guard>>,
    guard: Option<Guard>,
    rpc: Option<Call<'a, T>>,
    started: bool,
}

impl<T> Default for Action<'_, T> {
    fn default() -> Self {
        Self {
            scope: None,
            register: None,
            guard: None,
            rpc: None,
            started: false,
        }
    }
}

impl<'a, T> Action<'a, T> {
    pub(super) fn new(bus: &'a Bus, rpc: Call<'a, T>, register: Option<Call<'a, Guard>>) -> Self {
        Self {
            scope: register.as_ref().map(|_| (bus, bus.prompts.epoch())),
            register,
            rpc: Some(rpc),
            ..Self::default()
        }
    }

    /// Keep the target-bound lease for an explicitly authorized follow-up.
    /// The guard is already active and must not be armed twice.
    pub(super) fn follow_up(&mut self, rpc: Call<'a, T>) {
        debug_assert!(self.started && self.rpc.is_none());
        self.rpc = Some(rpc);
    }

    pub(super) fn pending(&self) -> bool {
        self.rpc.is_some()
    }

    pub(super) fn native(&self) -> bool {
        self.scope.is_some()
    }

    pub(super) fn expired(&self) -> bool {
        self.scope
            .is_some_and(|(bus, epoch)| bus.prompts.epoch() != epoch)
    }

    pub(super) fn started(&self) -> bool {
        self.started
    }

    /// The only call that can be awaited for rollback is one already sent.
    /// Dropping an unpolled call cannot initiate a new connection.
    pub(super) fn abort(&mut self) -> Option<Call<'a, T>> {
        let old = std::mem::take(self);
        if old.started { old.rpc } else { None }
    }

    pub(super) async fn progress(&mut self) -> Result<Option<T>> {
        if self.expired() {
            return Err(Feedback::Cancelled);
        }
        if let Some(registration) = self.register.as_mut() {
            self.guard = Some(registration.await?);
            self.register = None;
            return Ok(None);
        }
        let revoked = async {
            let Some(guard) = &self.guard else {
                return std::future::pending::<Feedback>().await;
            };
            if !guard.lease.current() {
                return Feedback::Cancelled;
            }
            let mut closed = guard.lease.closed.subscribe();
            let reason = closed.wait_for(Option::is_some).await;
            reason
                .ok()
                .and_then(|value| *value)
                .unwrap_or(Feedback::Cancelled)
        };
        tokio::select! {
            biased;
            error = revoked => Err(error),
            result = async {
                let Some(call) = self.rpc.as_mut() else {
                    return std::future::pending::<Result<T>>().await;
                };
                if !self.started && let Some(guard) = &self.guard {
                    guard.begin()?;
                }
                self.started = true;
                call.await
            } => {
                self.rpc = None;
                let value = result?;
                if let Some(guard) = &self.guard && guard.lease.provider == Provider::Bluetooth {
                    guard.bluetooth_completed()?;
                }
                Ok(Some(value))
            }
        }
    }
}

enum Target {
    Wifi(wifi::Target),
    Bluez { device: Path, endpoint: Path },
}

enum Request {
    Ask(Challenge, Option<Path>),
    Cancel(Option<Path>),
    Release,
}

struct Pending {
    token: u64,
    task: JoinHandle<()>,
    // Displays are acknowledged immediately and have no deferred reply.
    response: Option<reply::Response>,
}

#[derive(PartialEq)]
enum Phase {
    Registering,
    Armed,
    Ready,
    Closed,
}

struct State {
    phase: Phase,
    services_only: bool,
    listener: Option<Token>,
    profile: Option<Path>,
    pending: Option<Pending>,
}

struct Lease {
    bus: Bus,
    owner: String,
    label: String,
    provider: Provider,
    epoch: u64,
    target: Target,
    state: Mutex<State>,
    closed: watch::Sender<Option<Feedback>>,
}

/// Owned by the radio operation. Dropping the registration future, an active
/// guard, or the controller all tear down the same lease synchronously.
pub(super) struct Guard {
    lease: Arc<Lease>,
    occupied: &'static AtomicBool,
    expiry: JoinHandle<()>,
}

impl Guard {
    // Registration alone does not authorize prompts. Enable callbacks in the
    // very same poll that sends this operation's Pair or activation method.
    fn begin(&self) -> Result<()> {
        let mut state = self.lease.lock();
        if state.phase != Phase::Armed || !self.lease.current() {
            return Err(Feedback::Cancelled);
        }
        state.phase = Phase::Ready;
        Ok(())
    }

    pub(super) async fn network(
        bus: &Bus,
        owner: &str,
        uuid: String,
        ssid: Vec<u8>,
        sae: bool,
        label: String,
    ) -> Result<Self> {
        if !valid_uuid(&uuid) || !(1..=32).contains(&ssid.len()) {
            return Err(Feedback::Stale);
        }
        Self::start(
            bus,
            owner,
            label,
            Target::Wifi(wifi::Target { uuid, ssid, sae }),
        )
        .await
    }

    fn bluetooth_completed(&self) -> Result<()> {
        let mut state = self.lease.lock();
        // A daemon reply cannot stand in for an outstanding user decision.
        // Display-only passkeys, however, expire as soon as Pair completes.
        if state.pending.as_ref().is_some_and(|p| p.response.is_some()) {
            return Err(Feedback::Cancelled);
        }
        self.lease.cancel(&mut state, false);
        state.services_only = true;
        Ok(())
    }

    /// Only for an opted-in Pair or Connect. BlueZ may choose its first
    /// registered agent as the default even without RequestDefaultAgent.
    pub(super) async fn bluetooth(
        bus: &Bus,
        owner: &str,
        path: String,
        label: String,
        services_only: bool,
    ) -> Result<Self> {
        if !path.starts_with("/org/bluez/") || path.contains('\0') {
            return Err(Feedback::Stale);
        }
        let device = Path::new(path).map_err(|_| Feedback::Stale)?;
        let endpoint = Path::new(format!(
            "/org/serialexperiments/Shell/Agent/a{}",
            revision()
        ))
        .map_err(|_| Feedback::Failed)?;
        let guard = Self::start(bus, owner, label, Target::Bluez { device, endpoint }).await?;
        guard.lease.lock().services_only = services_only;
        Ok(guard)
    }

    async fn start(bus: &Bus, owner: &str, label: String, target: Target) -> Result<Self> {
        if !owner.starts_with(':') || owner.contains('\0') || BusName::new(owner).is_err() {
            return Err(Feedback::Stale);
        }

        // Both managers register by unique caller name. In particular an NM
        // Unregister has no identifier and could undo a concurrent operation.
        static WIFI: AtomicBool = AtomicBool::new(false);
        static BLUEZ: AtomicBool = AtomicBool::new(false);
        let (provider, occupied, path, interface) = match &target {
            Target::Wifi(_) => (
                Provider::Network,
                &WIFI,
                Path::from(wifi::AGENT_PATH),
                wifi::AGENT,
            ),
            Target::Bluez { endpoint, .. } => {
                (Provider::Bluetooth, &BLUEZ, endpoint.clone(), bluez::AGENT)
            }
        };
        let epoch = bus.prompts.epoch();
        if !bus.prompts.allows(provider) {
            return Err(Feedback::Cancelled);
        }
        let mut session = super::prompt::Foreground::acquire(bus).await?;
        if !bus.prompts.allows(provider) || bus.prompts.epoch() != epoch {
            return Err(Feedback::Cancelled);
        }
        if occupied.swap(true, Ordering::AcqRel) {
            return Err(Feedback::Denied);
        }

        let rule = MatchRule::new_method_call()
            .with_strict_sender(owner.to_owned())
            .with_path(path)
            .with_interface(interface);
        let lease = Arc::new(Lease {
            bus: bus.clone(),
            owner: owner.to_owned(),
            label,
            provider,
            epoch,
            target,
            closed: watch::channel(None).0,
            state: Mutex::new(State {
                phase: Phase::Registering,
                services_only: false,
                listener: None,
                profile: None,
                pending: None,
            }),
        });
        // Directed calls need only a local filter. Neither it nor the timeout
        // task holds the connection alive once the operation has ended.
        let weak = Arc::downgrade(&lease);
        let listener = bus.connection.start_receive(
            rule,
            Box::new(move |msg, _| weak.upgrade().is_some_and(|lease| lease.receive(msg))),
        );
        lease.lock().listener = Some(listener);
        let weak = Arc::downgrade(&lease);
        let expiry = tokio::task::spawn_local(async move {
            let reason = tokio::select! {
                _ = session.revoked() => Feedback::Cancelled,
                _ = tokio::time::sleep(OPERATION_LIMIT) => Feedback::Timeout,
            };
            if let Some(lease) = weak.upgrade() {
                lease.close(reason);
            }
        });
        let guard = Self {
            lease,
            occupied,
            expiry,
        };
        let result = match &guard.lease.target {
            Target::Wifi(_) => {
                let id = format!(
                    "org.serialexperiments.Shell.wifi.p{}a{}",
                    std::process::id(),
                    revision()
                );
                bus.call::<()>(
                    owner,
                    wifi::MANAGER_PATH,
                    wifi::MANAGER,
                    "RegisterWithCapabilities",
                    (id, 0u32),
                )
                .await
            }
            Target::Bluez { endpoint, .. } => {
                bus.call::<()>(
                    owner,
                    bluez::MANAGER_PATH,
                    bluez::MANAGER,
                    "RegisterAgent",
                    (endpoint, "KeyboardDisplay"),
                )
                .await
            }
        };
        {
            let mut state = guard.lease.lock();
            if state.phase != Phase::Registering {
                return Err(Feedback::Cancelled);
            }
            if let Err(error) = result {
                // An explicit refusal did not register anything. A timeout
                // can race a successful registration and still needs cleanup.
                if error != Feedback::Timeout {
                    state.phase = Phase::Closed;
                }
                return Err(error);
            }
            if !guard.lease.current() {
                return Err(Feedback::Cancelled);
            }
            state.phase = Phase::Armed;
        }
        Ok(guard)
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.expiry.abort();
        self.lease.close(Feedback::Cancelled);
        self.occupied.store(false, Ordering::Release);
    }
}

impl Lease {
    fn current(&self) -> bool {
        self.bus.prompts.allows(self.provider) && self.bus.prompts.epoch() == self.epoch
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn send(&self, message: Message) {
        let _ = self.bus.connection.send(message);
    }

    fn close(&self, reason: Feedback) {
        let mut state = self.lock();
        if let Some(listener) = state.listener.take() {
            self.bus.connection.stop_receive(listener);
        }
        if state.phase == Phase::Closed {
            return;
        }
        state.phase = Phase::Closed;
        self.closed.send_replace(Some(reason));
        self.cancel(&mut state, false);
        match &self.target {
            Target::Wifi(_) => {
                self.bus
                    .send_no_reply(&self.owner, wifi::MANAGER_PATH, wifi::MANAGER, "Unregister")
            }
            Target::Bluez { endpoint, .. } => self.bus.cleanup(method_call(
                &self.owner,
                bluez::MANAGER_PATH,
                bluez::MANAGER,
                "UnregisterAgent",
                (endpoint,),
            )),
        }
    }

    fn cancel(&self, state: &mut State, from_daemon: bool) {
        if let Some(pending) = state.pending.take() {
            pending.task.abort();
            self.bus.prompts.dismiss(pending.token);
            if let Some(response) = pending.response {
                self.send(response.cancel(from_daemon));
            }
        }
    }

    fn receive(self: &Arc<Self>, msg: Message) -> bool {
        let mut state = self.lock();
        if state.phase == Phase::Closed {
            return false;
        }
        // The match rule already enforces method-call type, unique sender,
        // object path and interface. Also require a unicast to this connection.
        if msg.destination() != Some(self.bus.connection.unique_name()) {
            return true;
        }
        let ready = state.phase == Phase::Ready && self.current();
        let request = match &self.target {
            Target::Wifi(target)
                if ready || msg.member().as_deref() == Some("CancelGetSecrets") =>
            {
                target.parse(&msg)
            }
            Target::Bluez { device, .. }
                if (ready
                    && (!state.services_only
                        || msg.member().as_deref() == Some("AuthorizeService")))
                    || matches!(msg.member().as_deref(), Some("Cancel" | "Release")) =>
            {
                bluez::parse(&msg, device)
            }
            _ => None,
        };
        match request {
            Some(Request::Release) => {
                // Release means BlueZ has already removed the registration.
                state.phase = Phase::Closed;
                state.listener = None;
                self.closed.send_replace(Some(Feedback::Cancelled));
                self.cancel(&mut state, true);
                self.ack(&msg);
                return false;
            }
            Some(Request::Cancel(profile))
                if state.pending.is_some() && state.profile == profile =>
            {
                self.cancel(&mut state, true);
                self.ack(&msg);
            }
            Some(Request::Ask(challenge, profile))
                if state.profile.is_none() || state.profile == profile =>
            {
                self.ask(&mut state, &msg, challenge, profile);
            }
            _ if !msg.get_no_reply() => self.send(reply::decline(&msg, self.provider)),
            _ => {}
        }
        true
    }

    fn ack(&self, msg: &Message) {
        if !msg.get_no_reply() {
            self.send(msg.method_return());
        }
    }

    fn ask(
        self: &Arc<Self>,
        state: &mut State,
        msg: &Message,
        challenge: Challenge,
        profile: Option<Path>,
    ) {
        let expected = reply::Expected::for_challenge(&challenge);
        if expected.is_some() && msg.get_no_reply() {
            return;
        }
        if state
            .pending
            .as_ref()
            .is_some_and(|pending| pending.response.is_some())
        {
            if !msg.get_no_reply() {
                self.send(reply::decline(msg, self.provider));
            }
            return;
        }
        // A fresh DisplayPasskey update or an actual decision may replace
        // this lease's own previous display. Never replace a pending decision.
        self.cancel(state, false);
        let response = expected.map(|kind| reply::Response::new(msg, self.provider, kind));
        let Ok((token, rx)) = self
            .bus
            .prompts
            .ask(self.provider, self.label.clone(), challenge)
        else {
            if let Some(response) = response {
                self.send(response.cancel(false));
            } else if !msg.get_no_reply() {
                self.send(reply::decline(msg, self.provider));
            }
            self.closed.send_replace(Some(Feedback::Cancelled));
            return;
        };
        if response.is_none() {
            self.ack(msg);
        }
        state.profile = profile;
        let weak = Arc::downgrade(self);
        let task = tokio::task::spawn_local(async move {
            let answer = match tokio::time::timeout(PROMPT_LIMIT, rx).await {
                Ok(Ok(answer)) => Ok(answer),
                Ok(Err(_)) => Err(Feedback::Cancelled),
                Err(_) => Err(Feedback::Timeout),
            };
            if let Some(lease) = weak.upgrade() {
                lease.finish(token, answer);
            }
        });
        state.pending = Some(Pending {
            token,
            task,
            response,
        });
    }

    fn finish(&self, token: u64, answer: Result<Answer>) {
        let mut state = self.lock();
        if state.phase != Phase::Ready
            || state
                .pending
                .as_ref()
                .is_none_or(|pending| pending.token != token)
        {
            return;
        }
        let Some(pending) = state.pending.take() else {
            return;
        };
        self.bus.prompts.dismiss(token);
        let reason = answer
            .as_ref()
            .err()
            .copied()
            .unwrap_or(Feedback::Cancelled);
        let answer = answer.ok().filter(|_| self.current());
        let rejected = if let Some(response) = pending.response {
            let message = response.finish(answer);
            let rejected = message.msg_type() == dbus::MessageType::Error;
            self.send(message);
            rejected
        } else {
            matches!(answer, None | Some(Answer::Rejected))
        };
        if rejected {
            drop(state);
            self.close(reason);
        }
    }
}

fn valid_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}
