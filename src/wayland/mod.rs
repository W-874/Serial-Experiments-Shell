//! One calloop dispatch point for Wayland, niri, local control, configuration
//! changes and the nearest actual deadline. There is no frame timer.
mod handlers;
mod ime;
mod input;
mod observe;
mod osd;
mod surface;
mod wallpaper;
mod watch;

use crate::{
    backend::{
        Demand, Mock, Native,
        compositor::{Compositor, Desktop, MockDesktop, Niri},
    },
    config::{Config, Module},
    ipc::{Op, Request, Server},
    layout::{Layout, Rect},
    render::{Align, Renderer, Scene},
    ui::{Action, Frame, Shell, Target},
};
use chrono::{Local, Timelike};
use serde_json::{Value, json};
use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    reexports::{
        calloop::{
            EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken, generic::Generic,
        },
        calloop_wayland_source::WaylandSource,
    },
    registry::RegistryState,
    seat::{SeatState, pointer::ThemedPointer},
    shell::wlr_layer::LayerShell,
    shm::Shm,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use surface::{Role, Silent, Surface};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{
        wl_keyboard::WlKeyboard, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    viewporter::client::wp_viewporter::WpViewporter,
};

type Result<T> = std::result::Result<T, String>;
struct Platform {
    qh: QueueHandle<App>,
    compositor: CompositorState,
    shell: LayerShell,
    shm: Shm,
    viewporter: Option<WpViewporter>,
    text_input: Option<ZwpTextInputManagerV3>,
    fractional: Option<WpFractionalScaleManagerV1>,
}
struct Screen {
    output: WlOutput,
    name: String,
    w: i32,
    h: i32,
    scale: i32,
    bar: Option<Surface>,
    outside: Option<Surface>,
    panel: Option<Surface>,
    tooltip: Option<Surface>,
    popup: Option<Surface>,
    osd: Option<Surface>,
    wallpaper: Option<Surface>,
}
impl Screen {
    fn layers_mut(&mut self) -> impl Iterator<Item = &mut Surface> {
        self.bar
            .iter_mut()
            .chain(&mut self.panel)
            .chain(&mut self.outside)
            .chain(&mut self.tooltip)
            .chain(&mut self.popup)
            .chain(&mut self.osd)
            .chain(&mut self.wallpaper)
    }
    fn layer(&mut self, wl: &Platform, role: Role, rect: Rect) -> Result<&mut Surface> {
        let slot = match role {
            Role::Bar => &mut self.bar,
            Role::Panel => &mut self.panel,
            Role::Outside => &mut self.outside,
            Role::Tooltip => &mut self.tooltip,
            Role::Popup => &mut self.popup,
            Role::Osd => &mut self.osd,
            Role::Wallpaper => &mut self.wallpaper,
        };
        if slot.is_none() {
            *slot = Some(Surface::create(wl, role, &self.output, rect, self.scale)?);
        }
        Ok(slot.as_mut().unwrap())
    }
    fn layers(&self) -> impl Iterator<Item = &Surface> {
        self.bar
            .iter()
            .chain(&self.panel)
            .chain(&self.outside)
            .chain(&self.tooltip)
            .chain(&self.popup)
            .chain(&self.osd)
            .chain(&self.wallpaper)
    }
}
#[derive(Default)]
struct Counters {
    wakeups: u64,
    frames: u64,
    damage_pixels: u64,
    auxiliary: u64,
    reloads: u64,
    rejected: u64,
    first_frame: Option<u128>,
}

struct Hover {
    output: String,
    role: Role,
    target: Target,
    deadline: Option<Instant>,
    shown: bool,
}

