//! The UI owns a plain snapshot and never touches a host interface. One
//! coalescing inbox bridges the service worker to the Wayland event loop.
mod agent;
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
mod prompt;
mod radio;
mod resume;
mod session;
mod supervisor;
mod tray;

use super::*;
use bus::{Bus, Signals};
use serde_json::{Value, json};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::{
    os::fd::OwnedFd,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use supervisor::Driver;
use tokio::{
    io::{Interest, unix::AsyncFd},
    sync::{mpsc, watch},
};

type Result<T> = std::result::Result<T, Feedback>;

// Tokio 1.55 makes generic registration unsafe because an arbitrary AsRawFd
// can change behind its back. We take only an OwnedFd, never expose mutable
// access to it and never replace or close it until its registration drops.
#[expect(
    deprecated,
    reason = "Tokio has no safe owned-FD registration replacement yet"
)]
fn owned_reader(fd: OwnedFd) -> std::io::Result<AsyncFd<OwnedFd>> {
    AsyncFd::with_interest(fd, Interest::READABLE)
}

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

impl Settings {
    // Include only inputs the adapter consumes. Unrelated configuration
    // edits must not invalidate a service's identities or in-flight work.
    fn for_provider(
        kind: Provider,
        panel: bool,
        demand: &Demand,
        agent: Option<Provider>,
        resume: u64,
    ) -> Self {
        let mut settings = Self {
            read_only: demand.services.read_only && kind != Provider::Battery,
            resume,
            ..Self::default()
        };
        match kind {
            Provider::Audio => {
                settings.panel = panel;
                settings.volume_limit = demand.services.volume_limit;
            }
            Provider::Network | Provider::Bluetooth => {
                settings.panel = panel;
                settings.external_agents = demand.services.external_agents && !settings.read_only;
                settings.native_agent = agent == Some(kind);
            }
            Provider::Tray => {
                settings.panel = panel;
                settings.tray_limit = demand.tray_limit.min(64);
            }
            Provider::Notifications => {
                settings.notifications = demand.notifications;
                settings.panel = demand.reading_notifications;
            }
            Provider::Battery
            | Provider::Backlight
            | Provider::Session
            | Provider::Profiles
            | Provider::Media => {}
        }
        settings
    }

