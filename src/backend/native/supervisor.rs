//! Lifetime management for the shared worker. A watch channel holds just the
//! latest demand for each adapter, including across rapid configuration edits.
use super::{
    AudioSnapshot, BacklightSnapshot, BatterySnapshot, BluetoothSnapshot, Bus, Feedback, Inbox,
    MediaSnapshot, NetworkSnapshot, NotificationsSnapshot, Plan, ProfilesSnapshot, Provider,
    Publisher, Request, Result, Service, SessionSnapshot, Signals, Snapshot, Status, TraySnapshot,
    art, audio, backlight, bluetooth,
    bus::{self, Arg, Backoff, Kind, LOGIN, LOGIN_PATH, Link, Login, OBJECTS, PROPS, Pool},
    media, network, notifications, power, profiles, revision, session, tray,
};
use dbus::message::MatchRule;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, watch},
    task::{JoinSet, LocalSet},
};

const NM: &str = "org.freedesktop.NetworkManager";
const BLUEZ: &str = "org.bluez";
const UPOWER: &str = "org.freedesktop.UPower";

pub(super) struct Endpoint {
    pub plan: watch::Sender<Option<Plan>>,
    pub commands: mpsc::Sender<Request>,
}

struct Adapter {
    plan: watch::Receiver<Option<Plan>>,
    commands: mpsc::Receiver<Request>,
}

pub(super) struct Driver {
    pub endpoints: [Endpoint; Provider::ALL.len()],
    pub counts: Arc<bus::Counts>,
    pub art: watch::Sender<Option<art::Job>>,
}

impl Driver {
    pub fn start(inbox: Arc<Inbox>, prompts: Arc<super::prompt::Prompts>) -> std::io::Result<Self> {
        let counts = Arc::new(bus::Counts::default());
        let mut adapters = Vec::new();
        let endpoints = Provider::ALL.map(|_| {
            let (plan, demand) = watch::channel(None);
            let (commands, actions) = mpsc::channel(8);
            adapters.push(Adapter {
                plan: demand,
                commands: actions,
            });
            Endpoint { plan, commands }
        });
        let counters = counts.clone();
        let (art, jobs) = watch::channel(None);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .max_blocking_threads(3)
            .thread_keep_alive(Duration::from_secs(2))
            .thread_name("ses-io")
            .build()?;
        std::thread::Builder::new()
            .name("ses-services".into())
            .spawn(move || {
                LocalSet::new().block_on(&runtime, async {
                    let mut pool = Pool::new(counters, prompts);
                    let mut workers = JoinSet::new();
                    tokio::task::spawn_local(art::run(jobs, inbox.clone()));
                    let resume_link = pool.get(Kind::System);
                    tokio::task::spawn_local(resume(
                        resume_link,
                        pool.login.clone(),
                        inbox.clone(),
                    ));
                    for (kind, adapter) in Provider::ALL.into_iter().zip(adapters) {
                        let plans = inbox.clone();
                        // Each future asks for a link only while enabled.
                        let links = pool.clone();
                        workers.spawn_local(async move {
                            match kind {
                                Provider::Profiles => {
                                    run::<ProfilesSnapshot>(adapter, plans, links).await
                                }
                                Provider::Battery => {
                                    run::<BatterySnapshot>(adapter, plans, links).await
                                }
                                Provider::Backlight => {
                                    run::<BacklightSnapshot>(adapter, plans, links).await
                                }
                                Provider::Audio => {
                                    run::<AudioSnapshot>(adapter, plans, links).await
                                }
                                Provider::Network => {
                                    run::<NetworkSnapshot>(adapter, plans, links).await
                                }
                                Provider::Bluetooth => {
                                    run::<BluetoothSnapshot>(adapter, plans, links).await
                                }
                                Provider::Session => {
                                    run::<SessionSnapshot>(adapter, plans, links).await
                                }
                                Provider::Tray => run::<TraySnapshot>(adapter, plans, links).await,
                                Provider::Notifications => {
                                    run::<NotificationsSnapshot>(adapter, plans, links).await
                                }
                                Provider::Media => {
                                    run::<MediaSnapshot>(adapter, plans, links).await
                                }
                            }
                        });
                    }
                    while workers.join_next().await.is_some() {}
                });
                runtime.shutdown_background();
            })?;
        Ok(Self {
            endpoints,
            counts,
            art,
        })
    }
}

trait Source: Default + Send + 'static {
    const PROVIDER: Provider;
    fn wrap(self) -> Snapshot;
    async fn serve(service: &mut Service<Self>, pool: &mut Pool) -> Result<()>;
}