struct App {
    wl: Platform,
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    screens: Vec<Screen>,
    readers: observe::Readers,
    osd: Option<osd::Osd>,
    last_output: Option<String>,
    wallpapers: wallpaper::Wallpapers,
    pointer: Option<(WlSeat, ThemedPointer)>,
    keyboard: Option<(WlSeat, WlKeyboard)>,
    keyboard_focus: bool,
    named_display: bool,
    ime: Option<ime::Editor>,
    hover: Option<Hover>,
    drag: Option<Target>,
    shell: Shell,
    renderer: Renderer,
    mock: Option<MockDesktop>,
    niri: Option<Niri>,
    niri_token: Option<RegistrationToken>,
    retry: Option<Instant>,
    retry_secs: u64,
    config: PathBuf,
    icons: bool,
    fixed: bool,
    dirty: bool,
    quitting: bool,
    next_second: Option<Instant>,
    next_minute: Option<Instant>,
    started: Instant,
    stats: Counters,
}

impl App {
    fn surface_mut(&mut self, surface: &WlSurface) -> Option<&mut Surface> {
        self.screens
            .iter_mut()
            .flat_map(Screen::layers_mut)
            .find(|s| s.surface() == surface)
    }
    fn desktop(&self, name: &str) -> Desktop {
        if let Some(mock) = &self.mock {
            mock.desktop(name)
        } else {
            self.niri
                .as_ref()
                .map(|n| n.desktop(name))
                .unwrap_or_default()
        }
    }
    fn view(&self, index: usize, role: Role) -> Option<Frame> {
        let screen = self.screens.get(index)?;
        if screen.layers().any(|s| s.role == role && s.stale_targets) {
            return None;
        }
        let desktop = self.desktop(&screen.name);
        let layout = self.shell.layout(&screen.name, screen.w, &desktop);
        match role {
            Role::Bar => Some(
                self.shell
                    .bar(&screen.name, screen.w, &desktop, &layout, None),
            ),
            Role::Popup => self.shell.popup(screen.w, None),
            Role::Panel => self.shell.panel_frame(&layout, screen.w, screen.h, None),
            _ => None,
        }
    }
    fn show(&mut self, index: usize, role: Role, rect: Rect, scene: Scene) -> Result<()> {
        let surface = self.screens[index].layer(&self.wl, role, rect)?;
        if let Some(d) = surface.show(&self.wl, &mut self.renderer, rect, scene)? {
            self.stats.frames += 1;
            self.stats.damage_pixels += (d.w * d.h) as u64;
            self.stats
                .first_frame
                .get_or_insert_with(|| self.started.elapsed().as_micros());
        }
        Ok(())
    }
    fn hover_action(&self, name: &str, role: Role) -> Option<&Action> {
        self.hover
            .as_ref()
            .filter(|h| h.output == name && h.role == role)
            .map(|h| &h.target.action)
    }
    fn sync_devices(&mut self) {
        if self.mock.is_some() {
            return;
        }
        let mut demand = Demand {
            services: self.shell.cfg.services,
            notifications: self.shell.cfg.notifications,
            ..Default::default()
        };
        for screen in &self.screens {
            let name = &screen.name;
            let bar = self.shell.cfg.bar_for(name);
            if bar.enable {
                for m in bar.right {
                    if self.shell.cfg.enabled(m)
                        && !matches!(
                            m,
                            Module::Power | Module::Lock | Module::Tray | Module::Notifications
                        )
                    {
                        demand.request(m, false);
                    }
                }
            }
            let has_panel = self.shell.panel.as_ref().is_some_and(|p| p.output == *name);
            if has_panel || self.shell.available(Module::Tray) {
                let layout = self.shell.layout(name, screen.w, &self.desktop(name));
                demand.tray_limit = demand.tray_limit.max(layout.tray_visible);
                if has_panel {
                    self.shell.sync_tray(&layout);
                    self.shell.panel_demand(&layout, &mut demand);
                }
            }
        }
        // Exclusive names are opt-in, even when the bar is disabled.
        for module in [Module::Notifications, Module::Tray] {
            if self.shell.cfg.enabled(module) {
                demand.request(module, false);
            }
        }
        if self.wants_osd() {
            for kind in osd::SOURCES {
                if self.shell.cfg.enabled(kind) {
                    demand.request(kind, false);
                }
            }
        } else {
            self.osd = None;
        }
        self.readers.demand(&self.shell, &mut demand);
        self.shell.demand(demand);
        self.shell.sync_clipboard(self.named_display);
    }

