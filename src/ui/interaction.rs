use super::{Action, Frame, Key, Location, Page, Panel};
use crate::{
    backend::{
        Backend, Command, Demand, Feedback, Provider, SessionAction, Shortcut, Slider, State,
        Status,
    },
    config::{Config, Module, Module::*},
};
use chrono::{Datelike, Months, NaiveDateTime};
use ses_components::{Item, Session, Snapshot};
use std::time::{Duration, Instant};

pub(crate) struct Invalidated {
    pub bar: bool,
    pub panel: bool,
}

impl Panel {
    fn scroll_notices(&mut self, limit: usize, delta: i32) -> bool {
        let old = self.notification_offset.min(limit);
        self.notification_offset = old.saturating_add_signed(delta as isize).min(limit);
        old != self.notification_offset
    }
}

fn extension(cfg: &Config) -> Option<Session> {
    if !cfg.enabled(Nearby) {
        return None;
    }
    let mut session = Session::new("nearby");
    session
        .receive(session.generation(), &cfg.extensions.nearby.initial)
        .ok()?;
    Some(session)
}

pub struct Shell {
    pub cfg: Config,
    pub now: NaiveDateTime,
    pub panel: Option<Panel>,
    pub nearby: Option<Session>,
    visibility_until: Option<Instant>,
    external: Option<Provider>,
    pub(super) tray_pick: Option<super::tray::Pick>,
    pub(crate) wake: Option<smithay_client_toolkit::reexports::calloop::ping::Ping>,
    pub(super) programs: Option<super::search::Programs>,
    pub(super) search: super::search::Search,
    pub(super) clips: super::clips::Clips,
    pub(crate) editor_epoch: u64,
    devices: Box<dyn Backend>,
}