async fn run<T: Source>(mut adapter: Adapter, inbox: Arc<Inbox>, mut pool: Pool) {
    loop {
        let latest = *adapter.plan.borrow_and_update();
        let Some(plan) = latest else {
            if adapter.plan.changed().await.is_err() {
                return;
            }
            continue;
        };
        let (settings, rx) = watch::channel(plan.settings);
        let tx = Publisher::new(inbox.clone(), T::PROVIDER, plan.epoch, T::wrap);
        let mut service = Service {
            tx,
            settings: rx,
            commands: adapter.commands,
        };
        {
            let work = supervise(&mut service, &mut pool);
            tokio::pin!(work);
            loop {
                tokio::select! {
                    biased;
                    result = adapter.plan.changed() => {
                        if result.is_err() { return; }
                        let Some(updated) = *adapter.plan.borrow() else { break };
                        if updated.epoch != plan.epoch { break; }
                        settings.send_replace(updated.settings);
                    }
                    () = &mut work => return,
                }
            }
        }
        // Do not allow requests issued for the old subscription to cross the
        // cancellation boundary. New commands require a new Ready snapshot.
        adapter.commands = service.commands;
        while adapter.commands.try_recv().is_ok() {}
    }
}

async fn supervise<T: Source>(service: &mut Service<T>, pool: &mut Pool) {
    let mut delay = Backoff::default();
    loop {
        let since = Instant::now();
        let Err(reason) = T::serve(service, pool).await else {
            return;
        };
        let status = match reason {
            Feedback::Stale if T::PROVIDER != Provider::Audio => Status::Loading,
            Feedback::Denied => Status::Error,
            _ => Status::Unavailable,
        };
        service.tx.publish(revision(), status, T::default(), reason);
        if since.elapsed() >= Duration::from_secs(10) {
            delay = Backoff::default();
        }
        delay.wait(&pool.counts).await;
    }
}

impl Source for AudioSnapshot {
    const PROVIDER: Provider = Provider::Audio;
    fn wrap(self) -> Snapshot {
        Snapshot::Audio(self)
    }
    async fn serve(service: &mut Service<Self>, _: &mut Pool) -> Result<()> {
        audio::run(service).await
    }
}

impl Source for BacklightSnapshot {
    const PROVIDER: Provider = Provider::Backlight;
    fn wrap(self) -> Snapshot {
        Snapshot::Backlight(self)
    }
    async fn serve(service: &mut Service<Self>, pool: &mut Pool) -> Result<()> {
        backlight::run(service, pool.login.subscribe()).await
    }
}

trait Remote: Source {
    const NAME: Option<&'static str>;
    async fn observe(
        service: &mut Service<Self>,
        bus: &Bus,
        owner: &str,
        signals: &mut Signals,
    ) -> Result<()>;
}

macro_rules! remote {
    ($data:ty, $key:ident, $name:expr, $module:ident) => {
        impl Source for $data {
            const PROVIDER: Provider = Provider::$key;
            fn wrap(self) -> Snapshot {
                Snapshot::$key(self)
            }
            async fn serve(service: &mut Service<Self>, pool: &mut Pool) -> Result<()> {
                let kind = if Self::NAME.is_some() {
                    Kind::System
                } else {
                    Kind::Session
                };
                listen(service, pool.get(kind)).await
            }
        }
        impl Remote for $data {
            const NAME: Option<&'static str> = $name;
            async fn observe(
                service: &mut Service<Self>,
                bus: &Bus,
                owner: &str,
                signals: &mut Signals,
            ) -> Result<()> {
                $module::run(service, bus, owner, signals).await
            }
        }
    };
}

remote!(BatterySnapshot, Battery, Some(UPOWER), power);
remote!(ProfilesSnapshot, Profiles, Some(profiles::NAME), profiles);
remote!(BluetoothSnapshot, Bluetooth, Some(BLUEZ), bluetooth);
remote!(NetworkSnapshot, Network, Some(NM), network);
remote!(MediaSnapshot, Media, None, media);
remote!(NotificationsSnapshot, Notifications, None, notifications);
remote!(TraySnapshot, Tray, None, tray);
remote!(SessionSnapshot, Session, Some(LOGIN), session);

async fn listen<T: Remote>(service: &mut Service<T>, mut link: Link) -> Result<()> {
    loop {
        let connection = link.borrow_and_update().clone();
        if let bus::ConnectionState::Online(bus) = connection {
            tokio::select! {
                biased;
                changed = link.changed() => changed.map_err(|_| Feedback::Stale)?,
                result = connected(service, &bus) => return result,
            }
        } else {
            if matches!(connection, bus::ConnectionState::Offline) {
                service.tx.publish(
                    revision(),
                    Status::Unavailable,
                    T::default(),
                    Feedback::Idle,
                );
            }
            link.changed().await.map_err(|_| Feedback::Stale)?;
        }
    }
}

