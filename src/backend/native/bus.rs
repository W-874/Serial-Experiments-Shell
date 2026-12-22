//! One lazy connection per bus. Subscriptions belong to the consuming adapter,
//! not the connection. Dropping a reader also unregisters outstanding replies.
use super::{Feedback, Inbox, Result, prompt::Prompts, resume};
use dbus::{
    Message,
    arg::{AppendAll, ReadAll},
    channel::{Channel, MatchingReceiver, Sender, Token},
    message::MatchRule,
    nonblock::{NonblockReply, SyncConnection},
};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch};

pub const DBUS: &str = "org.freedesktop.DBus";
pub const DBUS_PATH: &str = "/org/freedesktop/DBus";
pub const PROPS: &str = "org.freedesktop.DBus.Properties";
pub const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
pub const LOGIN: &str = "org.freedesktop.login1";
pub const LOGIN_PATH: &str = "/org/freedesktop/login1";
const TIMEOUT: Duration = Duration::from_secs(4);
const NO_OWNER: &str = "org.freedesktop.DBus.Error.NameHasNoOwner";

pub(super) fn failure(error: &dbus::Error) -> Feedback {
    let code = error.name().unwrap_or_default();
    match code.rsplit('.').next() {
        Some(
            "AccessDenied"
            | "AuthFailed"
            | "NotAuthorized"
            | "NotPermitted"
            | "PermissionDenied"
            | "InteractiveAuthorizationRequired"
            | "PermissionDeniedByPolicy"
            | "AuthenticationRejected",
        ) => Feedback::Denied,
        Some("NoReply" | "Timeout" | "TimedOut" | "AuthenticationTimeout") => Feedback::Timeout,
        Some("UnknownObject" | "NameHasNoOwner" | "ServiceUnknown" | "Disconnected") => {
            Feedback::Stale
        }
        Some("Canceled" | "Cancelled" | "AuthenticationCanceled") => Feedback::Cancelled,
        Some("NoSecrets" | "AgentNotAvailable") => Feedback::AgentRequired,
        _ => Feedback::Failed,
    }
}

#[derive(Default)]
pub(super) struct Counts {
    pub matches: AtomicUsize,
    pub calls: AtomicUsize,
    pub reconnects: AtomicUsize,
    pub connections: AtomicUsize,
}

/// A guard covers all exit paths, including cancellation by select! or task drop.
struct Count<'a>(&'a AtomicUsize);

impl<'a> Count<'a> {
    fn new(value: &'a AtomicUsize) -> Self {
        value.fetch_add(1, Ordering::Relaxed);
        Self(value)
    }
}
impl Drop for Count<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Clone)]
pub(super) struct Bus {
    pub connection: Arc<SyncConnection>,
    pub prompts: Arc<Prompts>,
    pub counts: Arc<Counts>,
}

// Opening the first shared connection is an in-flight observation. Do not
// report "unavailable" to a one-shot reader until an attempt has failed.
#[derive(Clone)]
pub(super) enum ConnectionState {
    Opening,
    Offline,
    Online(Bus),
}
pub(super) type Link = watch::Receiver<ConnectionState>;
type Supply = watch::Sender<ConnectionState>;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    System,
    Session,
}

impl Kind {
    fn address(self) -> Option<String> {
        let value = match self {
            Self::System => std::env::var("DBUS_SYSTEM_BUS_ADDRESS")
                .unwrap_or_else(|_| "unix:path=/run/dbus/system_bus_socket".into()),
            Self::Session => std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().or_else(|| {
                let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;
                runtime
                    .starts_with('/')
                    .then(|| format!("unix:path={runtime}/bus"))
            })?,
        };
        // No autolaunch helper, remote address or secondary fallback.
        (value.starts_with("unix:") && !value.contains(';')).then_some(value)
    }

    fn open(self) -> Option<Channel> {
        let mut channel = Channel::open_private(&self.address()?).ok()?;
        channel.register().ok()?;
        Some(channel)
    }
}