    fn receive_devices(&mut self) {
        let before = osd::Levels::observed(self.shell.state());
        let Some(invalidated) = self.shell.receive() else {
            return;
        };
        self.update_osd(before);
        if invalidated.panel {
            self.clear_input();
        } else if invalidated.bar && self.hover.as_ref().is_some_and(|h| h.role == Role::Bar) {
            self.hover = None;
        }
        if invalidated.panel || invalidated.bar {
            // An input event can arrive after an adapter update but before
            // its replacement frame is submitted, including while queued.
            for layer in self.screens.iter_mut().flat_map(Screen::layers_mut) {
                layer.stale_targets |= if layer.role == Role::Bar {
                    invalidated.bar
                } else {
                    invalidated.panel
                };
            }
        }
        self.dirty = true;
    }

    fn paint(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        self.wallpapers.sync(&self.shell.cfg, &self.screens);
        self.shell.request_icons();
        // A compositor need not deliver leave for a surface we already
        // destroyed. A newly created panel must wait for its own enter.
        if !self.shell.panel.as_ref().is_some_and(|p| {
            self.screens
                .iter()
                .any(|s| s.name == p.output && s.panel.is_some())
        }) {
            // Disable before destroying the focused wl_surface. Some
            // compositors cannot deliver a late deactivate to the input method.
            self.ime = None;
            self.keyboard_focus = false;
        }
        for i in 0..self.screens.len() {
            let screen = &self.screens[i];
            let (w, h, name) = (screen.w, screen.h, screen.name.clone());
            let desktop = self.desktop(&name);
            let layout = self.shell.layout(&name, w, &desktop);
            let bar = layout.height;
            if let Some((rect, scene)) = self.wallpapers.scene(screen, self.wl.viewporter.is_some())
            {
                self.show(i, Role::Wallpaper, rect, scene)?;
            } else {
                self.screens[i].wallpaper = None;
            }
            if bar > 0 {
                let frame = self.shell.bar(
                    &name,
                    w,
                    &desktop,
                    &layout,
                    self.hover_action(&name, Role::Bar),
                );
                self.show(i, Role::Bar, frame.scene.bounds(), frame.scene)?;
            } else {
                self.screens[i].bar = None;
            }
            let open = self.shell.panel.as_ref();
            let panel = open.filter(|p| p.output == name).and_then(|p| {
                let frame =
                    self.shell
                        .panel_frame(&layout, w, h, self.hover_action(&name, Role::Panel))?;
                let mut rect = layout.panel_rect(p.root, w, (frame.scene.w, frame.scene.h));
                if p.root == Module::Tray
                    && let Some(cell) = self.shell.tray_anchor(&layout)
                {
                    rect.x = (cell.cx() - rect.w / 2).clamp(0, w - rect.w);
                }
                Some((rect, frame))
            });
            let bounds = panel.as_ref().map(|(rect, _)| *rect);
            let popup = (i == self.active_screen())
                .then(|| self.shell.popup(w, self.hover_action(&name, Role::Popup)))
                .flatten()
                .and_then(|frame| {
                    let rect = Rect::new(w - frame.scene.w, bar, frame.scene.w, frame.scene.h);
                    (rect.h <= h - bar && bounds.and_then(|r| r.intersect(rect)).is_none())
                        .then_some((rect, frame))
                });
            if open.is_some() && h > bar && !self.shell.external_prompt() {
                let r = Rect::new(0, bar, w, h - bar);
                let outside = self.screens[i].layer(&self.wl, Role::Outside, r)?;
                if outside.outside(&self.wl, r, [bounds, popup.as_ref().map(|(rect, _)| *rect)])? {
                    self.stats.auxiliary += 1;
                }
            } else {
                self.screens[i].outside = None;
            }
            let tip = self.tooltip(&name, &layout, w, h, panel.as_ref());
            if let Some((r, frame)) = panel {
                self.show(i, Role::Panel, r, frame.scene)?;
                if let Some(surface) = &mut self.screens[i].panel {
                    surface.keyboard(!self.shell.external_prompt());
                }
            } else {
                self.screens[i].panel = None;
            }
            if let Some((rect, frame)) = popup {
                self.show(i, Role::Popup, rect, frame.scene)?;
            } else {
                self.screens[i].popup = None;
            }
            if let Some((rect, scene)) = tip {
                self.show(i, Role::Tooltip, rect, scene)?;
            } else {
                self.screens[i].tooltip = None;
            }
            if let Some((rect, scene)) = self.osd.as_ref().and_then(|o| {
                o.view(
                    &self.shell.cfg,
                    &self.screens[i],
                    i == self.active_screen(),
                    bar,
                )
            }) {
                self.show(i, Role::Osd, rect, scene)?;
            } else {
                self.screens[i].osd = None;
            }
        }
        Ok(())
    }

