//! One calloop dispatch point for Wayland, desktop state, local control, configuration
//! changes and the nearest actual deadline. There is no frame timer.
mod activation;
mod desktop;
mod handlers;
mod ime;
mod input;
mod observe;
mod osd;
mod reload;
mod selection;
mod surface;
mod wallpaper;
mod watch;

use crate::{
    backend::{
        Demand, Mock, Native,
        compositor::{Compositor, Desktop},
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
            .chain(&mut self.tooltip)
            .chain(&mut self.popup)
            .chain(&mut self.osd)
            .chain(&mut self.wallpaper)
    }
    fn layer(&mut self, wl: &Platform, role: Role, rect: Rect) -> Result<&mut Surface> {
        let slot = match role {
            Role::Bar => &mut self.bar,
            Role::Panel => &mut self.panel,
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
    motions: u64,
    pointer_start: Option<Instant>,
    pointer_commit_us: Option<u128>,
    damage_pixels: u64,
    auxiliary: u64,
    reloads: u64,
    rejected: u64,
    font_reloads: u64,
    cover_changes: u64,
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
    settled_focus: bool,
    activation: activation::Activation,
    selection: selection::Selection,
    modifiers: smithay_client_toolkit::seat::keyboard::Modifiers,
    panel_workspace: Option<(String, u64)>,
    named_display: bool,
    ime: Option<ime::Editor>,
    hover: Option<Hover>,
    drag: Option<Target>,
    shell: Shell,
    renderer: Renderer,
    reload: reload::Reload,
    feed: desktop::Feed,
    config: PathBuf,
    optional: bool,
    failure: Option<(Instant, String)>,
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
        self.feed.desktop(name)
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
            Role::Popup => self.shell.popup(screen.w, screen.h - layout.height, None),
            Role::Panel => self.shell.panel_frame(&layout, screen.w, screen.h, None),
            _ => None,
        }
    }
    fn show(
        &mut self,
        index: usize,
        role: Role,
        rect: Rect,
        scene: Scene,
        targets: Vec<Target>,
    ) -> Result<()> {
        let surface = self.screens[index].layer(&self.wl, role, rect)?;
        if let Some(d) = surface.show(&self.wl, &mut self.renderer, rect, scene, targets)? {
            self.stats.frames += 1;
            if let Some(start) = self.stats.pointer_start.take() {
                self.stats.pointer_commit_us = Some(start.elapsed().as_micros());
            }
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
        if self.shell.state().is_mock() {
            return;
        }
        let mut demand = Demand {
            services: self.shell.cfg.services,
            notifications: self.shell.cfg.notifications,
            ..Default::default()
        };
        if let Some(screen) = self.screens.get(self.active_screen()) {
            let output = self
                .shell
                .panel
                .as_ref()
                .map_or(screen.name.as_str(), |p| &p.output);
            demand.services.volume_limit = self.shell.cfg.screen(output).services.volume_limit;
        }
        if let Some(screen) = self.screens.get(self.notification_screen()) {
            demand.notifications = self.shell.cfg.screen(&screen.name).notifications;
        }
        demand.notifications.hovered = self
            .hover
            .as_ref()
            .and_then(|h| crate::ui::notices::generation(&h.target.action));
        if let Some(screen) = self.screens.get(self.notification_screen())
            && let Some(surface) = &screen.popup
        {
            let count = surface
                .targets
                .iter()
                .filter(|t| {
                    matches!(
                        t.action,
                        Action::Device(crate::backend::Command::Dismiss(_))
                    )
                })
                .count();
            if count > 0 {
                demand.notifications.slots = Some(count);
            }
        }
        for screen in &self.screens {
            let name = &screen.name;
            let bar = self.shell.cfg.bar_for(name);
            if bar.enable {
                for m in bar.entries() {
                    if (m.info().bar_data || matches!(m, Module::Media | Module::PowerProfiles))
                        && self.shell.cfg.on_output(name, m)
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
        for &module in Module::ALL {
            if module.info().background
                && (self.shell.cfg.local(module)
                    || self
                        .screens
                        .iter()
                        .any(|s| self.shell.cfg.on_output(&s.name, module)))
            {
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
        let clipboard = self.shell.cfg.local(Module::Clipboard)
            || self
                .screens
                .iter()
                .any(|s| self.shell.cfg.on_output(&s.name, Module::Clipboard));
        self.shell.sync_clipboard(self.named_display, clipboard);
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
            self.modifiers = Default::default();
            self.panel_workspace = None;
        }
        if let Some(p) = &self.shell.panel
            && let Some(ws) = self
                .desktop(&p.output)
                .workspaces
                .into_iter()
                .find(|ws| ws.active)
            && let Some((output, old)) = self.panel_workspace.replace((p.output.clone(), ws.id))
            && old != ws.id
            && output == p.output
            && !self.shell.external_prompt()
            && self.shell.approval().is_none()
        {
            self.shell.close();
            self.clear_input();
            self.ime = None;
            self.keyboard_focus = false;
            self.panel_workspace = None;
        }
        for i in 0..self.screens.len() {
            let screen = &self.screens[i];
            let (w, h, name) = (screen.w, screen.h, screen.name.clone());
            let desktop = self.desktop(&name);
            let layout = self.shell.layout(&name, w, &desktop);
            let bar = layout.height;
            match self.wallpapers.update(screen, self.wl.viewporter.is_some()) {
                wallpaper::Update::Paint(rect, scene) => {
                    self.show(i, Role::Wallpaper, rect, scene, vec![])?
                }
                wallpaper::Update::Remove => self.screens[i].wallpaper = None,
                wallpaper::Update::Keep => {}
            }
            if bar > 0 {
                let frame = self.shell.bar(
                    &name,
                    w,
                    &desktop,
                    &layout,
                    self.hover_action(&name, Role::Bar),
                );
                self.show(
                    i,
                    Role::Bar,
                    frame.scene.bounds(),
                    frame.scene,
                    frame.targets,
                )?;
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
            let popup = (i == self.notification_screen())
                .then(|| {
                    self.shell
                        .popup(w, h - bar, self.hover_action(&name, Role::Popup))
                })
                .flatten()
                .and_then(|frame| {
                    let rect = Rect::new(w - frame.scene.w, bar, frame.scene.w, frame.scene.h);
                    (rect.h <= h - bar && bounds.and_then(|r| r.intersect(rect)).is_none())
                        .then_some((rect, frame))
                });
            // Titles and device labels can change under a stationary pointer.
            // Retire the old tooltip even if Wayland never sends a leave.
            if let Some(hover) = &self.hover
                && hover.output == name
            {
                let targets = match hover.role {
                    Role::Bar => self.screens[i].bar.as_ref().map(|s| &s.targets),
                    Role::Panel => panel.as_ref().map(|(_, f)| &f.targets),
                    Role::Popup => popup.as_ref().map(|(_, f)| &f.targets),
                    _ => None,
                };
                if !targets.is_some_and(|t| t.contains(&hover.target)) {
                    self.hover = None;
                }
            }
            let tip = self.tooltip(
                &name,
                &layout,
                w,
                h,
                panel.as_ref(),
                popup.as_ref().map(|p| p.0),
            );
            if let Some((r, frame)) = panel {
                self.show(i, Role::Panel, r, frame.scene, frame.targets)?;
                if let Some(surface) = &mut self.screens[i].panel {
                    use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity as Keyboard;
                    // OnDemand does not grant focus to a newly mapped layer.
                    // Only an explicit keyboard invocation or editor needs it.
                    surface.keyboard(if self.shell.external_prompt() || self.keyboard.is_none() {
                        Keyboard::None
                    } else if self.shell.panel.as_ref().is_some_and(|p| p.keyboard_open)
                        || self.shell.search_text().is_some()
                        || self.shell.approval().is_some()
                    {
                        Keyboard::Exclusive
                    } else {
                        Keyboard::OnDemand
                    });
                }
            } else {
                self.screens[i].panel = None;
            }
            if let Some((rect, frame)) = popup {
                self.show(i, Role::Popup, rect, frame.scene, frame.targets)?;
            } else {
                self.screens[i].popup = None;
            }
            if let Some((rect, scene)) = tip {
                self.show(i, Role::Tooltip, rect, scene, vec![])?;
            } else {
                self.screens[i].tooltip = None;
            }
            if let Some((rect, scene)) = self.failure_view(i).or_else(|| {
                self.osd.as_ref().and_then(|o| {
                    o.view(
                        &self.shell.cfg,
                        &self.screens[i],
                        i == self.active_screen(),
                        bar,
                    )
                })
            }) {
                self.show(i, Role::Osd, rect, scene, vec![])?;
            } else {
                self.screens[i].osd = None;
            }
        }
        Ok(())
    }

    fn notification_screen(&self) -> usize {
        let active = self.active_screen();
        let allowed = |s: &Screen| self.shell.cfg.on_output(&s.name, Module::Notifications);
        if self.screens.get(active).is_some_and(allowed) {
            active
        } else {
            self.screens.iter().position(allowed).unwrap_or(usize::MAX)
        }
    }
    fn active_screen(&self) -> usize {
        let name = self
            .feed
            .focused_output()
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
        popup: Option<Rect>,
    ) -> Option<(Rect, Scene)> {
        let (target, r) =
            if let Some(hover) = self.hover.as_ref().filter(|v| v.output == name && v.shown) {
                let mut rect = hover.target.rect;
                if hover.role == Role::Panel {
                    let (panel, _) = panel?;
                    rect = rect.translate(panel.x, panel.y);
                } else if hover.role == Role::Popup {
                    let origin = popup?;
                    rect = rect.translate(origin.x, origin.y);
                }
                (&hover.target, rect)
            } else {
                let (panel, frame) = panel?;
                let focus = self.shell.panel.as_ref()?.focused()?;
                let target = frame.find(focus)?;
                // Keyboard users also need tooltips on unlabelled icons and clipped text.
                if target.rect.w > 90 && !self.overflows(target) {
                    return None;
                }
                (target, target.rect.translate(panel.x, panel.y))
            };
        let size = self.shell.measure(&target.name, 13) + 20;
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
    fn clear_input(&mut self) {
        self.hover = None;
        self.drag = None;
        self.selection.drag = false;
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
                let focused = self.feed.focused_output();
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
                if !self.shell.cfg.on_output(&screen.name, module) {
                    return Err("disabled".into());
                }
                let opened = if module == Module::Tray {
                    let layout =
                        self.shell
                            .layout(&screen.name, screen.w, &self.desktop(&screen.name));
                    self.shell
                        .open_tray(&screen.name, &layout, req.op == Op::Toggle)
                } else {
                    self.shell.open(&screen.name, module, req.op == Op::Toggle)
                };
                if opened && let Some(panel) = &mut self.shell.panel {
                    panel.keyboard_open = true;
                }
                if !opened {
                    if self.shell.state().read_only()
                        && matches!(
                            module,
                            Module::Tray | Module::Clipboard | Module::Notifications | Module::Lock
                        )
                    {
                        return Err("read-only".into());
                    }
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
            Op::Reload => unreachable!("deferred by the IPC handler"),
            Op::Wallpaper | Op::WallpaperInfo => {
                if req.op == Op::Wallpaper {
                    self.wallpapers.schedule(None);
                }
                return Ok(
                    json!({"policy":crate::wallpaper::policy(&self.shell.cfg,req.output.as_deref())}),
                );
            }
            Op::Stats => return Ok(self.diagnostics()),
            Op::Quit => self.quitting = true,
        }
        Ok(self.panel_status())
    }
    fn panel_status(&self) -> Value {
        json!({"panel":self.shell.panel.as_ref().map(|p|p.root.id())})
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
                    "hasTitle": desktop.title.as_deref().is_some_and(|s| !self.shell.state().is_mock() || s != "Desktop"),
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
            "niri": self.feed.ipc_connected(),
            "niriListening": self.feed.ipc_listening(),
            "compositor":self.feed.diagnostics(),
            "playing": self.shell.playing(),
            "timers": {
                "minute": self.next_minute.is_some(),
                "progress": self.next_second.is_some(),
                "operation": self.shell.deadline().is_some(),
                "clipboard": self.shell.clipboard_deadline().is_some(),
                "reconnect": self.feed.deadline().is_some(),
                "tooltip": self.hover.as_ref().is_some_and(|h| h.deadline.is_some()),
            },
            "frameBuilds":crate::ui::FRAMES.get(), "sceneBuilds":crate::render::SCENES.get(),
            "draws":crate::render::DRAWS.get(), "pointerMotions":self.stats.motions,
            "pointerCommitUs": self.stats.pointer_commit_us,
            "cacheBytes":self.renderer.cache_bytes(),
            "frames": self.stats.frames, "wakeups": self.stats.wakeups,
            "damagePixels": self.stats.damage_pixels, "auxiliary": self.stats.auxiliary,
            "firstFrameUs": self.stats.first_frame, "glyphs": self.renderer.glyphs(),
            "reloads": self.stats.reloads, "rejected": self.stats.rejected,
            "reloading":self.reload.busy(), "fontReloads":self.stats.font_reloads, "coverChanges":self.stats.cover_changes,
        })
    }
}

impl App {
    fn overflows(&self, target: &Target) -> bool {
        self.shell.measure(&target.name, 13) > target.rect.w - 100
    }
}

impl App {
    fn timers(&mut self, now: Instant) {
        if self.activation.pending.as_ref().is_some_and(|p| p.0 <= now) {
            self.complete_card(None);
        }
        self.dirty |= self.wallpapers.expire(now);
        self.dirty |= self.shell.expire(now);
        self.dirty |= self.shell.retry_clipboard(now);
        if self
            .failure
            .as_ref()
            .is_some_and(|(until, _)| *until <= now)
        {
            self.failure = None;
            self.dirty = true;
        }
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
                    && (self.shell.cfg.on_output(&p.output, Module::Calendar)
                        || self.shell.cfg.screen(&p.output).clock_calendar())
            }) || self.shell.cfg.enabled(Module::Clock)
                && self.screens.iter().any(|s| {
                    let bar = self.shell.cfg.bar_for(&s.name);
                    bar.enable && bar.entries().any(|m| m == Module::Clock)
                }));
        if !clock {
            self.next_minute = None;
        } else if self.next_minute.is_none_or(|d| d <= now) {
            let time = Local::now().naive_local();
            self.shell.now = time;
            let seconds = self.screens.iter().any(|s| {
                let scope = self.shell.cfg.screen(&s.name);
                if !scope.bar.enable || !scope.bar.entries().any(|m| m == Module::Clock) {
                    return false;
                }
                let fmt = scope.clock_format();
                ["%S", "%T", "%s", "%X", "%r", "%+", "%f", "%c"]
                    .iter()
                    .any(|f| fmt.contains(f))
            });
            let millis = (if seconds {
                1000
            } else {
                60_000 - time.second() * 1000
            }) - time.nanosecond() / 1_000_000;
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
            self.wallpapers.deadline,
            self.shell.deadline(),
            self.shell.clipboard_deadline(),
            self.activation.pending.as_ref().map(|p| p.0),
            self.selection.deadline(),
            self.readers.deadline(),
            self.osd.as_ref().map(|o| o.until),
            self.failure.as_ref().map(|v| v.0),
            self.feed.deadline(),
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
    let paths = if optional {
        Config::candidates()
    } else {
        vec![config.clone()]
    };
    let watches = paths
        .into_iter()
        .map(|path| (watch::watch(&path), path))
        .collect::<Vec<_>>();
    let cfg = Config::load(&config, optional)?;
    let named_display = std::env::var_os("WAYLAND_SOCKET").is_none();
    let conn = Connection::connect_to_env().map_err(|e| {
        format!(
            "Wayland connection failed: {e}. Start SES from a terminal in your Wayland session."
        )
    })?;
    let (globals, queue) = registry_queue_init::<App>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let platform = Platform {
        compositor: CompositorState::bind(&globals, &qh)
            .map_err(|e| format!("wl_compositor unavailable: {e}"))?,
        shell: LayerShell::bind(&globals, &qh).map_err(
            |_| "the current Wayland compositor does not support layer-shell (zwlr_layer_shell_v1)",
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
        .insert_source(source, |_, _, app| {
            app.finish_reload();
            app.dirty = true;
        })
        .map_err(|e| e.to_string())?;
    let renderer = Renderer::new(&cfg.theme, options.icons)?;
    shell.metrics.get_or_init(|| Some(renderer.text.clone()));
    shell.cfg.warn();
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        wl: platform,
        seats: SeatState::new(&globals, &qh),
        screens: Vec::new(),
        readers: observe::Readers::default(),
        osd: None,
        reload: reload::Reload::new(wallpaper_ping.clone()),
        wallpapers: wallpaper::Wallpapers::new(wallpaper_ping),
        last_output: None,
        pointer: None,
        keyboard: None,
        keyboard_focus: false,
        settled_focus: false,
        activation: activation::Activation {
            manager: globals.bind(&qh, 1..=1, Silent).ok(),
            pending: None,
        },
        selection: selection::Selection::new(globals.bind(&qh, 1..=3, Silent).ok()),
        modifiers: Default::default(),
        panel_workspace: None,
        named_display,
        ime: None,
        hover: None,
        drag: None,
        renderer,
        shell,
        feed: desktop::Feed::new(options.mock, cfg.compositor.adapter),
        config,
        optional,
        failure: None,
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
                server.drain(|req, reply| {
                    if req.op == Op::Reload {
                        app.request_reload(Some(reply));
                    } else {
                        reply.send(app.control(req));
                    }
                })?;
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| e.to_string())?;
    for (config_watch, path) in watches {
        match config_watch {
            Ok((fd, mut watcher)) => {
                event_loop
                    .handle()
                    .insert_source(
                        Generic::new(fd, Interest::READ, Mode::Level),
                        move |_, fd, app| {
                            match watcher.changed(fd, &path) {
                                Ok(true) => app.request_reload(None),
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
    }
    loop {
        let now = Instant::now();
        if app.quitting {
            app.readers.close();
            app.ime = None;
            let _ = conn.flush();
            return Ok(());
        }
        app.sync_desktop(event_loop.handle(), now)?;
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
        if app.dirty {
            app.wallpapers
                .observe(&app.shell.cfg, &app.screens, event_loop.handle());
        }
        let painted = app.dirty;
        app.paint()?;
        // Measure dispatch to the first damaged submission in this pass.
        // Never attribute a later clock tick or frame callback to an idle motion.
        app.stats.pointer_start = None;
        app.sync_ime(painted);
        app.selection
            .sync(event_loop.handle(), app.shell.editor_epoch);
        app.settled_focus = app.keyboard_focus;
        let timeout = app.timeout();
        event_loop
            .dispatch(timeout, &mut app)
            .map_err(|e| format!("dispatch failed: {e}"))?;
        app.settle_focus();
        app.stats.wakeups += 1;
    }
}