async fn connected<T: Remote>(service: &mut Service<T>, bus: &Bus) -> Result<()> {
    let Some(name) = T::NAME else {
        let mut events = Signals::new(bus);
        if T::PROVIDER != Provider::Media {
            return T::observe(service, bus, "", &mut events).await;
        }
        let path = "/org/mpris/MediaPlayer2";
        events
            .add(
                bus::owners(),
                Some(Arg::Namespace("org.mpris.MediaPlayer2")),
            )
            .await?;
        events
            .add(
                MatchRule::new_signal(PROPS, "PropertiesChanged").with_path(path),
                Some(Arg::Exact("org.mpris.MediaPlayer2.Player")),
            )
            .await?;
        events
            .add(
                MatchRule::new_signal("org.mpris.MediaPlayer2.Player", "Seeked").with_path(path),
                None,
            )
            .await?;
        return T::observe(service, bus, "", &mut events).await;
    };
    let mut watcher = bus.watch_owner(name).await?;
    if T::PROVIDER == Provider::Profiles {
        watcher
            .add(bus::owners(), Some(Arg::Exact(profiles::LEGACY)))
            .await?;
    }
    loop {
        let mut current = bus.owner(name).await?;
        if current.is_none() && T::PROVIDER == Provider::Profiles {
            current = bus.owner(profiles::LEGACY).await?;
        }
        let Some(owner) = current else {
            service.tx.publish(
                revision(),
                Status::Unavailable,
                T::default(),
                Feedback::Idle,
            );
            watcher.recv().await?;
            continue;
        };
        let reading = async {
            let mut events = subscribe(bus, name, &owner).await?;
            T::observe(service, bus, &owner, &mut events).await
        };
        tokio::select! {
            biased;
            changed = watcher.recv() => { changed?; }
            result = reading => return result,
        }
        service
            .tx
            .publish(revision(), Status::Loading, T::default(), Feedback::Idle);
    }
}

async fn subscribe(bus: &Bus, name: &str, owner: &str) -> Result<Signals> {
    let mut events = Signals::new(bus);
    let (root, objects) = match name {
        LOGIN | profiles::NAME => return Ok(events),
        NM => ("/org/freedesktop/NetworkManager", Some("/org/freedesktop")),
        BLUEZ => ("/org/bluez", Some("/")),
        UPOWER => ("/org/freedesktop/UPower", None),
        _ => return Err(Feedback::Failed),
    };
    let rule =
        |iface, member| MatchRule::new_signal(iface, member).with_strict_sender(owner.to_owned());
    events
        .add(
            rule(PROPS, "PropertiesChanged").with_namespaced_path(root),
            None,
        )
        .await?;
    if let Some(path) = objects {
        for action in ["InterfacesAdded", "InterfacesRemoved"] {
            events
                .add(rule(OBJECTS, action).with_path(path), None)
                .await?;
        }
    }
    if name == NM {
        events
            .add(rule(NM, "CheckPermissions").with_path(root), None)
            .await?;
        for signal in ["Updated", "Removed"] {
            events
                .add(
                    rule("org.freedesktop.NetworkManager.Settings.Connection", signal)
                        .with_namespaced_path(root),
                    None,
                )
                .await?;
        }
    } else if name == UPOWER {
        for action in ["DeviceAdded", "DeviceRemoved"] {
            events
                .add(rule(UPOWER, action).with_path(root), None)
                .await?;
        }
    }
    Ok(events)
}

/// A missing logind must not hold up the other providers. Resume invalidates
/// every identity and cached time anchor, including those on the session bus.
async fn resume(mut link: Link, login: watch::Sender<Option<Login>>, inbox: Arc<Inbox>) {
    let mut delay = Backoff::default();
    loop {
        let connection = link.borrow_and_update().clone();
        if let bus::ConnectionState::Online(bus) = connection {
            let observer = async {
                let since = Instant::now();
                let _ = watch_sleep(&bus, &login, &inbox).await;
                login.send_replace(None);
                if since.elapsed() >= Duration::from_secs(10) {
                    delay = Backoff::default();
                }
                delay.wait(&bus.counts).await;
            };
            tokio::select! {
                changed = link.changed() => { if changed.is_err() { return; } }
                () = observer => {}
            }
            login.send_replace(None);
        } else if link.changed().await.is_err() {
            return;
        }
    }
}

async fn watch_sleep(bus: &Bus, login: &watch::Sender<Option<Login>>, inbox: &Inbox) -> Result<()> {
    let mut owner_changes = bus.watch_owner(LOGIN).await?;
    loop {
        if let Some(owner) = bus.owner(LOGIN).await? {
            let mut events = Signals::new(bus);
            events
                .add(
                    MatchRule::new_signal("org.freedesktop.login1.Manager", "PrepareForSleep")
                        .with_path(LOGIN_PATH)
                        .with_strict_sender(owner.clone()),
                    None,
                )
                .await?;
            login.send_replace(Some(Login {
                bus: bus.clone(),
                owner,
                token: revision(),
            }));
            loop {
                tokio::select! {
                    change = owner_changes.recv() => { login.send_replace(None); change?; break; }
                    msg = events.recv() => {
                        if msg?.get1::<bool>() == Some(false) { inbox.resume(); }
                    }
                }
            }
        } else {
            owner_changes.recv().await?;
        }
    }
}