    fn active_screen(&self) -> usize {
        let name = self
            .niri
            .as_ref()
            .and_then(Compositor::focused_output)
            .or_else(|| self.shell.panel.as_ref().map(|p| p.output.as_str()))
            .or(self.last_output.as_deref());
        self.screens
            .iter()
            .position(|s| Some(s.name.as_str()) == name)
            .unwrap_or(0)
    }

    fn tooltip(
        &self,
        name: &str,
        layout: &Layout,
        w: i32,
        h: i32,
        panel: Option<&(Rect, Frame)>,
    ) -> Option<(Rect, Scene)> {
        let (target, r) =
            if let Some(hover) = self.hover.as_ref().filter(|v| v.output == name && v.shown) {
                let mut rect = hover.target.rect;
                if hover.role == Role::Panel {
                    let (panel, _) = panel?;
                    rect = rect.translate(panel.x, panel.y);
                }
                (&hover.target, rect)
            } else {
                let (panel, frame) = panel?;
                let focus = self.shell.panel.as_ref()?.focused()?;
                let target = frame.find(focus)?;
                // Keyboard users also need tooltips on unlabelled icons and clipped text.
                if target.rect.w > 90 && !overflows(target) {
                    return None;
                }
                (target, target.rect.translate(panel.x, panel.y))
            };
        let size = name_width(&target.name) + 20;
        if target.action == Action::Hint && size < r.w {
            return None;
        }
        let width = size.min(w).max(1);
        let x = (r.cx() - width / 2).clamp(0, w - width);
        let y = if r.y + r.h + 26 <= h {
            r.y + r.h
        } else {
            (r.y - 26).max(layout.height)
        };
        let t = &self.shell.cfg.theme;
        let mut scene = Scene::new(width, 26, t.hover);
        scene.text(
            Rect::new(8, 0, width - 16, 26),
            &target.name,
            13,
            t.foreground,
            Align::Center,
        );
        Some((Rect::new(x, y, width, 26), scene))
    }
    fn reload(&mut self) -> Result<()> {
        let cfg = Config::load(&self.config, false)?;
        if self.shell.cfg.theme.font != cfg.theme.font
            || self.shell.cfg.theme.cjk_font != cfg.theme.cjk_font
            || self.shell.cfg.theme.icon_font != cfg.theme.icon_font
            || self.shell.cfg.theme.media_cover != cfg.theme.media_cover
            || cfg.theme.media_cover.is_some()
        {
            self.renderer = Renderer::new(&cfg.theme, self.icons)?;
            self.dirty = true;
            for screen in &mut self.screens {
                for surface in screen.layers_mut() {
                    surface.reset_buffers();
                }
            }
        }
        if cfg.enabled(Module::Wallpaper) || self.shell.cfg.enabled(Module::Wallpaper) {
            self.wallpapers.reload();
            self.dirty = true;
        }
        if self.shell.cfg != cfg {
            self.osd = None;
            self.shell.reload(cfg);
            self.clear_input();
            self.dirty = true;
        }
        self.stats.reloads += 1;
        Ok(())
    }
    fn clear_input(&mut self) {
        self.hover = None;
        self.drag = None;
    }

