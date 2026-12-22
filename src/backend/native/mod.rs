//! The UI owns a plain snapshot and never touches a host interface. One
//! coalescing inbox bridges the service worker to the Wayland event loop.
mod agent;
mod prompt;
pub use prompt::Approval;
mod art;
mod audio;
mod backlight;
mod bluetooth;
mod bus;
mod media;
mod network;
mod notifications;
mod power;
mod profiles;
mod radio;
mod session;
mod supervisor;
mod tray;

use super::*;
use bus::{Bus, Signals};
use serde_json::{Value, json};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use supervisor::Driver;
use tokio::sync::{mpsc, watch};

type Result<T> = std::result::Result<T, Feedback>;

fn revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Request {
    // Zero denotes normal panel input. Hardware key clients wait for
    // adapter acknowledgement independently of coalesced observations.
    ticket: u64,
    command: Command,
    revision: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Settings {
    panel: bool,
    notifications: crate::config::NotificationConfig,
    tray_limit: usize,
    read_only: bool,
    external_agents: bool,
    native_agent: bool,
    volume_limit: u8,
    resume: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Plan {
    epoch: u64,
    settings: Settings,
}

struct Service<T> {
    tx: Publisher<T>,
    commands: mpsc::Receiver<Request>,
    settings: watch::Receiver<Settings>,
}

#[derive(Clone)]
struct Publisher<T> {
    inbox: Arc<Inbox>,
    kind: Provider,
    epoch: u64,
    wrap: fn(T) -> Snapshot,
}

impl<T> Publisher<T> {
    fn new(inbox: Arc<Inbox>, kind: Provider, epoch: u64, wrap: fn(T) -> Snapshot) -> Self {
        Self {
            inbox,
            kind,
            epoch,
            wrap,
        }
    }
    fn publish(&self, revision: u64, status: Status, data: T, feedback: Feedback) {
        self.publish_reply(revision, status, data, feedback, None);
    }
    fn publish_reply(
        &self,
        revision: u64,
        status: Status,
        data: T,
        feedback: Feedback,
        reply: Option<(u64, Feedback)>,
    ) {
        let update = Update {
            health: Health {
                revision,
                status,
                feedback,
            },
            data: (self.wrap)(data),
        };
        let wake = {
            let mut pending = self.inbox.lock();
            if pending.epochs[self.kind as usize] != self.epoch {
                return;
            }
            if let Some((ticket, result)) = reply
                && ticket != 0
            {
                pending.replies[self.kind as usize] = Some((ticket, result));
            }
            pending.updates[self.kind as usize]
                .replace(update)
                .is_none()
        };
        if wake {
            self.inbox.ping.ping();
        }
    }
}

enum Snapshot {
    Battery(BatterySnapshot),
    Profiles(ProfilesSnapshot),
    Backlight(BacklightSnapshot),
    Audio(AudioSnapshot),
    Network(NetworkSnapshot),
    Bluetooth(BluetoothSnapshot),
    Media(MediaSnapshot),
    Session(SessionSnapshot),
    Notifications(NotificationsSnapshot),
    Tray(TraySnapshot),
}

impl Snapshot {
    fn empty(kind: Provider) -> Self {
        match kind {
            Provider::Battery => Self::Battery(Default::default()),
            Provider::Profiles => Self::Profiles(Default::default()),
            Provider::Backlight => Self::Backlight(Default::default()),
            Provider::Audio => Self::Audio(Default::default()),
            Provider::Network => Self::Network(Default::default()),
            Provider::Bluetooth => Self::Bluetooth(Default::default()),
            Provider::Media => Self::Media(Default::default()),
            Provider::Session => Self::Session(Default::default()),
            Provider::Notifications => Self::Notifications(Default::default()),
            Provider::Tray => Self::Tray(Default::default()),
        }
    }
}

struct Update {
    health: Health,
    data: Snapshot,
}

type Replies = [Option<(u64, Feedback)>; Provider::ALL.len()];

#[derive(Default)]
struct Pending {
    replies: Replies,
    epochs: [u64; Provider::ALL.len()],
    updates: [Option<Update>; Provider::ALL.len()],
    artwork: Option<(u64, Artwork)>,
    resumed: bool,
}

struct Inbox {
    ping: Ping,
    pending: Mutex<Pending>,
}

impl Inbox {
    fn lock(&self) -> std::sync::MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(|err| err.into_inner())
    }
    fn resume(&self) {
        self.lock().resumed = true;
        self.ping.ping();
    }
    fn activate(&self, kind: Provider, epoch: u64) {
        let mut pending = self.lock();
        pending.epochs[kind as usize] = epoch;
        pending.updates[kind as usize] = None;
        pending.replies[kind as usize] = None;
        if kind == Provider::Media {
            pending.artwork = None;
        }
    }
}

pub struct Native {
    state: State,
    replies: Replies,
    force_read_only: bool,
    demand: Demand,
    inbox: Arc<Inbox>,
    driver: Option<Driver>,
    prompts: Arc<prompt::Prompts>,
    form: Option<prompt::Form>,
    scope_dirty: bool,
    resume: u64,
    cover: u64,
    queued: Option<(Instant, Provider, Request)>,
    preview_until: Option<Instant>,
    next_level: Instant,
}

fn provider(command: Command) -> Option<Provider> {
    use Command::*;
    match command {
        Mute | Mic | SelectOutput(_) | SelectInput(_) | Set(Slider::Volume | Slider::App(_), _) => {
            Some(Provider::Audio)
        }
        Session(_) => Some(Provider::Session),
        Profile(_) => Some(Provider::Profiles),
        TrayActivate(_)
        | TraySecondary(_)
        | TrayMenu(_)
        | TrayScroll(_, _)
        | TraySelect(_)
        | TrayBack
        | TrayClose => Some(Provider::Tray),
        Quiet | Clear | Dismiss(_) | InvokeNotice(_, _) => Some(Provider::Notifications),
        Set(Slider::Brightness, _) => Some(Provider::Backlight),
        PlayPause | Skip(_) | Seek(_) | CyclePlayer => Some(Provider::Media),
        Wifi
        | Connect(_)
        | ConnectNew(_)
        | Disconnect
        | AutoConnect(_)
        | Forget(_)
        | Scan(Module::Network)
        | Cancel(Module::Network) => Some(Provider::Network),
        Bluetooth
        | Pair(_)
        | ToggleDevice(_)
        | Trust(_)
        | Remove(_)
        | Scan(Module::Bluetooth)
        | Cancel(Module::Bluetooth) => Some(Provider::Bluetooth),
        _ => None,
    }
}

impl Native {
    pub fn new(ping: Ping, force_read_only: bool) -> Self {
        let state = State::unobserved(force_read_only);
        Self {
            state,
            replies: Default::default(),
            force_read_only,
            demand: Demand::default(),
            prompts: Arc::new(prompt::Prompts::new(ping.clone())),
            form: None,
            scope_dirty: false,
            inbox: Arc::new(Inbox {
                ping,
                pending: Mutex::default(),
            }),
            driver: None,
            resume: 0,
            cover: 0,
            queued: None,
            preview_until: None,
            next_level: Instant::now(),
        }
    }

    fn system(&self) -> &System {
        self.state.system.as_deref().unwrap()
    }
    fn system_mut(&mut self) -> &mut System {
        self.state.system.as_deref_mut().unwrap()
    }

    fn reset(&mut self, kind: Provider, status: Status, epoch: u64) {
        self.inbox.activate(kind, epoch);
        self.replies[kind as usize] = None;
        self.apply(
            kind,
            Update {
                health: Health {
                    status,
                    revision: revision(),
                    feedback: Feedback::Idle,
                },
                data: Snapshot::empty(kind),
            },
        );
    }

    fn configure(&mut self, mut demand: Demand, force: bool) {
        demand.services.read_only |= self.force_read_only;
        if demand.services.read_only {
            demand.modules[Provider::Notifications as usize] = None;
            demand.modules[Provider::Tray as usize] = None;
        }
        if !force && !self.scope_dirty && self.demand == demand {
            return;
        }
        self.scope_dirty = false;
        let config = &demand.services;
        let sys = self.system_mut();
        sys.read_only = config.read_only;
        sys.external_agents = config.external_agents && !config.read_only;
        let allowed = demand.approval.filter(|kind| {
            !config.read_only
                && match kind {
                    Provider::Network => config.network_agent,
                    Provider::Bluetooth => config.bluetooth_agent,
                    _ => false,
                }
        });
        sys.agent = allowed;
        if force {
            self.prompts.scope(None, &mut self.form);
        }
        self.prompts.scope(allowed, &mut self.form);
        let needed = demand.modules.iter().any(Option::is_some);
        if needed && self.driver.is_none() {
            self.driver = Driver::start(self.inbox.clone(), self.prompts.clone()).ok();
        }
        for kind in Provider::ALL {
            let index = kind as usize;
            let Some(panel) = demand.modules[index] else {
                if self.demand.modules[index].is_some() {
                    self.reset(kind, Status::Disabled, 0);
                    if let Some(driver) = &self.driver {
                        driver.endpoints[index].plan.send_replace(None);
                    }
                }
                continue;
            };
            let Some(driver) = &self.driver else {
                self.reset(kind, Status::Error, 0);
                continue;
            };
            let sender = driver.endpoints[index].plan.clone();
            let settings = Settings {
                panel,
                tray_limit: if kind == Provider::Tray {
                    demand.tray_limit.min(64)
                } else {
                    6
                },
                notifications: if kind == Provider::Notifications {
                    demand.notifications
                } else {
                    Default::default()
                },
                read_only: config.read_only,
                volume_limit: config.volume_limit,
                external_agents: self.system().external_agents,
                native_agent: allowed == Some(kind),
                resume: self.resume,
            };
            let old = *sender.borrow();
            let epoch = if let Some(plan) = old
                && (matches!(kind, Provider::Notifications | Provider::Tray)
                    || (Settings {
                        panel,
                        ..plan.settings
                    }) == settings)
            {
                plan.epoch
            } else {
                let epoch = revision();
                self.reset(kind, Status::Loading, epoch);
                epoch
            };
            let next = Some(Plan { epoch, settings });
            if old != next {
                sender.send_replace(next);
            }
        }
        self.demand = demand;
        if !needed {
            self.driver = None;
        }
    }

    fn clear_preview(&mut self) {
        self.system_mut().preview = None;
        self.preview_until = None;
        self.queued = None;
    }

    fn apply(&mut self, kind: Provider, update: Update) {
        let health = update.health;
        let previous = self.system().health(kind);
        self.system_mut().health[kind as usize] = health;
        let s = &mut self.state;
        let sys = s.system.as_mut().unwrap();
        match update.data {
            Snapshot::Profiles(data) => sys.profiles = data,
            Snapshot::Battery(data) => {
                s.battery = data.percent;
                s.charging = data.state == Charge::Charging;
                sys.battery = data;
            }
            Snapshot::Backlight(data) => {
                s.brightness = data.percent().unwrap_or_default();
                sys.backlight = data;
            }
            Snapshot::Audio(data) => {
                s.volume = data.volume;
                s.muted = data.muted;
                s.mic_on = data.mic_on;
                s.outputs = data.outputs;
                s.output = data.output.unwrap_or(usize::MAX);
                s.apps = data.apps;
                sys.mic_volume = data.mic_volume;
                sys.inputs = data.inputs;
                sys.input = data.input;
            }
            Snapshot::Network(data) => {
                s.wifi_on = data.wifi_on;
                s.networks = data.networks;
                s.connected = data.connected;
                sys.wifi_available = data.wifi_available;
                sys.online = data.online;
                sys.wired = data.wired;
                sys.vpn = data.vpn;
                sys.connecting = data.connecting;
                sys.network_details = data.network_details;
            }
            Snapshot::Bluetooth(data) => {
                sys.bluetooth_details = data.details;
                s.bluetooth_on = data.bluetooth_on;
                s.devices = data.devices;
            }
            Snapshot::Tray(data) => sys.tray = data,
            Snapshot::Notifications(data) => {
                s.quiet = data.quiet;
                s.notifications = data
                    .items
                    .iter()
                    .map(|n| Notification {
                        app: n.app.clone(),
                        message: if n.summary.is_empty() {
                            n.body.clone()
                        } else {
                            n.summary.clone()
                        },
                        time: n.time.clone(),
                    })
                    .collect();
                sys.notices = data;
            }
            Snapshot::Session(data) => sys.session = data,
            Snapshot::Media(mut data) => {
                if data.art != sys.media.art || health.revision != previous.revision {
                    sys.artwork = None;
                    self.cover = revision();
                    if let Some(driver) = &self.driver {
                        driver
                            .art
                            .send_replace(data.art.clone().map(|path| (self.cover, path)));
                    }
                }
                let current = data.position(Instant::now());
                if let Some(track) = &mut data.track {
                    track.position = current;
                }
                s.track.clone_from(&data.track);
                sys.media = data;
            }
        }
        if let Some((slider, value)) = sys.preview
            && provider(Command::Set(slider, value)) == Some(kind)
        {
            let actual = match slider {
                Slider::Brightness => Some(s.brightness),
                Slider::Volume => Some(s.volume),
                Slider::App(i) => s.apps.get(i).map(|app| app.1),
            };
            if previous.revision != health.revision
                || health.feedback.failed()
                || self.queued.is_none()
                    && (actual == Some(value)
                        || kind == Provider::Backlight && health.feedback == Feedback::Success)
            {
                self.clear_preview();
            }
        }
    }

    fn dispatch(&self, kind: Provider, req: Request) -> std::result::Result<(), &'static str> {
        if self.system().health(kind).revision != req.revision {
            return Err("设备已变化");
        }
        self.driver.as_ref().ok_or("服务不可用")?.endpoints[kind as usize]
            .commands
            .try_send(req)
            .map_err(|_| "服务繁忙，请稍后重试")
    }

    fn flush(&mut self, now: Instant) -> std::result::Result<(), &'static str> {
        if let Some((_, kind, req)) = self.queued.take() {
            if let Err(e) = self.dispatch(kind, req) {
                self.clear_preview();
                return Err(e);
            }
            self.next_level = now + Duration::from_millis(30);
        }
        Ok(())
    }
}