/// Session controls and resume events must agree on the current logind
/// owner. A live system bus alone is insufficient for brightness control.
#[derive(Clone)]
pub(super) struct Login {
    pub bus: Bus,
    pub owner: String,
    pub token: u64,
}

#[derive(Clone)]
pub(super) struct Pool {
    prompts: Arc<Prompts>,
    pub login: watch::Sender<Option<Login>>,
    inbox: Arc<Inbox>,
    drivers: Rc<RefCell<[Weak<Supply>; 2]>>,
    pub counts: Arc<Counts>,
}

impl Pool {
    pub fn new(counts: Arc<Counts>, prompts: Arc<Prompts>, inbox: Arc<Inbox>) -> Self {
        Self {
            prompts,
            drivers: Default::default(),
            inbox,
            counts,
            login: watch::channel(None).0,
        }
    }

    pub fn get(&mut self, kind: Kind) -> Link {
        let mut drivers = self.drivers.borrow_mut();
        let slot = &mut drivers[kind as usize];
        if let Some(driver) = slot.upgrade() {
            return driver.subscribe();
        }
        let (tx, rx) = watch::channel(ConnectionState::Opening);
        let tx = Rc::new(tx);
        *slot = Rc::downgrade(&tx);
        let pool = self.clone();
        tokio::task::spawn_local(async move {
            tokio::select! {
                biased;
                _ = tx.closed() => {}
                _ = drive(kind, &tx, &pool) => {}
            }
        });
        rx
    }
}

#[derive(Default)]
pub(super) struct Backoff(u32);

impl Backoff {
    pub async fn wait(&mut self, counts: &Counts) {
        let _count = Count::new(&counts.reconnects);
        let seconds = (1u64 << self.0).min(60);
        self.0 = (self.0 + 1).min(6);
        tokio::time::sleep(Duration::from_secs(seconds)).await;
    }
}

async fn drive(kind: Kind, tx: &Supply, pool: &Pool) {
    let counts = &pool.counts;
    let mut delay = Backoff::default();
    loop {
        // libdbus' initial connect + Hello can block. Neither the UI nor the
        // other providers should have to wait for a bus to come online.
        let channel = tokio::task::spawn_blocking(move || kind.open()).await;
        if let Ok(Some(channel)) = channel
            && let Ok((driver, connection)) =
                dbus_tokio::connection::from_channel::<SyncConnection>(channel)
        {
            let _count = Count::new(&counts.connections);
            connection.set_signal_match_mode(true);
            let bus = Bus {
                prompts: pool.prompts.clone(),
                connection,
                counts: counts.clone(),
            };
            tx.send_replace(ConnectionState::Online(bus.clone()));
            let since = std::time::Instant::now();
            // Observe logind only for the life of an already-needed system
            // connection. The observer never keeps a Link alive itself.
            tokio::select! {
                _ = driver => {}
                _ = resume::system(&bus, &pool.login, &pool.inbox), if matches!(kind, Kind::System) => {}
            }
            if since.elapsed() >= Duration::from_secs(10) {
                delay = Backoff::default();
            }
        }
        tx.send_if_modified(|connection| {
            if matches!(connection, ConnectionState::Offline) {
                return false;
            }
            *connection = ConnectionState::Offline;
            true
        });
        delay.wait(counts).await;
    }
}

struct Reply<'a>(&'a SyncConnection, Token);
impl Drop for Reply<'_> {
    fn drop(&mut self) {
        self.0.cancel_reply(self.1);
    }
}

pub(super) fn method_call(
    destination: &str,
    path: &str,
    interface: &str,
    method: &str,
    args: impl AppendAll,
) -> std::result::Result<Message, dbus::Error> {
    let mut message = Message::new_method_call(destination, path, interface, method)
        .map_err(|_| dbus::Error::new_failed("invalid method address"))?;
    message.set_auto_start(false);
    message.append_all(args);
    Ok(message)
}