    fn control(&mut self, req: Request) -> Result<Value> {
        match req.op {
            Op::Open | Op::Toggle => {
                let module = req
                    .panel
                    .as_deref()
                    .and_then(Module::from_panel)
                    .ok_or("invalid-panel")?;
                if !self.shell.cfg.enabled(module) {
                    return Err("disabled".into());
                }
                let focused = self.niri.as_ref().and_then(Compositor::focused_output);
                let screen = if let Some(name) = req.output {
                    self.screens
                        .iter()
                        .find(|screen| screen.name == name)
                        .ok_or("output-unavailable")?
                } else {
                    self.screens
                        .iter()
                        .find(|screen| Some(&*screen.name) == focused)
                        .or(self.screens.first())
                        .ok_or("no-output")?
                };
                let opened = if module == Module::Tray {
                    let layout =
                        self.shell
                            .layout(&screen.name, screen.w, &self.desktop(&screen.name));
                    self.shell
                        .open_tray(&screen.name, &layout, req.op == Op::Toggle)
                } else {
                    self.shell.open(&screen.name, module, req.op == Op::Toggle)
                };
                if !opened {
                    return Err("unavailable".into());
                }
                self.clear_input();
                self.dirty = true;
            }
            Op::Close => {
                self.shell.close();
                self.clear_input();
                self.dirty = true;
            }
            Op::Reload => {
                self.reload().inspect_err(|_| self.stats.rejected += 1)?;
            }
            Op::Stats => return Ok(self.diagnostics()),
            Op::Quit => self.quitting = true,
        }
        Ok(json!({"panel":self.shell.panel.as_ref().map(|p|p.root.id())}))
    }
    fn diagnostics(&self) -> Value {
        let area = |slot: &Option<Surface>| {
            slot.as_ref().filter(|s| s.configured).map(|s| {
                json!({
                    "x": s.rect.x, "y": s.rect.y,
                    "width": s.rect.w, "height": s.rect.h,
                    "scale120": s.scale,
                })
            })
        };
        let outputs = self
            .screens
            .iter()
            .map(|screen| {
                let desktop = self.desktop(&screen.name);
                let active = desktop.workspaces.iter().find(|w| w.active);
                json!({
                    "name": screen.name, "width": screen.w, "height": screen.h,
                    "bar": area(&screen.bar), "panel": area(&screen.panel), "popup":area(&screen.popup),
                    "osd":area(&screen.osd), "wallpaper":area(&screen.wallpaper),
                    "shmBytes": screen.layers().map(Surface::memory).sum::<usize>(),
                    "surfaces": screen.layers().count(),
                    "slots": screen.layers().map(Surface::slot_count).sum::<usize>(),
                    "trayVisible": self.shell.layout(&screen.name,screen.w,&desktop).tray_visible,
                    "workspaces": desktop.workspaces.len(),
                    "activeWorkspace": active.map(|w| w.id),
                    "hasTitle": desktop.title.as_deref().is_some_and(|s| s != "Desktop"),
                })
            })
            .collect::<Vec<_>>();
        json!({
            "outputs": outputs,
            "readers":self.readers.len(),
            "services": self.shell.diagnostics(),
            "launcher": self.shell.launcher_stats(),
            "clipboard":self.shell.clipboard_stats(),
            "osd":self.osd.as_ref().map(osd::Osd::diagnostics),
            "wallpaper":self.wallpapers.diagnostics(),
            "panel": self.shell.panel.as_ref().map(|p| p.root.id()),
            "panelOutput": self.shell.panel.as_ref().map(|p| &p.output),
            "keyboardFocus": self.keyboard_focus,
            "niri": self.niri.as_ref().is_some_and(Niri::connected),
            "niriListening": self.niri_token.is_some(),
            "playing": self.shell.playing(),
            "timers": {
                "minute": self.next_minute.is_some(),
                "progress": self.next_second.is_some(),
                "operation": self.shell.deadline().is_some(),
                "clipboard": self.shell.clipboard_deadline().is_some(),
                "reconnect": self.retry.is_some(),
                "tooltip": self.hover.as_ref().is_some_and(|h| h.deadline.is_some()),
            },
            "frames": self.stats.frames, "wakeups": self.stats.wakeups,
            "damagePixels": self.stats.damage_pixels, "auxiliary": self.stats.auxiliary,
            "firstFrameUs": self.stats.first_frame, "glyphs": self.renderer.glyphs(),
            "reloads": self.stats.reloads, "rejected": self.stats.rejected,
        })
    }
}