    fn can_update(self, kind: Provider, next: Self) -> bool {
        // Both name-owning adapters can reconfigure and resume in place.
        // Going read-only detaches them before planning. Other adapters
        // retire old requests on permission, limit and identity changes.
        matches!(kind, Provider::Notifications | Provider::Tray)
            || Self {
                panel: next.panel,
                // BlueZ tracks unconfirmed transports across panel changes.
                // Its actor revokes the old agent and retires row actions in
                // place. Closing the popup must not forget a failed Connect.
                native_agent: if kind == Provider::Bluetooth {
                    next.native_agent
                } else {
                    self.native_agent
                },
                ..self
            } == next
    }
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
    activation: Option<(u64, String)>,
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
        if kind == Provider::Notifications {
            pending.activation = None;
        }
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
        let sys = &mut self.state;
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
            let settings = Settings::for_provider(kind, panel, &demand, allowed, self.resume);
            let old = *sender.borrow();
            let epoch = if let Some(plan) = old
                && plan.settings.can_update(kind, settings)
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
        self.state.preview = None;
        self.preview_until = None;
        self.queued = None;
    }

    fn apply(&mut self, kind: Provider, update: Update) {
        let health = update.health;
        let previous = self.state.health(kind);
        self.state.health[kind as usize] = health;
        let s = &mut self.state;
        match update.data {
            Snapshot::Profiles(data) => s.profiles = data,
            Snapshot::Battery(data) => s.battery = data,
            Snapshot::Backlight(data) => s.backlight = data,
            Snapshot::Audio(data) => s.audio = data,
            Snapshot::Network(data) => s.wifi = data,
            Snapshot::Bluetooth(data) => s.bluetooth = data,
            Snapshot::Tray(data) => s.tray = data,
            Snapshot::Notifications(data) => s.notices = data,
            Snapshot::Session(data) => s.session = data,
            Snapshot::Media(mut data) => {
                if data.art != s.media.art || health.revision != previous.revision {
                    s.artwork = None;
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
                s.media = data;
            }
        }
        if let Some((slider, value)) = s.preview
            && provider(Command::Set(slider, value)) == Some(kind)
        {
            let actual = match slider {
                Slider::Brightness => s.backlight.percent(),
                Slider::Volume => Some(s.audio.volume),
                Slider::Microphone => Some(s.audio.mic_volume),
                Slider::App(i) => s.audio.apps.get(i).map(|app| app.1),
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
        if self.state.health(kind).revision != req.revision {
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
        // Retire old epochs before harvesting the inbox. Tray and
        // notifications keep their ownership across resume and may have
        // pending snapshots that the workers would not otherwise repeat.
        let (updates, replies, art, resumed) = {
            let mut inbox = self.inbox.lock();
            let resumed = std::mem::take(&mut inbox.resumed);
            if resumed {
                drop(inbox);
                self.resume = revision();
                self.configure(self.demand.clone(), true);
                inbox = self.inbox.lock();
            }
            (
                std::mem::take(&mut inbox.updates),
                std::mem::take(&mut inbox.replies),
                inbox.artwork.take(),
                resumed,
            )
        };
        for (slot, incoming) in self.replies.iter_mut().zip(replies) {
            if incoming.is_some() {
                *slot = incoming;
            }
        }
        let mut changed = self.prompts.sync(&mut self.form) || resumed;
        for (kind, item) in Provider::ALL.into_iter().zip(updates) {
            if let Some(item) = item {
                self.apply(kind, item);
                changed = true;
            }
        }
        if let Some((token, pixels)) = art
            && token == self.cover
            && self.state.media.art.is_some()
        {
            self.state.artwork = Some(pixels);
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
        let health = self.state.health(kind);
        // A hardware key never supersedes an outstanding drag or transport action.
        if health.feedback.busy()
            || self
                .state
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

    fn invoke_notice(
        &mut self,
        command: Command,
        token: Option<String>,
    ) -> std::result::Result<u64, &'static str> {
        let kind = Provider::Notifications;
        if !matches!(
            command,
            Command::InvokeNotice(..) | Command::OpenNoticeApp(_)
        ) || self.state.read_only()
            || self.state.health(kind).status != Status::Ready
        {
            return Err("通知已失效");
        }
        let ticket = revision();
        self.inbox.lock().activation = token.map(|token| (ticket, token));
        let result = self.dispatch(
            kind,
            Request {
                ticket,
                command,
                revision: self.state.health(kind).revision,
            },
        );
        if result.is_err() {
            self.inbox.lock().activation = None;
        }
        result.map(|()| ticket)
    }
    fn send(&mut self, mut command: Command) -> std::result::Result<(), &'static str> {
        let kind = provider(command).ok_or("未接入此操作")?;
        let health = self.state.health(kind);
        if self.state.read_only() && !matches!(command, Command::CyclePlayer | Command::AutoPlayer)
        {
            return Err("只读模式");
        }
        if health.status != Status::Ready {
            return Err(health.label());
        }
        if command == Command::Disconnect
            && (self.state.network().is_none()
                || !self.state.wifi.network_details.can_disconnect
                || health.feedback.busy())
        {
            return Err("当前连接已变化");
        }
        if let Command::Session(action) = command
            && (!self.state.session.supports(action) || health.feedback.busy())
        {
            return Err("当前会话无法执行此操作");
        }
        if matches!(
            command,
            Command::Pair(_) | Command::PairAndConnect(_) | Command::ConnectNew(_)
        ) && !self.state.external_agents
            && self.state.agent != Some(kind)
        {
            return Err("未启用认证代理");
        }
        let now = Instant::now();
        if let Command::Set(slider, requested) | Command::Lower(slider, requested) = command {
            if self.state.level(slider).is_none() {
                return Err("没有设备");
            }
            if slider == Slider::Brightness && !self.state.backlight.writable {
                return Err("亮度控制服务不可用");
            }
            let level = match slider {
                Slider::Brightness => requested.clamp(5, 100),
                _ if matches!(command, Command::Lower(..)) => {
                    if self
                        .state
                        .level(slider)
                        .is_none_or(|current| current <= requested)
                    {
                        return Ok(());
                    }
                    requested
                }
                _ => requested.min(self.demand.services.volume_limit),
            };
            if !matches!(command, Command::Lower(..)) {
                command = Command::Set(slider, level);
            }
            if self
                .state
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
            self.state.preview = Some((slider, level));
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
            Command::Pair(_)
                | Command::PairAndConnect(_)
                | Command::ConnectNew(_)
                | Command::Session(_)
        ) {
            self.state.health[kind as usize].feedback = Feedback::Applying;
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
        let current = self.state.media.position(Instant::now());
        if let Some(track) = self.state.media.track.as_mut() {
            track.position = current;
        }
    }

    fn approval(&self) -> Option<Approval<'_>> {
        self.form.as_ref().map(prompt::Form::view)
    }
    fn revoke_approval(&mut self) {
        // Even an immediate reopen in the same dispatch cycle ends authorization.
        if self.state.agent.is_some() {
            self.prompts.scope(None, &mut self.form);
            self.state.agent = None;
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
        let subscriptions = self.demand.modules.iter().flatten().count();
        let counts = self.driver.as_ref().map(|d| &*d.counts);
        let mut result = json!({
            "mode":s.mode(),
            "subscriptions":subscriptions,
            "approval":self.form.is_some(),
            "matches":counts.map_or(0, |c| c.matches.load(Ordering::Relaxed)),
            "connections":counts.map_or(0, |c| c.connections.load(Ordering::Relaxed)),
            "calls":counts.map_or(0, |c| c.calls.load(Ordering::Relaxed)),
            "reconnects":counts.map_or(0, |c| c.reconnects.load(Ordering::Relaxed)),
        });
        self.state.describe(&mut result);
        result
    }
}

#[cfg(test)]
mod tests;