impl Bus {
    pub(super) async fn request<R: ReadAll>(
        &self,
        message: Message,
        duration: Duration,
    ) -> std::result::Result<R, dbus::Error> {
        let _count = Count::new(&self.counts.calls);
        let target = message
            .destination()
            .ok_or_else(|| dbus::Error::new_failed("missing destination"))?
            .to_string();
        let (tx, rx) = oneshot::channel();
        let token = self
            .connection
            .send_with_reply(
                message,
                Box::new(move |reply, _| {
                    let _ = tx.send(reply);
                }),
            )
            .map_err(|()| dbus::Error::new_failed("send failed"))?;
        let _reply = Reply(&self.connection, token);
        let reply = tokio::time::timeout(duration, rx)
            .await
            .map_err(|_| dbus::Error::new_custom("org.freedesktop.DBus.Error.Timeout", "timeout"))?
            .map_err(|_| dbus::Error::new_failed("connection closed"))?;
        let error = reply.msg_type() == dbus::MessageType::Error;
        if !matches!(
            reply.msg_type(),
            dbus::MessageType::MethodReturn | dbus::MessageType::Error
        ) || !reply
            .sender()
            .is_some_and(|name| *name == target || error && &*name == DBUS)
        {
            return Err(dbus::Error::new_failed("unexpected reply origin"));
        }
        reply.read_all()
    }

    pub async fn call_raw<R: ReadAll>(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: impl AppendAll,
    ) -> std::result::Result<R, dbus::Error> {
        self.request(
            method_call(destination, path, interface, method, args)?,
            TIMEOUT,
        )
        .await
    }

    pub async fn call<R: ReadAll>(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: impl AppendAll,
    ) -> Result<R> {
        self.call_raw(destination, path, interface, method, args)
            .await
            .map_err(|e| failure(&e))
    }

    pub async fn call_timeout<R: ReadAll>(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: impl AppendAll,
        timeout: Duration,
    ) -> Result<R> {
        let message =
            method_call(destination, path, interface, method, args).map_err(|e| failure(&e))?;
        self.request(message, timeout)
            .await
            .map_err(|e| failure(&e))
    }

    pub(super) fn cleanup(&self, message: std::result::Result<Message, dbus::Error>) {
        if let Ok(mut message) = message {
            message.set_no_reply(true);
            let _ = self.connection.send(message);
        }
    }

    pub fn send_no_reply(&self, destination: &str, path: &str, interface: &str, method: &str) {
        self.cleanup(method_call(destination, path, interface, method, ()));
    }

    pub async fn owner(&self, name: &str) -> Result<Option<String>> {
        match self
            .call_raw::<(String,)>(DBUS, DBUS_PATH, DBUS, "GetNameOwner", (name,))
            .await
        {
            Ok((unique,)) if unique.starts_with(':') => Ok(Some(unique)),
            Ok(_) => Err(Feedback::Stale),
            Err(e) if e.name() == Some(NO_OWNER) => Ok(None),
            Err(e) => Err(failure(&e)),
        }
    }

    pub async fn watch_owner(&self, name: &'static str) -> Result<Signals> {
        let mut signals = Signals::new(self);
        signals.add(owners(), Some(Arg::Exact(name))).await?;
        Ok(signals)
    }
}

pub(super) fn owners() -> MatchRule<'static> {
    MatchRule::new_signal(DBUS, "NameOwnerChanged")
        .with_path(DBUS_PATH)
        .with_strict_sender(DBUS)
}