fn name_width(s: &str) -> i32 {
    s.chars().map(|c| if c.is_ascii() { 8 } else { 13 }).sum()
}
fn overflows(target: &Target) -> bool {
    name_width(&target.name) > target.rect.w - 100
}

impl App {
    fn interested_in_niri(&self) -> bool {
        (self.wants_osd() && self.shell.cfg.osd.output == "active")
            || self.screens.iter().any(|s| {
                let bar = self.shell.cfg.bar_for(&s.name);
                bar.enable
                    && bar.left.iter().any(|&m| {
                        matches!(m, Module::Workspaces | Module::Title) && self.shell.cfg.enabled(m)
                    })
            })
    }
    fn reconnect_later(&mut self) {
        if let Some(n) = self.niri.as_mut() {
            n.disconnect();
        }
        self.niri_token = None;
        self.retry = Some(Instant::now() + Duration::from_secs(self.retry_secs));
        self.retry_secs = (self.retry_secs * 2).min(60);
        self.dirty = true;
    }
    fn sync_niri(&mut self, handle: LoopHandle<'_, Self>, now: Instant) -> Result<()> {
        if self.niri.is_none() {
            return Ok(());
        }
        if !self.interested_in_niri() {
            if let Some(token) = self.niri_token.take() {
                handle.remove(token);
                if let Some(n) = self.niri.as_mut() {
                    n.disconnect();
                }
            }
            self.retry = None;
            return Ok(());
        }
        if self.niri_token.is_some() || self.retry.is_some_and(|at| at > now) {
            return Ok(());
        }
        self.retry = None;
        let socket = match self.niri.as_mut().unwrap().connect() {
            Ok(stream) => stream,
            Err(e) => {
                if self.retry_secs == 1 {
                    eprintln!(
                        "ses: niri IPC unavailable ({e}), continuing without compositor data"
                    );
                }
                self.reconnect_later();
                return Ok(());
            }
        };
        let token = handle
            .insert_source(
                Generic::new(socket, Interest::READ, Mode::Level),
                |_, fd, app| {
                    let Some(niri) = app.niri.as_mut() else {
                        return Ok(PostAction::Remove);
                    };
                    match niri.read(&**fd) {
                        Ok(changed) => {
                            app.dirty |= changed;
                            if niri.connected() {
                                app.retry_secs = 1;
                            }
                            Ok(PostAction::Continue)
                        }
                        Err(_) => {
                            app.reconnect_later();
                            Ok(PostAction::Remove)
                        }
                    }
                },
            )
            .map_err(|e| e.to_string())?;
        self.niri_token = Some(token);
        Ok(())
    }
    fn timers(&mut self, now: Instant) {
        self.dirty |= self.shell.expire(now);
        self.dirty |= self.shell.retry_clipboard(now);
        if self.osd.as_ref().is_some_and(|o| o.until <= now) {
            self.osd = None;
            self.dirty = true;
        }
        if let Some(h) = &mut self.hover
            && h.deadline.is_some_and(|d| d <= now)
        {
            h.deadline = None;
            h.shown = true;
            self.dirty = true;
        }
        let clock = !self.fixed
            && (self.shell.panel.as_ref().is_some_and(|p| {
                matches!(p.root, Module::Clock | Module::Calendar)
                    && self.shell.cfg.enabled(Module::Calendar)
            }) || self.shell.cfg.enabled(Module::Clock)
                && self.screens.iter().any(|s| {
                    let bar = self.shell.cfg.bar_for(&s.name);
                    bar.enable && bar.center.contains(&Module::Clock)
                }));
        if !clock {
            self.next_minute = None;
        } else if self.next_minute.is_none_or(|d| d <= now) {
            let time = Local::now().naive_local();
            self.shell.now = time;
            let millis = 60_000 - time.second() * 1000 - time.nanosecond() / 1_000_000;
            self.next_minute = Some(now + Duration::from_millis(millis as u64));
            self.dirty = true;
        }
        if self.shell.playing() && !self.fixed {
            let due = self.next_second.get_or_insert(now + Duration::from_secs(1));
            if *due <= now {
                let elapsed = 1 + now.duration_since(*due).as_secs();
                self.shell.progress(elapsed.min(u32::MAX as u64) as u32);
                *due += Duration::from_secs(elapsed);
                self.dirty = true;
            }
        } else {
            self.next_second = None;
        }
    }
    fn timeout(&self) -> Option<Duration> {
        [
            self.shell.deadline(),
            self.shell.clipboard_deadline(),
            self.readers.deadline(),
            self.osd.as_ref().map(|o| o.until),
            self.retry,
            self.next_second,
            self.next_minute,
            self.hover.as_ref().and_then(|h| h.deadline),
        ]
        .into_iter()
        .flatten()
        .min()
        .map(|deadline| deadline.saturating_duration_since(Instant::now()))
    }
}