impl Backend for Native {
    fn state(&self) -> &State {
        &self.state
    }

    fn demand(&mut self, demand: Demand) {
        self.configure(demand, false);
    }

    fn drain(&mut self) -> bool {
        let (updates, replies, art, resumed) = {
            let mut inbox = self.inbox.lock();
            (
                std::mem::take(&mut inbox.updates),
                std::mem::take(&mut inbox.replies),
                inbox.artwork.take(),
                std::mem::take(&mut inbox.resumed),
            )
        };
        if resumed {
            self.resume = revision();
            self.configure(self.demand.clone(), true);
            return true;
        }
        for (slot, incoming) in self.replies.iter_mut().zip(replies) {
            if incoming.is_some() {
                *slot = incoming;
            }
        }
        let mut changed = self.prompts.sync(&mut self.form);
        for (kind, item) in Provider::ALL.into_iter().zip(updates) {
            if let Some(item) = item {
                self.apply(kind, item);
                changed = true;
            }
        }
        if let Some((token, pixels)) = art
            && token == self.cover
            && self.system().media.art.is_some()
        {
            self.system_mut().artwork = Some(pixels);
            changed = true;
        }
        changed
    }

    fn shortcut(
        &mut self,
        key: Shortcut,
        limit: u8,
    ) -> std::result::Result<Option<u64>, &'static str> {
        let Some(command) =
            key.command(&self.state, limit.min(self.demand.services.volume_limit))?
        else {
            return Ok(None);
        };
        let kind = key.provider();
        let health = self.system().health(kind);
        // A hardware key never supersedes an outstanding drag or transport action.
        if health.feedback.busy()
            || self
                .system()
                .preview
                .is_some_and(|(s, _)| provider(Command::Set(s, 0)) == Some(kind))
        {
            return Err("busy");
        }
        let ticket = revision();
        self.dispatch(
            kind,
            Request {
                ticket,
                command,
                revision: health.revision,
            },
        )
        .map_err(|_| "busy")?;
        Ok(Some(ticket))
    }

    fn result(&self, provider: Provider, ticket: u64) -> Option<Feedback> {
        let (id, feedback) = self.replies[provider as usize]?;
        (ticket == id).then_some(feedback)
    }

    fn send(&mut self, mut command: Command) -> std::result::Result<(), &'static str> {
        let kind = provider(command).ok_or("未接入此操作")?;
        let health = self.system().health(kind);
        if self.state.read_only() && command != Command::CyclePlayer {
            return Err("只读模式");
        }
        if health.status != Status::Ready {
            return Err(health.label());
        }
        if command == Command::Disconnect
            && (self.state.network().is_none()
                || !self.system().network_details.can_disconnect
                || health.feedback.busy())
        {
            return Err("当前连接已变化");
        }
        if let Command::Session(action) = command
            && (!self.system().session.supports(action) || health.feedback.busy())
        {
            return Err("当前会话无法执行此操作");
        }
        if matches!(command, Command::Pair(_) | Command::ConnectNew(_))
            && !self.system().external_agents
            && self.system().agent != Some(kind)
        {
            return Err("未启用认证代理");
        }
        let now = Instant::now();
        if let Command::Set(slider, requested) = command {
            if self.state.level(slider).is_none() {
                return Err("没有设备");
            }
            if slider == Slider::Brightness && !self.system().backlight.writable {
                return Err("亮度控制服务不可用");
            }
            let level = match slider {
                Slider::Brightness => requested.clamp(5, 100),
                _ => requested.min(self.demand.services.volume_limit),
            };
            command = Command::Set(slider, level);
            if self
                .system()
                .preview
                .is_some_and(|(active, _)| active != slider)
            {
                self.flush(now)?;
            }
            self.queued = Some((
                self.next_level,
                kind,
                Request {
                    ticket: 0,
                    command,
                    revision: health.revision,
                },
            ));
            self.system_mut().preview = Some((slider, level));
            self.preview_until = Some(now + Duration::from_secs(4));
            if now >= self.next_level {
                self.flush(now)?;
            }
            return Ok(());
        }
        self.flush(now)?;
        self.dispatch(
            kind,
            Request {
                ticket: 0,
                command,
                revision: health.revision,
            },
        )?;
        if matches!(
            command,
            Command::Pair(_) | Command::ConnectNew(_) | Command::Session(_)
        ) {
            self.system_mut().health[kind as usize].feedback = Feedback::Applying;
        }
        Ok(())
    }

    fn deadline(&self) -> Option<Instant> {
        self.queued.map(|(at, _, _)| at).or(self.preview_until)
    }

    fn expire(&mut self, now: Instant) -> bool {
        if self.preview_until.is_some_and(|at| now >= at) {
            self.clear_preview();
            true
        } else if self.queued.is_some_and(|(at, _, _)| now >= at) {
            self.flush(now).is_err()
        } else {
            false
        }
    }

    fn advance(&mut self, _: u32) {
        let current = self.system().media.position(Instant::now());
        if let Some(track) = self.state.track.as_mut() {
            track.position = current;
        }
    }

    fn approval(&self) -> Option<Approval<'_>> {
        self.form.as_ref().map(prompt::Form::view)
    }
    fn revoke_approval(&mut self) {
        // Even an immediate reopen in the same dispatch cycle ends authorization.
        if self.system().agent.is_some() {
            self.prompts.scope(None, &mut self.form);
            self.system_mut().agent = None;
            self.scope_dirty = true;
        }
    }
    fn edit_approval(&mut self, token: u64, text: Option<&str>) {
        if let Some(form) = &mut self.form {
            form.edit(token, text);
        }
    }
    fn answer(&mut self, token: u64, accept: bool) {
        self.prompts.answer(&mut self.form, token, accept);
    }

    fn diagnostics(&self) -> Value {
        let s = &self.state;
        let sys = self.system();
        let subscriptions = self.demand.modules.iter().flatten().count();
        let counts = self.driver.as_ref().map(|d| &*d.counts);
        let mut result = json!({
            "mode":if sys.read_only { "readOnly" } else { "native" },
            "subscriptions":subscriptions,
            "approval":self.form.is_some(),
            "matches":counts.map_or(0, |c| c.matches.load(Ordering::Relaxed)),
            "connections":counts.map_or(0, |c| c.connections.load(Ordering::Relaxed)),
            "calls":counts.map_or(0, |c| c.calls.load(Ordering::Relaxed)),
            "reconnects":counts.map_or(0, |c| c.reconnects.load(Ordering::Relaxed)),
        });
        // Explicit whitelist. Diagnostics must never serialize a snapshot, a
        // target, untrusted text or a raw service error.
        for kind in Provider::ALL {
            let (key, mut fields) = match kind {
                Provider::Profiles => (
                    "power-profiles",
                    json!({
                        "count":sys.profiles.modes.len(), "active":sys.profiles.active.map(PowerMode::id),
                        "degraded":sys.profiles.degraded,
                    }),
                ),
                Provider::Battery => (
                    "battery",
                    json!({
                        "count":sys.battery.count, "percent":s.battery, "charging":s.charging,
                        "ac":sys.battery.ac, "health":sys.battery.health, "seconds":sys.battery.seconds,
                    }),
                ),
                Provider::Backlight => (
                    "brightness",
                    json!({
                        "percent":sys.backlight.percent(), "current":sys.backlight.current,
                        "maximum":sys.backlight.maximum,"actual":sys.backlight.actual,
                        "writable":sys.backlight.writable && !sys.read_only,
                    }),
                ),
                Provider::Audio => (
                    "audio",
                    json!({
                        "outputs":s.outputs.len(), "inputs":sys.inputs.len(), "apps":s.apps.len(),
                        "volume":s.has_output().then_some(s.volume), "muted":s.has_output().then_some(s.muted),
                        "micOn":s.has_input().then_some(s.mic_on), "micVolume":s.has_input().then_some(sys.mic_volume),
                    }),
                ),
                Provider::Network => (
                    "network",
                    json!({
                        "count":s.networks.len(), "powered":s.wifi_on, "available":sys.wifi_available,
                        "connected":s.network().is_some(), "online":sys.online, "wired":sys.wired,
                        "canDisconnect":sys.network_details.can_disconnect && !sys.read_only,
                        "unavailableRows":sys.network_details.unavailable.len(),
                        "vpn":sys.vpn, "saved":s.networks.iter().filter(|n| n.saved).count(),
                        "addresses":sys.network_details.addresses.len(),"gateways":sys.network_details.gateways.len(),
                        "dns":sys.network_details.dns.len(),"editable":sys.network_details.editable.len(),
                        "removable":sys.network_details.removable.len(),
                        "autoConnect":s.networks.iter().filter(|n|n.saved && n.auto_connect).count(),
                    }),
                ),
                Provider::Bluetooth => (
                    "bluetooth",
                    json!({
                        "count":s.devices.len(), "powered":s.bluetooth_on,
                        "connected":s.devices.iter().any(|d| d.connected),
                        "paired":s.devices.iter().filter(|d| d.paired).count(),
                    }),
                ),
                Provider::Tray => (
                    "tray",
                    json!({"count":sys.tray.items.len(), "menu":sys.tray.menu.is_some(),
                        "entries":sys.tray.entries.len(), "canBack":sys.tray.can_back,
                        "icons":sys.tray.items.iter().filter(|item|item.icon.is_some()).count(),
                        "attention":sys.tray.items.iter().filter(|item|item.attention).count(),
                    }),
                ),
                Provider::Notifications => (
                    "notifications",
                    json!({
                        "count":sys.notices.items.len(),"quiet":sys.notices.quiet,
                        "active":sys.notices.items.iter().filter(|n|n.active).count(),
                        "popup":sys.notices.popup.is_some(),
                    }),
                ),
                Provider::Session => (
                    "session",
                    json!({
                        "active":sys.session.active,"suspend":sys.session.suspend,
                        "hibernate":sys.session.hibernate,"reboot":sys.session.reboot,"shutdown":sys.session.shutdown,
                    }),
                ),
                Provider::Media => (
                    "media",
                    json!({
                        "count":sys.media.players, "hasTrack":s.track.is_some(), "canSeek":sys.media.can_seek,
                        "hasArt":sys.artwork.is_some(), "playing":s.track.as_ref().is_some_and(|t| t.playing),
                    }),
                ),
            };
            let health = sys.health(kind);
            fields["status"] = json!(health.status);
            fields["feedback"] = json!(health.feedback);
            result[key] = fields;
        }
        result
    }
}

#[cfg(test)]
mod tests;