impl Shell {
    pub fn new(cfg: Config, devices: impl Backend + 'static, now: NaiveDateTime) -> Self {
        let nearby = extension(&cfg);
        Self {
            cfg,
            devices: Box::new(devices),
            now,
            panel: None,
            nearby,
            visibility_until: None,
            external: None,
            tray_pick: None,
            wake: None,
            programs: None,
            search: Default::default(),
            clips: Default::default(),
            editor_epoch: 0,
        }
    }
    pub fn state(&self) -> &State {
        self.devices.state()
    }
    pub(crate) fn shortcut(&mut self, key: Shortcut) -> Result<Option<u64>, &'static str> {
        self.devices.shortcut(key, self.cfg.services.volume_limit)
    }
    pub(crate) fn shortcut_result(&self, key: Shortcut, ticket: u64) -> Option<Feedback> {
        self.devices.result(key.provider(), ticket)
    }
    pub(crate) fn demand(&mut self, demand: Demand) {
        self.devices.demand(demand);
        self.request_tray_menu();
    }

    pub(crate) fn panel_demand(&self, layout: &crate::layout::Layout, demand: &mut Demand) {
        let Some(panel) = &self.panel else {
            return;
        };
        if matches!(panel.section(), Network | Bluetooth) {
            demand.approval = Provider::of(panel.section());
        }
        match panel.section() {
            Clock if self.cfg.enabled(Media) => demand.request(Media, true),
            Mic => demand.request(Mic, false),
            Battery if self.cfg.enabled(PowerProfiles) => {
                demand.request(Battery, true);
                demand.request(PowerProfiles, true);
            }
            Controls => {
                let items = &layout.collection;
                for &module in items.automatic.iter().chain(&items.pinned) {
                    if !matches!(module, Power | Lock) {
                        demand.request(module, !matches!(module, Audio | Mic));
                    }
                }
            }
            m => demand.request(m, true),
        }
    }

    /// UI rows are indices, never durable command targets. Retire row focus,
    /// details and gestures when the underlying adapter changes identity.
    pub(crate) fn receive(&mut self) -> Option<Invalidated> {
        let sys = self.state().system.as_ref()?;
        let before = sys.health;
        let items = sys.tray.items_revision;
        let token = self.approval().map(|v| v.token);
        if !self.devices.drain() {
            return None;
        }
        let sys = self.state().system.as_ref().unwrap();
        let after = sys.health;
        let same_items = items == sys.tray.items_revision;
        let changed_form = token != self.approval().map(|v| v.token);
        let replaced =
            |kind: Provider| before[kind as usize].revision != after[kind as usize].revision;
        if self
            .external
            .is_some_and(|kind| !after[kind as usize].feedback.busy())
        {
            self.external = None;
        }
        let mut invalidated = Provider::ALL.into_iter().any(replaced);
        if let Some(panel) = &mut self.panel {
            let m = panel.section();
            let changed = changed_form
                || match m {
                    Controls => invalidated,
                    Clock => replaced(Provider::Media) || replaced(Provider::Notifications),
                    Battery => replaced(Provider::Battery) || replaced(Provider::Profiles),
                    _ => Provider::of(m).is_some_and(replaced),
                };
            if changed_form {
                panel.location.scroll = 0;
            }
            if changed {
                panel.location.focus = None;
                panel.error = None;
                if matches!(panel.location.page, Page::Notice(_))
                    && replaced(Provider::Notifications)
                {
                    panel.pop();
                    panel.location.focus = None;
                }
                if matches!(panel.location.page, Page::Confirm(_))
                    && before[Provider::Session as usize].status == Status::Ready
                {
                    if !panel.pop() {
                        panel.location =
                            Location::new(Page::Message("会话已变化，请重新选择".into()));
                    }
                    panel.location.focus = None;
                }
                if matches!(
                    panel.location.page,
                    Page::Disconnect(..) | Page::Remove(..) | Page::Trust(..)
                ) {
                    panel.pop();
                }
                if matches!(
                    panel.location.page,
                    Page::Network(_)
                        | Page::Device(_)
                        | Page::Pair(_)
                        | Page::Credentials(_)
                        | Page::RadioPower(_)
                ) {
                    panel.pop();
                    panel.location.focus = None;
                    panel.error = Some("设备已变化，请重新选择");
                }
            }
            // A change unrelated to the panel (e.g. BlueZ appeared while a
            // volume slider is being dragged) must not abort that gesture.
            invalidated = changed;
        }
        // A DBusMenu refresh retires its row indices, but the Bar can
        // accept the next click before the first menu's frame callback.
        let menu_only = same_items
            && !changed_form
            && replaced(Provider::Tray)
            && !Provider::ALL
                .into_iter()
                .any(|p| p != Provider::Tray && replaced(p));
        Some(Invalidated {
            bar: !same_items || (invalidated && !menu_only),
            panel: invalidated,
        })
    }

    pub(crate) fn approval(&self) -> Option<crate::backend::Approval<'_>> {
        self.devices.approval()
    }
    pub(crate) fn edit_approval(&mut self, token: u64, text: Option<&str>) {
        self.devices.edit_approval(token, text);
    }
    pub(crate) fn reject_approval(&mut self) {
        if let Some(a) = self.approval() {
            let (token, kind) = (a.token, a.provider);
            self.devices.answer(token, false);
            let _ = self.devices.send(Command::Cancel(kind.module()));
        }
    }
    pub(crate) fn external_prompt(&self) -> bool {
        self.external.is_some()
    }

    pub(crate) fn radio_power(&mut self, output: &str, m: Module) {
        if !matches!(m, Network | Bluetooth) || !self.available(m) {
            return;
        }
        if self.state().is_mock() {
            self.command(if m == Network {
                Command::Wifi
            } else {
                Command::Bluetooth
            });
        } else if self.open(output, m, false)
            && !self.state().read_only()
            && self.state().ready(m)
            && let Some(sys) = &self.state().system
            && (m != Network || sys.wifi_available)
            && !sys.health(Provider::of(m).unwrap()).feedback.busy()
            && self
                .panel
                .as_ref()
                .is_some_and(|p| p.location.page == Page::Main(m))
        {
            self.push(Page::RadioPower(m));
        }
    }

    pub(crate) fn diagnostics(&self) -> serde_json::Value {
        self.devices.diagnostics()
    }

    pub fn reload(&mut self, cfg: Config) {
        self.close();
        if cfg.clipboard != self.cfg.clipboard || !cfg.enabled(Clipboard) {
            self.reset_clips(cfg.enabled(Clipboard));
        }
        if cfg.enabled(Nearby) != self.cfg.enabled(Nearby)
            || cfg.extensions.nearby != self.cfg.extensions.nearby
        {
            if cfg.enabled(Nearby)
                && let Some(session) = &mut self.nearby
            {
                // Replacing a user's snapshot can reuse the same revision and
                // action IDs. Invalidate targets from the old source as well.
                let generation = session.reconnect();
                let _ = session.receive(generation, &cfg.extensions.nearby.initial);
            } else {
                self.nearby = extension(&cfg);
            }
            self.visibility_until = None;
        }
        self.cfg = cfg;
    }
    pub fn available(&self, m: Module) -> bool {
        self.cfg.enabled(m)
            && (self.state().is_mock() || m != Night)
            && (m != Notifications
                || self.state().is_mock()
                || (self.cfg.modules.get(&Notifications) == Some(&true)
                    && !self.state().read_only()))
            && (!matches!(m, Tray | Clipboard)
                || !self.state().is_mock() && !self.state().read_only())
            && (m != Lock || !self.state().read_only())
            && (m != Battery || !self.state().is_mock() || self.state().battery.is_some())
            && (m != Nearby || self.nearby.is_some())
            && (m != Clock
                || [Calendar, Media, Notifications]
                    .into_iter()
                    .any(|x| self.available(x)))
    }
    pub fn open(&mut self, output: &str, module: Module, toggle: bool) -> bool {
        if !self.available(module) {
            return false;
        }
        let same = self
            .panel
            .as_ref()
            .is_some_and(|p| p.output == output && p.root == module);
        if same && !toggle {
            return true;
        }
        self.close();
        if same {
            return true;
        }
        let page = match module {
            Launcher if self.state().is_mock() => Page::Message("模拟启动器 · 不启动应用".into()),
            Launcher => {
                if let Some(wake) = self.wake.clone() {
                    self.programs = Some(super::search::Programs::new(
                        self.cfg.launcher.clone(),
                        wake,
                    ));
                }
                Page::Main(Launcher)
            }
            Keyboard => Page::Message("键盘布局 · 由合成器管理".into()),
            Display => Page::Message("显示器排列 · 由合成器管理".into()),
            Lock if self.state().is_mock() => Page::Message("模拟锁定 · 会话未锁定".into()),
            Lock => Page::Confirm(SessionAction::Lock),
            _ if !module.panel() => return false,
            _ => Page::Main(module),
        };
        self.panel = Some(Panel {
            output: output.into(),
            root: module,
            location: Location::new(page),
            month: self.now.date().with_day(1).unwrap(),
            notification_offset: 0,
            history: vec![],
            typed: 0,
            error: None,
            scan: None,
        });
        if module == Clipboard {
            self.filter_clips();
        }
        true
    }
    pub fn close(&mut self) {
        self.reject_approval();
        self.devices.revoke_approval();
        self.programs = None;
        self.search = Default::default();
        self.editor_epoch = self.editor_epoch.wrapping_add(1);
        if self.tray_pick.take().is_some() {
            let _ = self.devices.send(Command::TrayClose);
        }
        if let Some(ext) = &mut self.nearby {
            ext.cancel();
        }
        self.external = None;
        self.panel = None;
    }
    fn back(&mut self) {
        if self.clipboard_panel() {
            self.search = Default::default();
        }
        if self.tray_back() {
            return;
        }
        if let Some(ext) = &mut self.nearby {
            ext.cancel();
        }
        if self.panel.as_mut().is_some_and(|p| !p.pop()) {
            self.close();
        }
    }
    fn push(&mut self, page: Page) {
        if let Some(p) = &mut self.panel {
            p.push(page);
        }
        if self.clipboard_panel() {
            self.filter_clips();
        }
    }
    pub fn command(&mut self, cmd: Command) {
        if let Command::Session(action) = cmd
            && !self.state().is_mock()
        {
            if self.cfg.enabled(if action == SessionAction::Lock {
                Lock
            } else {
                Power
            }) && !self.state().read_only()
            {
                self.push(Page::Confirm(action));
            }
            return;
        }
        self.dispatch(cmd);
    }
    fn dispatch(&mut self, cmd: Command) {
        if let Err(error) = self.devices.send(cmd) {
            self.push(Page::Message(error.into()));
            return;
        }
        if !self.state().is_mock() {
            self.external = match cmd {
                Command::Session(_) => Some(Provider::Session),
                Command::Pair(_)
                    if self
                        .state()
                        .system
                        .as_ref()
                        .is_some_and(|sys| sys.agent != Some(Provider::Bluetooth)) =>
                {
                    Some(Provider::Bluetooth)
                }
                Command::ConnectNew(_)
                    if self
                        .state()
                        .system
                        .as_ref()
                        .is_some_and(|sys| sys.agent != Some(Provider::Network)) =>
                {
                    Some(Provider::Network)
                }
                _ => self.external,
            };
            if let Some(p) = &mut self.panel {
                p.error = None;
                if matches!(cmd, Command::Clear) {
                    p.notification_offset = 0;
                    p.location.focus = None;
                }
                if let Command::Session(action) = cmd {
                    p.location = Location::new(Page::SessionRequest(action));
                }
                if matches!(
                    cmd,
                    Command::Disconnect
                        | Command::Forget(_)
                        | Command::Remove(_)
                        | Command::Trust(_)
                ) {
                    p.pop(); // Retire the confirmation and the row it referenced.
                }
                if matches!(
                    cmd,
                    Command::Disconnect
                        | Command::Forget(_)
                        | Command::Remove(_)
                        | Command::Trust(_)
                        | Command::AutoConnect(_)
                        | Command::Wifi
                        | Command::Bluetooth
                        | Command::Pair(_)
                        | Command::ToggleDevice(_)
                        | Command::Connect(_)
                        | Command::ConnectNew(_)
                ) {
                    p.pop();
                    p.location.focus = None;
                }
            }
            return;
        }
        if let Some(p) = &mut self.panel {
            match cmd {
                Command::Connect(_)
                | Command::Disconnect
                | Command::Forget(_)
                | Command::Remove(_)
                | Command::Pair(_)
                | Command::Dismiss(_) => {
                    p.pop();
                }
                Command::Clear => {
                    p.notification_offset = 0;
                    p.location.focus = None;
                }
                Command::Session(a) => {
                    let msg = if a == SessionAction::Lock {
                        "模拟锁定 · 会话未锁定".into()
                    } else {
                        format!("模拟{} · 未执行", a.label())
                    };
                    p.location = Location::new(Page::Message(msg));
                    p.history.clear();
                }
                _ => {}
            }
        }
    }
    pub fn adjust(&mut self, slider: Slider, delta: i32) {
        if let Some(value) = self.state().level(slider) {
            self.command(Command::Set(
                slider,
                (value as i32 + delta).clamp(0, 100) as u8,
            ));
        }
    }
    pub fn activate(&mut self, output: &str, action: Action, value: Option<u8>, now: Instant) {
        match action {
            Action::Entry(module) if self.available(module) => match module {
                Mic => self.command(Command::Mic),
                Night => self.command(Command::Night),
                Tray => self.tray_overflow(output),
                _ => {
                    self.open(output, module, true);
                }
            },
            Action::Page(Page::Main(Audio))
                if self
                    .panel
                    .as_ref()
                    .is_some_and(|p| matches!(p.location.page, Page::Device(_))) =>
            {
                if self.available(Audio) {
                    // Changing the detailed subscription can reorder the devices.
                    // Back returns to the live list, never to a stale row index.
                    self.back();
                    self.push(Page::Main(Audio));
                }
            }
            Action::Page(page) => self.push(page),
            Action::Back => self.back(),
            Action::Close => self.close(),
            Action::Device(cmd) => self.command(cmd),
            Action::TrayItem(i) => self.tray_item(output, i, false),
            Action::Launch(i, option) => self.launch(i, option),
            Action::ProgramOptions(i) => self.program_options(i),
            Action::ProgramBack => self.program_back(),
            Action::ClipSelect(_)
            | Action::ClipRemove(_)
            | Action::ClipClear
            | Action::ClipPrivacy => self.clip_action(action),
            Action::ShowNotice(id) => {
                let Some(sys) = self.state().system.as_ref() else {
                    return;
                };
                if sys.notices.popup == Some(id)
                    && let Some(i) = sys
                        .notices
                        .items
                        .iter()
                        .position(|n| n.active && n.id == id)
                    && self.open(output, Notifications, false)
                {
                    self.push(Page::Notice(i));
                }
            }
            Action::Approval(token, accept) => {
                if self.panel.as_ref().is_some_and(|p| p.output == output)
                    && self.approval().is_some_and(|a| a.token == token)
                {
                    if accept {
                        self.devices.answer(token, true);
                    } else {
                        self.reject_approval();
                    }
                    if let Some(panel) = self.panel.as_mut() {
                        panel.location.focus = None;
                    }
                }
            }
            Action::ConfirmDevice(cmd, revision) => {
                let Some(panel) = self.panel.as_ref() else {
                    return;
                };
                let Some(kind) = Provider::of(panel.section()) else {
                    return;
                };
                let kind = if matches!(cmd, Command::Profile(_)) {
                    Provider::Profiles
                } else {
                    kind
                };
                let matches_page = match (&panel.location.page, cmd) {
                    (Page::Main(Battery | PowerProfiles), Command::Profile(mode)) => {
                        self.cfg.enabled(PowerProfiles)
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| s.profiles.modes.contains(&mode))
                    }
                    (Page::Confirm(a), Command::Session(b)) => {
                        *a == b
                            && self.available(if b == SessionAction::Lock {
                                Lock
                            } else {
                                Power
                            })
                            && !self.state().read_only()
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| s.session.supports(b))
                    }
                    (Page::RadioPower(Network), Command::Wifi)
                    | (Page::RadioPower(Bluetooth), Command::Bluetooth) => true,
                    (Page::Disconnect(i, origin), Command::Disconnect) => {
                        kind == Provider::Network
                            && *origin == revision
                            && self.state().connected == Some(*i)
                            && self.state().network().is_some()
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| s.network_details.can_disconnect)
                    }
                    (Page::Remove(Network, i, origin), Command::Forget(j)) => {
                        *origin == revision
                            && *i == j
                            && self.state().connected != Some(j)
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| s.network_details.removable.contains(&j))
                    }
                    (Page::Trust(i, origin), Command::Trust(j)) => {
                        *origin == revision
                            && *i == j
                            && kind == Provider::Bluetooth
                            && self.state().bluetooth_on
                            && self.state().devices.get(j).is_some_and(|d| d.paired)
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| s.bluetooth_details.can_set_trust.contains(&j))
                    }
                    (Page::Remove(Bluetooth, i, origin), Command::Remove(j)) => {
                        *origin == revision
                            && *i == j
                            && self.state().bluetooth_on
                            && self
                                .state()
                                .devices
                                .get(j)
                                .is_some_and(|d| d.paired && !d.connected)
                    }
                    (Page::Network(i), Command::AutoConnect(j)) => {
                        *i == j
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| s.network_details.editable.contains(&j))
                    }
                    (Page::Network(i), Command::Connect(j) | Command::ConnectNew(j)) => {
                        *i == j
                            && self.state().connected != Some(j)
                            && self.state().networks.get(j).is_some_and(|network| {
                                network.saved == matches!(cmd, Command::Connect(_))
                            })
                            && self
                                .state()
                                .system
                                .as_ref()
                                .is_some_and(|s| !s.network_details.unavailable.contains(&j))
                    }
                    (Page::Device(i), Command::Pair(j) | Command::ToggleDevice(j)) => *i == j,
                    _ => false,
                };
                if matches_page
                    && !self.state().read_only()
                    && panel.output == output
                    && self.state().system.as_ref().is_some_and(|s| {
                        let health = s.health(kind);
                        health.status == Status::Ready
                            && health.revision == revision
                            && !health.feedback.busy()
                    })
                {
                    self.dispatch(cmd);
                }
            }
            Action::Wifi(i) if !self.state().is_mock() => self.push(Page::Network(i)),
            Action::Wifi(i) => {
                let s = self.state();
                if s.connected == Some(i) {
                    self.push(Page::Network(i));
                } else if let Some(n) = s.networks.get(i) {
                    if n.secured && !n.saved {
                        self.push(Page::Credentials(i));
                    } else {
                        self.command(Command::Connect(i));
                    }
                }
            }
            Action::Submit(i) => {
                if let Some(p) = &mut self.panel
                    && p.location.page == Page::Credentials(i)
                {
                    if p.typed >= 8 {
                        self.command(Command::Connect(i));
                    } else {
                        p.error = Some("模拟口令至少 8 位");
                    }
                }
            }
            Action::Scan(m) if !self.state().is_mock() => self.command(Command::Scan(m)),
            Action::Scan(m) => {
                if let Some(p) = &mut self.panel
                    && p.location.page == Page::Main(m)
                {
                    p.scan = if p.scan.is_some() {
                        None
                    } else {
                        Some(now + Duration::from_millis(850))
                    };
                }
            }
            Action::Adjust(slider) => {
                if let Some(v) = value {
                    self.command(Command::Set(slider, v));
                } else if slider == Slider::Volume {
                    self.command(Command::Mute);
                }
            }
            Action::Seek => self.command(value.map_or(Command::PlayPause, Command::Seek)),
            Action::Today => {
                if let Some(p) = &mut self.panel {
                    p.month = self.now.date().with_day(1).unwrap();
                }
            }
            Action::Month(delta) => {
                if let Some(p) = &mut self.panel {
                    let offset = Months::new(delta.unsigned_abs());
                    let next = if delta < 0 {
                        p.month.checked_sub_months(offset)
                    } else {
                        p.month.checked_add_months(offset)
                    };
                    if let Some(date) = next.filter(|d| (1..=9999).contains(&d.year())) {
                        p.month = date;
                    }
                }
            }
            Action::Extension {
                generation,
                rev,
                id,
            } => {
                if self
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.output == output && p.location.page == Page::Main(Nearby))
                    && let Some(ext) = &mut self.nearby
                    && let Ok(req) = ext.select(generation, rev, &id, now)
                    && let Some(it) = ext
                        .snapshot()
                        .and_then(|s| s.items.iter().find(|it| it.action() == req.action))
                {
                    match it.clone() {
                        Item::Device { label, .. } => self.push(Page::Share(label)),
                        Item::Toggle { .. } => self.confirm_share(now),
                    }
                }
            }
            Action::ShareConfirm
                if self.panel.as_ref().is_some_and(|p| {
                    p.output == output && matches!(p.location.page, Page::Share(_))
                }) =>
            {
                self.confirm_share(now)
            }
            Action::Retry => {
                if let Some(ext) = &mut self.nearby {
                    self.visibility_until = None;
                    let generation = ext.reconnect();
                    let _ = ext.receive(generation, &self.cfg.extensions.nearby.initial);
                    if let Some(p) = &mut self.panel {
                        p.location.focus = None;
                    }
                }
            }
            _ => {}
        }
    }
    fn confirm_share(&mut self, now: Instant) {
        let Some(ext) = &mut self.nearby else {
            return;
        };
        let Some(id) = ext.pending().map(|a| a.request_id.clone()) else {
            return;
        };
        let Ok(action) = ext.acknowledge(ext.generation(), &id, now) else {
            self.expired();
            return;
        };
        let Some(mut snapshot) = ext.snapshot().cloned() else {
            return;
        };
        for item in &mut snapshot.items {
            if let Item::Toggle {
                value, action: id, ..
            } = item
                && *id == action.action
            {
                *value = !*value;
                if id == "visibility" {
                    self.visibility_until = value.then(|| now + Duration::from_secs(600));
                }
            }
        }
        let status = if action.action == "visibility" {
            "已更新模拟状态"
        } else {
            "模拟选择完成 · 未发送文件"
        };
        self.update_nearby(snapshot, status);
    }
    fn update_nearby(&mut self, mut snapshot: Snapshot, status: &'static str) -> bool {
        let Some(ext) = &mut self.nearby else {
            return false;
        };
        let Some(next) = snapshot.rev.checked_add(1) else {
            return false;
        };
        snapshot.rev = next;
        let bytes = serde_json::to_vec(&snapshot).expect("valid JSON");
        if ext.receive(ext.generation(), &bytes).is_err() {
            return false;
        }
        let Some(panel) = &mut self.panel else {
            return false;
        };
        if matches!(panel.location.page, Page::Share(_)) {
            panel.pop();
        }
        if panel.location.page != Page::Main(Nearby) {
            return false;
        }
        if let Some(Action::Extension { rev, .. }) = &mut panel.location.focus {
            *rev = next;
        }
        panel.error = Some(status);
        true
    }
    pub fn playing(&self) -> bool {
        self.panel
            .as_ref()
            .is_some_and(|p| matches!(p.location.page, Page::Main(Clock | Media)))
            && self.cfg.enabled(Media)
            && self.state().track.as_ref().is_some_and(|t| {
                t.playing
                    && self.state().system.as_ref().is_none_or(|s| {
                        let media = &s.media;
                        media.anchor.is_some()
                            && match media.rate_milli.cmp(&0) {
                                std::cmp::Ordering::Greater => {
                                    t.duration == 0 || t.position < t.duration
                                }
                                std::cmp::Ordering::Less => t.position > 0,
                                std::cmp::Ordering::Equal => false,
                            }
                    })
            })
    }
    pub fn progress(&mut self, elapsed: u32) {
        if self.playing() {
            self.devices.advance(elapsed);
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.panel
            .as_ref()
            .and_then(|p| p.scan)
            .into_iter()
            .chain(self.nearby.as_ref().and_then(Session::deadline))
            .chain(self.visibility_until)
            .chain(self.devices.deadline())
            .min()
    }
    fn expired(&mut self) {
        if let Some(p) = &mut self.panel
            && matches!(p.location.page, Page::Share(_))
        {
            p.pop();
            p.error = Some("选择超时 · 请重试");
        }
    }
    pub fn expire(&mut self, now: Instant) -> bool {
        let mut changed = self.devices.expire(now);
        if let Some(p) = &mut self.panel
            && p.scan.is_some_and(|end| now >= end)
        {
            p.scan = None;
            changed = true;
        }
        if self.nearby.as_mut().is_some_and(|s| s.expire(now)) {
            self.expired();
            changed = true;
        }
        if self.visibility_until.is_some_and(|t| now >= t) {
            self.visibility_until = None;
            if let Some(session) = &mut self.nearby
                && session.live()
                && let Some(mut snapshot) = session.snapshot().cloned()
            {
                for item in &mut snapshot.items {
                    if let Item::Toggle { value, action, .. } = item
                        && action == "visibility"
                    {
                        *value = false;
                    }
                }
                changed |= self.update_nearby(snapshot, "模拟可见时间已结束");
            }
        }
        changed
    }
    pub fn scroll(&mut self, frame: &Frame, delta: i32, position: Option<(f64, f64)>) {
        if self.scroll_programs(delta) || self.scroll_clips(delta) {
            return;
        }
        let Some(p) = &mut self.panel else {
            return;
        };
        if let Some((x, y)) = position {
            if let Some(target) = frame.hit(x, y)
                && let Action::Adjust(slider) = target.action
            {
                self.adjust(slider, -delta * 2);
                return;
            }
            if frame.notification_area.is_some_and(|r| r.contains(x, y))
                && p.scroll_notices(frame.notification_limit, delta)
            {
                p.location.focus = None;
                return;
            }
        }
        p.location.scroll = (p.location.scroll + delta * 42).clamp(0, frame.max_scroll);
        p.location.focus = None;
    }

    pub fn key(&mut self, frame: &Frame, key: Key, now: Instant) {
        if self.program_key(&key) || self.clip_key(&key) {
            return;
        }
        if let Some(a) = self.approval() {
            let token = a.token;
            match key {
                Key::Escape => {
                    self.reject_approval();
                    return;
                }
                Key::Backspace => {
                    self.edit_approval(token, None);
                    return;
                }
                Key::Enter
                    if a.editable && self.panel.as_ref().is_some_and(|p| p.focused().is_none()) =>
                {
                    self.devices.answer(token, true);
                    return;
                }
                _ => {}
            }
        }
        if matches!(key, Key::PageUp | Key::PageDown) && self.cycle_tray(&key) {
            return;
        }
        let Some(p) = &mut self.panel else {
            return;
        };
        if p.section() == Tray {
            match (key.clone(), p.focused()) {
                (Key::Right, Some(Action::TrayItem(i))) => {
                    let token = *i;
                    let output = p.output.clone();
                    self.tray_item(&output, token, true);
                    return;
                }
                (Key::Right, Some(Action::Device(Command::TraySelect(i))))
                    if self
                        .devices
                        .state()
                        .system
                        .as_ref()
                        .and_then(|s| s.tray.entries.get(*i))
                        .is_some_and(|item| item.submenu) =>
                {
                    let i = *i;
                    self.command(Command::TraySelect(i));
                    return;
                }
                (Key::Left, _) => {
                    self.back();
                    return;
                }
                _ => {}
            }
        }
        if key == Key::Escape {
            self.back();
            return;
        }
        if let Page::Credentials(i) = p.location.page {
            match key {
                Key::Character(count) => {
                    p.typed = p.typed.saturating_add(count).min(64);
                    p.error = None;
                    return;
                }
                Key::Backspace => {
                    p.typed = p.typed.saturating_sub(1);
                    p.error = None;
                    return;
                }
                Key::Enter if p.focused().is_none() => {
                    let output = p.output.clone();
                    self.activate(&output, Action::Submit(i), None, now);
                    return;
                }
                _ => {}
            }
        }
        // In a stacked hub the calendar has no focusable days. Keep paging
        // the outer viewport possible even when there are many notices.
        if matches!(key, Key::PageUp | Key::PageDown) {
            let delta = if key == Key::PageUp { -1 } else { 1 };
            let notice = match p.focused() {
                Some(Action::Page(Page::Notice(i))) => Some(*i),
                _ => None,
            };
            if (notice.is_some() || frame.max_scroll == 0)
                && p.scroll_notices(frame.notification_limit, delta)
            {
                if let Some(i) = notice {
                    p.location.focus = Some(Action::Page(Page::Notice(
                        i.saturating_add_signed(delta as isize),
                    )));
                }
            } else if frame.max_scroll > 0 {
                self.scroll(frame, delta, None);
            }
            return;
        }
        let current = p
            .focused()
            .and_then(|a| frame.targets.iter().position(|t| &t.action == a));
        let len = frame.targets.len();
        if len == 0 {
            return;
        }
        let index = match key {
            Key::Home => 0,
            Key::End => len - 1,
            Key::Left | Key::Right
                if matches!(p.focused(), Some(Action::Adjust(_) | Action::Seek)) =>
            {
                let direction = if key == Key::Left { -1 } else { 1 };
                if let Some(&Action::Adjust(slider)) = p.focused() {
                    self.adjust(slider, direction * 2);
                } else if let Some(t) = &self.state().track {
                    let pct = (u64::from(t.position) * 100 / u64::from(t.duration.max(1))).min(100)
                        as i32;
                    self.command(Command::Seek((pct + direction * 5).clamp(0, 100) as u8));
                }
                return;
            }
            Key::Left | Key::Right
                if matches!(p.location.page, Page::Main(Clock | Calendar))
                    && self.cfg.enabled(Calendar) =>
            {
                let output = p.output.clone();
                self.activate(
                    &output,
                    Action::Month(if key == Key::Left { -1 } else { 1 }),
                    None,
                    now,
                );
                return;
            }
            Key::Next | Key::Down | Key::Right => current.map_or(0, |i| (i + 1) % len),
            Key::Previous | Key::Up | Key::Left => current.map_or(len - 1, |i| (i + len - 1) % len),
            Key::Enter => {
                if let Some(i) = current {
                    let output = p.output.clone();
                    self.activate(&output, frame.targets[i].action.clone(), None, now);
                } else {
                    p.location.focus = Some(frame.targets[0].action.clone());
                }
                return;
            }
            Key::Delete => {
                if let Some(Action::Page(Page::Notice(i))) = p.focused() {
                    let i = *i;
                    p.location.focus = None;
                    self.command(Command::Dismiss(i));
                }
                return;
            }
            Key::Backspace => {
                self.back();
                return;
            }
            _ => return,
        };
        let target = &frame.targets[index];
        p.location.focus = Some(target.action.clone());
        let y = target.rect.y;
        let bottom = y + target.rect.h;
        let delta = if y < 0 {
            y
        } else {
            (bottom - frame.scene.h).max(0)
        };
        p.location.scroll = (p.location.scroll + delta).clamp(0, frame.max_scroll);
    }
}