pub struct Options {
    pub config: Option<PathBuf>,
    pub mock: bool,
    pub read_only: bool,
    pub fixed: bool,
    pub icons: bool,
}

pub fn run(options: Options) -> Result<()> {
    let started = Instant::now();
    let optional = options.config.is_none();
    let path = options
        .config
        .or_else(Config::default_path)
        .ok_or("no XDG_CONFIG_HOME or HOME")?;
    let config = std::path::absolute(path).map_err(|e| e.to_string())?;
    // Cover changes during initial font loading and Wayland setup.
    let config_watch = watch::watch(&config);
    let cfg = Config::load(&config, optional)?;
    let named_display = std::env::var_os("WAYLAND_SOCKET").is_none();
    let conn = Connection::connect_to_env().map_err(|e| {
        format!("Wayland connection failed: {e}; try ses render hub for offline preview")
    })?;
    let (globals, queue) = registry_queue_init::<App>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let platform = Platform {
        compositor: CompositorState::bind(&globals, &qh)
            .map_err(|e| format!("wl_compositor unavailable: {e}"))?,
        shell: LayerShell::bind(&globals, &qh).map_err(
            |_| "compositor lacks zwlr_layer_shell_v1. Use ses render for offline previews",
        )?,
        shm: Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm unavailable: {e}"))?,
        fractional: globals.bind(&qh, 1..=1, Silent).ok(),
        viewporter: globals.bind(&qh, 1..=1, Silent).ok(),
        text_input: globals.bind(&qh, 1..=1, Silent).ok(),
        qh: qh.clone(),
    };
    let server = Server::bind().map_err(|e| e.to_string())?;
    let now = if options.fixed {
        crate::preview::time()
    } else {
        Local::now().naive_local()
    };
    let mut event_loop: EventLoop<App> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let mut shell = if options.mock {
        eprintln!("ses: Mock · simulated devices and desktop only");
        Shell::new(cfg.clone(), Mock::new(options.read_only), now)
    } else {
        let (ping, source) = smithay_client_toolkit::reexports::calloop::ping::make_ping()
            .map_err(|e| e.to_string())?;
        event_loop
            .handle()
            .insert_source(source, |_, _, app| app.receive_devices())
            .map_err(|e| e.to_string())?;
        Shell::new(cfg.clone(), Native::new(ping, options.read_only), now)
    };
    if !options.mock {
        let (wake, source) = smithay_client_toolkit::reexports::calloop::ping::make_ping()
            .map_err(|e| e.to_string())?;
        event_loop
            .handle()
            .insert_source(source, |_, _, app| {
                if app.shell.receive_clips() {
                    for screen in &mut app.screens {
                        if let Some(layer) = &mut screen.panel {
                            layer.stale_targets = true;
                        }
                    }
                    app.clear_input();
                    app.dirty = true;
                }
                if app.shell.receive_background() {
                    app.clear_input();
                    app.dirty = true;
                }
            })
            .map_err(|e| e.to_string())?;
        shell.wake = Some(wake);
    }
    let (wallpaper_ping, source) =
        smithay_client_toolkit::reexports::calloop::ping::make_ping().map_err(|e| e.to_string())?;
    event_loop
        .handle()
        .insert_source(source, |_, _, app| app.dirty = true)
        .map_err(|e| e.to_string())?;
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        wl: platform,
        seats: SeatState::new(&globals, &qh),
        screens: Vec::new(),
        readers: observe::Readers::default(),
        osd: None,
        wallpapers: wallpaper::Wallpapers::new(wallpaper_ping),
        last_output: None,
        pointer: None,
        keyboard: None,
        keyboard_focus: false,
        named_display,
        ime: None,
        hover: None,
        drag: None,
        renderer: Renderer::new(&cfg.theme, options.icons)?,
        shell,
        mock: options.mock.then(MockDesktop::default),
        niri: if options.mock {
            None
        } else {
            std::env::var_os("NIRI_SOCKET").map(|p| Niri::new(p.into()))
        },
        niri_token: None,
        retry: None,
        retry_secs: 1,
        config,
        icons: options.icons,
        fixed: options.fixed,
        dirty: true,
        quitting: false,
        next_second: None,
        next_minute: None,
        started,
        stats: Counters::default(),
    };
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|e| e.to_string())?;
    observe::Readers::install(
        event_loop.handle(),
        server.listener.try_clone().map_err(|e| e.to_string())?,
    )?;
    let ipc = server.socket.try_clone().map_err(|e| e.to_string())?;
    event_loop
        .handle()
        .insert_source(
            Generic::new(ipc, Interest::READ, Mode::Level),
            move |_, _, app| {
                server.drain(|req| app.control(req))?;
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| e.to_string())?;
    match config_watch {
        Ok((fd, mut watcher)) => {
            event_loop
                .handle()
                .insert_source(
                    Generic::new(fd, Interest::READ, Mode::Level),
                    move |_, fd, app| {
                        match watcher.changed(fd, &app.config) {
                            Ok(true) => {
                                if let Err(e) = app.reload() {
                                    app.stats.rejected += 1;
                                    eprintln!("ses: keeping current configuration: {e}");
                                }
                            }
                            Ok(false) => {}
                            Err(e) => {
                                eprintln!("ses: config watch disabled: {e}");
                                return Ok(PostAction::Remove);
                            }
                        }
                        Ok(PostAction::Continue)
                    },
                )
                .map_err(|e| e.to_string())?;
        }
        Err(e) => eprintln!("ses: config watch unavailable ({e}); use ses reload"),
    }
    loop {
        let now = Instant::now();
        if app.quitting {
            app.readers.close();
            app.ime = None;
            let _ = conn.flush();
            return Ok(());
        }
        app.sync_niri(event_loop.handle(), now)?;
        if app.dirty {
            app.sync_devices();
        }
        app.timers(now);
        if app
            .readers
            .publish(&mut app.shell, event_loop.handle(), now)
        {
            app.sync_devices();
        }
        app.paint()?;
        app.sync_ime();
        let timeout = app.timeout();
        event_loop
            .dispatch(timeout, &mut app)
            .map_err(|e| format!("dispatch failed: {e}"))?;
        app.stats.wakeups += 1;
    }
}