#[derive(Clone, Copy)]
pub(super) enum Arg {
    Exact(&'static str),
    Namespace(&'static str),
}

impl Arg {
    fn matches(self, value: &str) -> bool {
        match self {
            Self::Exact(name) => name == value,
            Self::Namespace(name) => {
                name == value || value.strip_prefix(name).is_some_and(|s| s.starts_with('.'))
            }
        }
    }
}

/// AddMatch filters broadcasts on the wire. MatchRule and the argument check
/// repeat that filtering locally for unicast traffic and shared connections.
pub(super) struct Signals {
    bus: Bus,
    rules: Vec<Subscription>,
    incoming: mpsc::Receiver<Message>,
    tx: mpsc::Sender<Message>,
    overflow: Arc<AtomicBool>,
}

impl Signals {
    pub fn new(bus: &Bus) -> Self {
        let (tx, incoming) = mpsc::channel(128);
        Self {
            bus: bus.clone(),
            rules: Vec::new(),
            incoming,
            tx,
            overflow: Arc::default(),
        }
    }

    pub async fn add(&mut self, rule: MatchRule<'static>, arg: Option<Arg>) -> Result<()> {
        let mut text = rule.match_str();
        match arg {
            None => {}
            Some(Arg::Exact(name)) => text.push_str(&format!(",arg0='{name}'")),
            Some(Arg::Namespace(name)) => text.push_str(&format!(",arg0namespace='{name}'")),
        }
        let rule = self
            .install(rule, text, move |message| {
                arg.is_none_or(|filter| message.get1::<&str>().is_some_and(|s| filter.matches(s)))
            })
            .await?;
        self.rules.push(rule);
        Ok(())
    }

    /// Scoped dynamically discovered names. Register the exact match before
    /// resolving the owner, including for path-only SNI registrations.
    pub async fn owner_loss(&self, name: &str) -> Result<Subscription> {
        let name = dbus::strings::BusName::new(name.to_owned()).map_err(|_| Feedback::Denied)?;
        let rule = owners();
        let text = format!("{},arg0='{name}'", rule.match_str());
        self.install(rule, text, move |message| {
            let (service, old, _) = message.get3::<&str, &str, &str>();
            service == Some(&*name) && old.is_some_and(|value| !value.is_empty())
        })
        .await
    }

    async fn install(
        &self,
        rule: MatchRule<'static>,
        text: String,
        accepts: impl Fn(&Message) -> bool + Send + Sync + 'static,
    ) -> Result<Subscription> {
        let tx = self.tx.clone();
        let overflow = self.overflow.clone();
        let token = self.bus.connection.start_receive(
            rule,
            Box::new(move |message, _| {
                if accepts(&message) && tx.try_send(message).is_err() {
                    overflow.store(true, Ordering::Release);
                }
                true
            }),
        );
        // Install the guard before awaiting, even if the remote end is slow.
        self.bus.counts.matches.fetch_add(1, Ordering::Relaxed);
        let registration = Subscription {
            bus: self.bus.clone(),
            token,
            text,
        };
        self.bus
            .call::<()>(DBUS, DBUS_PATH, DBUS, "AddMatch", (&registration.text,))
            .await?;
        Ok(registration)
    }

    /// Only for adapters about to reread the entire state from the service.
    pub fn discard_pending(&mut self) {
        while self.incoming.try_recv().is_ok() {}
        self.overflow.store(false, Ordering::Release);
    }

    pub async fn recv(&mut self) -> Result<Message> {
        if self.overflow.swap(false, Ordering::AcqRel) {
            return Err(Feedback::Stale);
        }
        self.incoming.recv().await.ok_or(Feedback::Stale)
    }
}

pub(super) struct Subscription {
    bus: Bus,
    token: Token,
    text: String,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.bus.connection.stop_receive(self.token);
        self.bus.counts.matches.fetch_sub(1, Ordering::Relaxed);
        self.bus.cleanup(method_call(
            DBUS,
            DBUS_PATH,
            DBUS,
            "RemoveMatch",
            (&self.text,),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_do_not_match_similar_names_or_impostors() {
        let filter = Arg::Namespace("org.mpris.MediaPlayer2");
        assert!(filter.matches("org.mpris.MediaPlayer2.mpv.instance42"));
        assert!(!filter.matches("org.mpris.MediaPlayer20.fake"));
        assert!(
            !owners().matches(&Message::new_signal(DBUS_PATH, DBUS, "NameOwnerChanged").unwrap())
        );
    }

    #[test]
    fn operations_cannot_activate_services() {
        let message = method_call(
            "org.example.Test",
            "/",
            PROPS,
            "GetAll",
            ("org.example.Test",),
        )
        .unwrap();
        assert!(!message.get_auto_start());
        let error =
            dbus::Error::new_custom("org.freedesktop.DBus.Error.AccessDenied", "private detail");
        assert_eq!(failure(&error), Feedback::Denied);
    }
}
