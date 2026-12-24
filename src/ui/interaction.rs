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
    pub(super) expanded: Option<u32>,
    pub(super) more: (usize, usize),
    pub cfg: Config,
    pub(crate) metrics: std::cell::OnceCell<Option<crate::render::TextMetrics>>,
    pub now: NaiveDateTime,
    pub panel: Option<Panel>,
    pub nearby: Option<Session>,
    visibility_until: Option<Instant>,
    external: Option<Provider>,
    pub(super) tray_pick: Option<super::tray::Pick>,
    pub(crate) wake: Option<smithay_client_toolkit::reexports::calloop::ping::Ping>,
    pub(super) programs: Option<super::search::Programs>,
    pub(super) catalog: super::search::Catalog,
    pub(super) icon_job: Option<std::sync::mpsc::Receiver<super::search::IconBatch>>,
    pub(super) search: super::search::Search,
    pub(super) clips: super::clips::Clips,
    pub(crate) editor_epoch: u64,
    // Only a successful activation from the same open panel may dismiss it.
    notice_pending: Option<(u64, u64)>,
    devices: Box<dyn Backend>,
}

impl Shell {
    pub fn new(cfg: Config, devices: impl Backend + 'static, now: NaiveDateTime) -> Self {
        let nearby = extension(&cfg);
        let mut devices = devices;
        if devices.state().is_mock() && cfg.services.read_only {
            devices.demand(Demand {
                services: cfg.services,
                ..Default::default()
            });
        }
        Self {
            cfg,
            expanded: None,
            more: (0, 0),
            devices: Box::new(devices),
            now,
            panel: None,
            nearby,
            visibility_until: None,
            external: None,
            tray_pick: None,
            wake: None,
            programs: None,
            catalog: Default::default(),
            icon_job: None,
            search: Default::default(),
            clips: Default::default(),
            editor_epoch: 0,
            notice_pending: None,
            metrics: Default::default(),
        }
    }
    pub(crate) fn measure(&self, text: &str, size: u8) -> i32 {
        if text.is_empty() {
            return 0;
        }
        // Headless layout tests may construct a Shell without a renderer.
        self.metrics
            .get_or_init(|| crate::render::TextMetrics::new(&self.cfg.theme, false).ok())
            .as_ref()
            .map_or(0, |m| m.width(text, size))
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
        demand.reading_notifications =
            matches!(panel.location.page, Page::Main(Notifications | Clock))
                && self.cfg.on_output(&panel.output, Notifications)
                && panel.notification_offset == 0
                && panel.location.scroll == 0
                && self.approval().is_none()
                && self.expanded.is_none()
                && panel
                    .focused()
                    .and_then(super::notices::generation)
                    .is_none();
        match panel.section() {
            Clock if self.cfg.on_output(&panel.output, Media) => demand.request(Media, true),
            Mic => demand.request(Mic, false),
            Battery if self.cfg.on_output(&panel.output, PowerProfiles) => {
                demand.request(Battery, true);
                demand.request(PowerProfiles, true);
            }
            Controls => {
                // An absent control is filtered out of the layout. Retiring
                // its subscription here would reset the status to Disabled
                // and immediately cause a fresh probe on every frame.
                let cfg = self.cfg.screen(&panel.output);
                let controls = &cfg.control_center;
                for module in self.state().hidden_hardware() {
                    if cfg.local(module)
                        && (controls.pinned.contains(&module)
                            || (controls.auto_collect
                                && module.collectable()
                                && !controls.exclude.contains(&module)))
                    {
                        demand.request(module, false);
                    }
                }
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
        let sys = self.state();
        let before = sys.health;
        let widths = super::bar::status_widths(sys);
        let items = sys.tray.items_revision;
        let token = self.approval().map(|v| v.token);
        let anchor = self
            .panel
            .as_ref()
            .and_then(|p| {
                sys.notices.items.get(p.notification_offset).filter(|_| {
                    p.notification_offset > 0
                        || p.location.scroll > 0
                        || self.expanded.is_some()
                        || p.focused().and_then(super::notices::generation).is_some()
                })
            })
            .map(|row| row.id);
        if !self.devices.drain() {
            return None;
        }
        let sys = self.state();
        let after = sys.health;
        let resized = widths != super::bar::status_widths(sys);
        let same_items = items == sys.tray.items_revision;
        let changed_form = token != self.approval().map(|v| v.token);
        let replaced = |kind: Provider| {
            let (old, new) = (before[kind as usize], after[kind as usize]);
            old.revision != new.revision || old.status != new.status
        };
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
                let notices = &self.devices.state().notices.items;
                if let Some(i) = anchor.and_then(|id| notices.iter().position(|n| n.id == id)) {
                    panel.notification_offset = i;
                } else {
                    panel.notification_offset = panel
                        .notification_offset
                        .min(notices.len().saturating_sub(1));
                }
                if !notices.iter().any(|n| Some(n.id) == self.expanded) {
                    self.expanded = None;
                }
                if !panel
                    .focused()
                    .and_then(super::notices::generation)
                    .is_some_and(|k| notices.iter().any(|n| n.generation == k))
                {
                    panel.location.focus = None;
                }
                panel.error = None;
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
                    Page::Network(_) | Page::Device(_) | Page::RadioPower(_)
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
        if let Some((ticket, epoch)) = self.notice_pending {
            let result = self.devices.result(Provider::Notifications, ticket);
            if result.is_some() || after[Provider::Notifications as usize].status != Status::Ready {
                self.notice_pending = None;
            }
            if self.editor_epoch == epoch && self.viewing_notices() {
                match result {
                    Some(Feedback::Success) => {
                        self.close();
                        invalidated = true;
                    }
                    Some(Feedback::Failed) => {
                        if let Some(p) = &mut self.panel {
                            p.error = Some("无法打开应用");
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(Invalidated {
            bar: resized || !same_items || (invalidated && !menu_only),
            panel: invalidated,
        })
    }

    pub fn approval(&self) -> Option<crate::backend::Approval<'_>> {
        self.devices.approval()
    }
    pub fn edit_approval(&mut self, token: u64, text: Option<&str>) {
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
        if self.open(output, m, false)
            && !self.state().read_only()
            && self.state().ready(m)
            && (m != Network || self.state().wifi.wifi_available)
            && !self
                .state()
                .health(Provider::of(m).unwrap())
                .feedback
                .busy()
            && self
                .panel
                .as_ref()
                .is_some_and(|p| p.location.page == Page::Main(m))
        {
            self.push(Page::RadioPower(m));
        }
    }

    pub(crate) fn diagnostics(&self) -> serde_json::Value {
        let mut stats = self.devices.diagnostics();
        if self.state().is_mock() {
            // Fixtures stay populated for deterministic re-enablement. A
            // disabled provider must not appear live in the public view.
            let mut enabled = Demand::default();
            for &module in Module::ALL {
                if self.cfg.enabled(module)
                    && !(module.info().background && self.state().read_only())
                {
                    enabled.request(module, false);
                }
            }
            for provider in Provider::ALL {
                if enabled.modules[provider as usize].is_none() {
                    stats[provider.module().topic()] = serde_json::json!({
                        "status": Status::Disabled, "feedback": Feedback::Idle
                    });
                }
            }
        }
        stats
    }

    pub fn reload(&mut self, cfg: Config) {
        let permissions = cfg.services.read_only != self.cfg.services.read_only
            || cfg.services.external_agents != self.cfg.services.external_agents
            || cfg.services.network_agent != self.cfg.services.network_agent
            || cfg.services.bluetooth_agent != self.cfg.services.bluetooth_agent;
        if permissions
            || self.panel.as_ref().is_some_and(|p| {
                !cfg.on_output(&p.output, p.root)
                    || !cfg.on_output(&p.output, p.section())
                    || (p.root == Launcher
                        && self.cfg.screen(&p.output).launcher != cfg.screen(&p.output).launcher)
                    || (p.root == Nearby && self.cfg.extensions != cfg.extensions)
            })
        {
            self.close();
        }
        if !cfg.enabled(Launcher) || cfg.launcher.history != self.cfg.launcher.history {
            self.catalog = Default::default();
        }
        if !cfg.enabled(Clipboard) || cfg.services.read_only {
            self.reset_clips(cfg.enabled(Clipboard));
        } else if cfg.clipboard != self.cfg.clipboard {
            self.configure_clips(&cfg.clipboard);
        }
        if cfg.theme.font != self.cfg.theme.font
            || cfg.theme.cjk_font != self.cfg.theme.cjk_font
            || cfg.theme.icon_font != self.cfg.theme.icon_font
        {
            self.metrics.take();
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
        if self.state().is_mock() && self.cfg.services.read_only != cfg.services.read_only {
            self.devices.demand(Demand {
                services: cfg.services,
                ..Default::default()
            });
        }
        self.cfg = cfg;
    }
    pub fn available(&self, m: Module) -> bool {
        self.cfg.enabled(m)
            && match m {
                Night => self.state().night.is_some() && !self.state().read_only,
                Notifications | Lock => !self.state().read_only,
                Tray | Clipboard => !self.state().is_mock() && !self.state().read_only,
                Battery => self.state().health(Provider::Battery).status != Status::Unsupported,
                Nearby => self.nearby.is_some(),
                _ => true,
            }
            && (m != Clock
                || self.cfg.clock_calendar()
                || [Calendar, Media, Notifications]
                    .into_iter()
                    .any(|x| self.available(x)))
    }
    pub fn open(&mut self, output: &str, module: Module, toggle: bool) -> bool {
        if !self.available(module) || !self.cfg.on_output(output, module) {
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
                        self.cfg.screen(output).launcher.clone(),
                        wake,
                        std::mem::take(&mut self.catalog),
                    ));
                }
                Page::Main(Launcher)
            }
            Keyboard => Page::Message("键盘布局 · 由合成器管理".into()),
            Display => Page::Message("显示器排列 · 由合成器管理".into()),
            Lock => Page::Confirm(SessionAction::Lock),
            _ if !module.panel() => return false,
            _ => Page::Main(module),
        };
        self.panel = Some(Panel {
            output: output.into(),
            root: module,
            keyboard_open: false,
            tray_all: false,
            location: Location::new(page),
            month: self.now.date().with_day(1).unwrap(),
            notification_offset: 0,
            history: vec![],
            error: None,
        });
        if module == Clipboard {
            self.filter_clips();
        }
        true
    }
    pub fn close(&mut self) {
        self.notice_pending = None;
        self.reject_approval();
        self.devices.revoke_approval();
        if let Some(programs) = self.programs.take() {
            self.catalog = programs.into_catalog();
        }
        self.clips.confirm = false;
        self.expanded = None;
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
            self.clips.confirm = false;
            self.editor_epoch = self.editor_epoch.wrapping_add(1);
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
        if matches!(cmd, Command::InvokeNotice(..) | Command::OpenNoticeApp(_)) {
            self.invoke_notice(cmd, None);
            return;
        }
        // Targeted writes can enter dispatch only through a live confirmation.
        if matches!(
            cmd,
            Command::Wifi
                | Command::Bluetooth
                | Command::Disconnect
                | Command::Connect(_)
                | Command::ConnectNew(_)
                | Command::Forget(_)
                | Command::AutoConnect(_)
                | Command::Pair(_)
                | Command::PairAndConnect(_)
                | Command::SetDeviceConnected(..)
                | Command::Trust(_)
                | Command::Remove(_)
                | Command::Profile(_)
        ) {
            return;
        }
        let module = match cmd {
            Command::Night => Some(Night),
            Command::Set(Slider::Microphone, _) | Command::Lower(Slider::Microphone, _) => {
                Some(Mic)
            }
            Command::Mic | Command::SelectInput(_) => Some(Mic),
            Command::Session(SessionAction::Lock) => Some(Lock),
            _ => crate::backend::provider(cmd).map(Provider::module),
        };
        if module.is_some_and(|m| !self.available(m)) {
            return;
        }
        if let Command::Session(action) = cmd {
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
    fn viewing_notices(&self) -> bool {
        self.panel
            .as_ref()
            .is_some_and(|p| matches!(p.location.page, Page::Main(Notifications | Clock)))
    }
    pub(crate) fn invoke_notice(&mut self, cmd: Command, token: Option<String>) {
        if !self.available(Notifications)
            || self.state().read_only()
            || self.state().is_mock()
            || self.notice_pending.is_some()
        {
            return;
        }
        let navigate = matches!(
            cmd,
            Command::InvokeNotice(_, None) | Command::OpenNoticeApp(_)
        );
        match self.devices.invoke_notice(cmd, token) {
            Ok(ticket) if navigate && self.viewing_notices() => {
                self.notice_pending = Some((ticket, self.editor_epoch));
            }
            Err(e) if self.viewing_notices() => {
                if let Some(p) = &mut self.panel {
                    p.error = Some(e);
                }
            }
            _ => {}
        }
    }
    fn dispatch(&mut self, cmd: Command) {
        if let Err(error) = self.devices.send(cmd) {
            self.push(Page::Message(error.into()));
            return;
        }
        if !self.state().is_mock() {
            self.external = match cmd {
                Command::Session(_) => Some(Provider::Session),
                Command::Pair(_) | Command::PairAndConnect(_)
                    if self.state().agent != Some(Provider::Bluetooth) =>
                {
                    Some(Provider::Bluetooth)
                }
                Command::ConnectNew(_) if self.state().agent != Some(Provider::Network) => {
                    Some(Provider::Network)
                }
                _ => self.external,
            };
        }
        let simulated = self.state().is_mock();
        if let Some(p) = &mut self.panel {
            p.error = None;
            match cmd {
                Command::Clear => {
                    p.notification_offset = 0;
                    p.location.focus = None;
                }
                Command::Session(action) => {
                    p.location = if simulated {
                        p.history.clear();
                        Location::new(Page::Message(format!("模拟{} · 未执行", action.label())))
                    } else {
                        Location::new(Page::SessionRequest(action))
                    };
                }
                Command::Disconnect
                | Command::Forget(_)
                | Command::Remove(_)
                | Command::Trust(_) => {
                    // Retire both the confirmation and the row it referenced.
                    p.pop();
                    p.pop();
                    p.location.focus = None;
                }
                Command::AutoConnect(_)
                | Command::Wifi
                | Command::Bluetooth
                | Command::Pair(_)
                | Command::PairAndConnect(_)
                | Command::SetDeviceConnected(..)
                | Command::Connect(_)
                | Command::ConnectNew(_) => {
                    p.pop();
                    p.location.focus = None;
                }
                _ => {}
            }
        }
    }
    pub fn adjust(&mut self, slider: Slider, delta: i32) {
        if let Some(command) = self.state().level(slider).and_then(|v| {
            slider.step(
                v,
                delta,
                self.panel
                    .as_ref()
                    .map_or(&self.cfg, |p| self.cfg.screen(&p.output))
                    .services
                    .volume_limit,
            )
        }) {
            self.command(command);
        }
    }
    pub fn activate(&mut self, output: &str, action: Action, value: Option<u8>, now: Instant) {
        match action {
            Action::Page(Page::Main(module)) | Action::Entry(module)
                if !self.cfg.on_output(output, module) => {}
            Action::Page(Page::Confirm(SessionAction::Lock))
            | Action::Device(Command::Session(SessionAction::Lock))
                if !self.cfg.on_output(output, Lock) => {}
            Action::Entry(module) if self.available(module) => match module {
                Mic if self.state().has_input() && !self.state().read_only() => {
                    self.command(Command::Mic)
                }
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
            Action::Page(page @ Page::Device(_)) => {
                // Only stop our own discovery session. Opening details is
                // never permission to start pairing or to toggle a link.
                if self.state().health(Provider::Bluetooth).feedback
                    == crate::backend::Feedback::Scanning
                {
                    self.command(Command::Cancel(Bluetooth));
                }
                self.push(page);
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
            | Action::ClipConfirm
            | Action::ClipCancel
            | Action::ClipPrivacy => self.clip_action(action),
            Action::ShowNotice(k) => {
                if let Some(n) = self
                    .state()
                    .notices
                    .items
                    .iter()
                    .find(|n| n.generation == k)
                {
                    self.expanded = (self.expanded != Some(n.id)).then_some(n.id);
                }
            }
            Action::MoreNotice(k, index) => self.more = (k, index),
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
                if self.accepts_device(output, cmd, revision) {
                    self.dispatch(cmd);
                }
            }
            Action::Wifi(i) => self.push(Page::Network(i)),
            Action::Scan(m) if matches!(m, Network | Bluetooth) => self.command(Command::Scan(m)),
            Action::Scan(_) => {}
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
        let media = &self.state().media;
        self.panel
            .as_ref()
            .is_some_and(|p| matches!(p.location.page, Page::Main(Clock | Media)))
            && self.cfg.enabled(Media)
            && self.state().ready(Media)
            && media.has_position()
            && media.track.as_ref().is_some_and(|t| {
                t.playing
                    && match media.rate_milli.cmp(&0) {
                        std::cmp::Ordering::Greater => t.duration == 0 || t.position < t.duration,
                        std::cmp::Ordering::Less => t.position > 0,
                        std::cmp::Ordering::Equal => false,
                    }
            })
    }
    pub fn progress(&mut self, elapsed: u32) {
        if self.playing() {
            self.devices.advance(elapsed);
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.nearby
            .as_ref()
            .and_then(Session::deadline)
            .into_iter()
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
                        .tray
                        .entries
                        .get(*i)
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
        // In a stacked hub the calendar has no focusable days. Keep paging
        // the outer viewport possible even when there are many notices.
        if matches!(key, Key::PageUp | Key::PageDown) {
            let delta = if key == Key::PageUp { -1 } else { 1 };
            let notice = p.focused().and_then(super::notices::generation);
            if (notice.is_some() || frame.max_scroll == 0)
                && p.scroll_notices(frame.notification_limit, delta)
            {
                if let Some(k) = notice {
                    let rows = &self.devices.state().notices.items;
                    p.location.focus = rows
                        .iter()
                        .position(|n| n.generation == k)
                        .and_then(|i| rows.get(i.saturating_add_signed(delta as isize)))
                        .map(super::notices::body_action);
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
                } else if let Some(t) = &self.state().media.track {
                    let pct = (u64::from(t.position) * 100 / u64::from(t.duration.max(1))).min(100)
                        as i32;
                    self.command(Command::Seek((pct + direction * 5).clamp(0, 100) as u8));
                }
                return;
            }
            Key::Left | Key::Right
                if matches!(p.location.page, Page::Main(Clock | Calendar))
                    && (self.cfg.on_output(&p.output, Calendar)
                        || self.cfg.screen(&p.output).clock_calendar()) =>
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
                }
                return;
            }
            Key::Delete => {
                if let Some(i) = p.focused().and_then(super::notices::generation) {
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

#[cfg(test)]
#[test]
fn absent_control_keeps_one_hotplug_listener_while_open() {
    use crate::backend::{Mock, compositor::Desktop};
    let cfg = Config::parse(
        "version=2\nlayout.control-center=['bluetooth','brightness','battery','power-profiles']",
    )
    .unwrap();
    let mut backend = Mock::default();
    for kind in [
        Provider::Bluetooth,
        Provider::Backlight,
        Provider::Battery,
        Provider::Profiles,
    ] {
        backend.report(kind, Status::Unsupported, Feedback::Idle);
    }
    let mut shell = Shell::new(cfg, backend, crate::preview::time());
    assert!(shell.open("DP-1", Controls, false));
    let layout = shell.layout("DP-1", 1024, &Desktop::default());
    assert!(layout.collection.is_empty());
    let mut demand = Demand::default();
    shell.panel_demand(&layout, &mut demand);
    for kind in [
        Provider::Bluetooth,
        Provider::Backlight,
        Provider::Battery,
        Provider::Profiles,
    ] {
        assert_eq!(demand.modules[kind as usize], Some(false));
    }
    assert_eq!(demand.modules.iter().flatten().count(), 4);
    assert!(demand.approval.is_none());
    shell.close();
    let mut detached = Demand::default();
    shell.panel_demand(&layout, &mut detached);
    assert_eq!(detached.modules.iter().flatten().count(), 0);
}
