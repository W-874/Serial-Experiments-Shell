use super::{App, Hover, Role};
use crate::{
    backend::{Command, Slider, compositor::Compositor},
    config::Module,
    ui::{Action, Key, Page, Target},
};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::seat::{
    Capability, SeatHandler, SeatState,
    keyboard::{KeyEvent, KeyboardData, KeyboardHandler, Keysym, Modifiers, RawModifiers},
    pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec},
};
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    protocol::{
        wl_keyboard::{self, WlKeyboard},
        wl_pointer::WlPointer,
        wl_seat::WlSeat,
        wl_surface::WlSurface,
    },
};

// A headless or hot-plugged seat can send enter before its first keymap.
// SCTK 0.21 only calls KeyboardHandler::enter once it can translate held
// keys. Record the protocol focus independently and still use its XKB path
// for every key. Never infer focus from an arriving keystroke.
struct Keyboard(KeyboardData<App, ()>);
impl Dispatch2<WlKeyboard, App> for Keyboard {
    fn event(
        &self,
        app: &mut App,
        keyboard: &WlKeyboard,
        event: wl_keyboard::Event,
        conn: &Connection,
        qh: &QueueHandle<App>,
    ) {
        if app
            .keyboard
            .as_ref()
            .is_none_or(|(_, current)| keyboard != current)
        {
            return;
        }
        if let wl_keyboard::Event::Enter { surface, .. } = &event {
            app.keyboard_focus = app
                .surface_mut(surface)
                .is_some_and(|s| s.role == Role::Panel);
            app.dirty |= app.keyboard_focus;
        }
        self.0.event(app, keyboard, event, conn, qh);
    }
}

impl App {
    fn keyboard_left(&mut self) {
        self.selection.invalidate();
        self.modifiers = Modifiers::default();
        // Sway can grant and revoke OnDemand in the initial mapping batch.
        // That transient enter never became a usable keyboard focus.
        self.keyboard_focus = false;
    }
    pub(super) fn settle_focus(&mut self) {
        if self.settled_focus && !self.keyboard_focus && !self.shell.external_prompt() {
            if self.shell.approval().is_some() {
                self.shell.reject_approval();
            } else if !self.shell.composing() {
                self.shell.close();
            }
            self.clear_input();
            self.dirty = true;
        }
        self.settled_focus = self.keyboard_focus;
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Keyboard if self.keyboard.is_none() => {
                let keyboard = seat.get_keyboard(qh, Keyboard(KeyboardData::new(seat.clone(), ())));
                self.selection.bind(&seat, qh);
                self.keyboard = Some((seat, keyboard));
                self.dirty = true;
            }
            Capability::Pointer if self.pointer.is_none() => {
                let surface = self.wl.compositor.create_surface(qh);
                match self.seats.get_pointer_with_theme::<_, ()>(
                    qh,
                    &seat,
                    self.wl.shm.wl_shm(),
                    surface,
                    ThemeSpec::default(),
                ) {
                    Ok(pointer) => self.pointer = Some((seat, pointer)),
                    Err(e) => eprintln!("ses: pointer: {e}"),
                }
            }
            _ => {}
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard
            && self.keyboard.as_ref().is_some_and(|(s, _)| *s == seat)
        {
            if let Some((_, kb)) = self.keyboard.take()
                && kb.version() >= 3
            {
                kb.release();
            }
            self.selection.reset();
            self.ime = None;
            self.keyboard_left();
        }
        if capability == Capability::Pointer
            && self.pointer.as_ref().is_some_and(|(s, _)| *s == seat)
        {
            self.pointer = None;
            self.clear_input();
        }
    }
    fn remove_seat(&mut self, c: &Connection, qh: &QueueHandle<Self>, seat: WlSeat) {
        self.remove_capability(c, qh, seat.clone(), Capability::Keyboard);
        self.remove_capability(c, qh, seat, Capability::Pointer);
    }
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        // Keyboard::event recorded the raw enter, including on seats with no keymap.
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        _: u32,
    ) {
        if self
            .surface_mut(surface)
            .is_some_and(|s| s.role == Role::Panel)
        {
            self.keyboard_left();
        }
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        serial: u32,
        mut event: KeyEvent,
    ) {
        if !self.keyboard_focus || self.shell.external_prompt() {
            return;
        }
        let Some(panel) = &self.shell.panel else {
            return;
        };
        let Some(index) = self.screens.iter().position(|s| s.name == panel.output) else {
            return;
        };
        let mods = self.modifiers;
        if mods.logo || mods.alt || self.shell.composing() {
            return;
        }
        self.selection.invalidate();
        if self.shell.search_text().is_some() {
            let ctrl = mods.ctrl;
            let shift = mods.shift;
            let handled = match event.keysym {
                Keysym::a | Keysym::A if ctrl => {
                    self.shell.move_text(Key::Home, false, false);
                    self.shell.move_text(Key::End, true, false);
                    true
                }
                Keysym::c | Keysym::C | Keysym::x | Keysym::X if ctrl => {
                    if self
                        .selection
                        .copy(self.shell.selected_text(), serial, &self.wl.qh)
                        && matches!(event.keysym, Keysym::x | Keysym::X)
                    {
                        self.shell.erase_text(false, false)
                    }
                    true
                }
                Keysym::v | Keysym::V if ctrl => {
                    self.selection.paste();
                    true
                }
                Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End
                    if ctrl || shift || self.shell.search_text() != Some("") =>
                {
                    let key = match event.keysym {
                        Keysym::Left => Key::Left,
                        Keysym::Right => Key::Right,
                        Keysym::Home => Key::Home,
                        _ => Key::End,
                    };
                    self.shell.move_text(key, shift, ctrl);
                    true
                }
                Keysym::BackSpace | Keysym::Delete
                    if event.keysym == Keysym::BackSpace
                        || ctrl
                        || !self.shell.clipboard_panel()
                        || (!shift && self.shell.search_text() != Some("")) =>
                {
                    self.shell.erase_text(event.keysym == Keysym::Delete, ctrl);
                    true
                }
                _ => false,
            };
            if handled {
                self.clear_input();
                self.dirty = true;
                return;
            }
        }
        if mods.ctrl {
            return;
        }
        let token = self.shell.approval().map(|a| (a.token, a.editable));
        if let Some((id, true)) = token
            && !matches!(
                event.keysym,
                Keysym::Escape
                    | Keysym::Tab
                    | Keysym::ISO_Left_Tab
                    | Keysym::Return
                    | Keysym::KP_Enter
                    | Keysym::BackSpace
                    | Keysym::Delete
            )
            && event.utf8.as_ref().is_some_and(|text| !text.is_empty())
        {
            let text = zeroize::Zeroizing::new(std::mem::take(&mut event.utf8).unwrap());
            if self.view(index, Role::Panel).is_some() && !text.chars().any(char::is_control) {
                self.clear_input();
                self.shell.edit_approval(id, Some(text.as_str()));
                self.dirty = true;
            }
            return;
        }
        if self.shell.search_text().is_some()
            && let Some(text) = event.utf8.as_deref()
            && !text.is_empty()
            && !text.chars().any(char::is_control)
        {
            self.clear_input();
            self.shell.edit_search(text, "", 0);
            self.dirty = true;
            return;
        }
        let key = match event.keysym {
            Keysym::F2 if self.shell.clipboard_panel() => Key::TogglePrivacy,
            Keysym::F3 if self.shell.clipboard_panel() => Key::ClearHistory,
            Keysym::Escape => Key::Escape,
            Keysym::Tab => Key::Next,
            Keysym::ISO_Left_Tab => Key::Previous,
            Keysym::Up => Key::Up,
            Keysym::Down => Key::Down,
            Keysym::Left => Key::Left,
            Keysym::Right => Key::Right,
            Keysym::Home => Key::Home,
            Keysym::End => Key::End,
            Keysym::Return | Keysym::KP_Enter => Key::Enter,
            Keysym::space
                if self
                    .shell
                    .panel
                    .as_ref()
                    .and_then(|p| p.focused())
                    .is_some_and(|a| {
                        !matches!(a, Action::Adjust(_) | Action::Seek | Action::Hint)
                    }) =>
            {
                Key::Enter
            }
            Keysym::BackSpace => Key::Backspace,
            Keysym::Delete => Key::Delete,
            Keysym::Page_Up => Key::PageUp,
            Keysym::Page_Down => Key::PageDown,
            _ => return,
        };
        if let Some(frame) = self.view(index, Role::Panel) {
            self.clear_input();
            if key == Key::Enter
                && let Some(action) = self
                    .shell
                    .panel
                    .as_ref()
                    .and_then(|p| p.focused())
                    .filter(|a| frame.find(a).is_some())
                    .cloned()
                && self.activate_card(&action, serial, self.keyboard.as_ref().map(|p| p.0.clone()))
            {
                return;
            }
            self.shell.key(&frame, key, Instant::now());
            if token.is_some()
                && self.shell.approval().is_none()
                && let Some(layer) = self.screens[index].panel.as_mut()
            {
                layer.stale_targets = true;
            }
            self.dirty = true;
        }
    }
    fn repeat_key(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        kb: &WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        if matches!(
            event.keysym,
            Keysym::Left
                | Keysym::Right
                | Keysym::Down
                | Keysym::Up
                | Keysym::BackSpace
                | Keysym::Delete
        ) {
            self.press_key(conn, qh, kb, serial, event);
        }
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = modifiers;
    }
}

impl App {
    fn clicked(&mut self, output: &str, target: &Target, x: f64, button: u32) {
        let action = &target.action;
        self.clear_input();
        match button {
            0x112 if matches!(action, Action::TrayItem(_)) => {
                if let Action::TrayItem(i) = action {
                    self.shell.command(Command::TraySecondary(*i));
                }
            }
            0x112
                if matches!(
                    action,
                    Action::Entry(Module::Audio) | Action::Adjust(Slider::Volume)
                ) =>
            {
                self.shell.command(Command::Mute)
            }
            0x111 => match action {
                Action::Launch(i, None) => self.shell.program_options(*i),
                Action::TrayItem(i) => self.shell.tray_item(output, *i, true),
                Action::Entry(Module::Network) => self.shell.radio_power(output, Module::Network),
                Action::Entry(Module::Bluetooth) => {
                    self.shell.radio_power(output, Module::Bluetooth)
                }
                Action::Wifi(i)
                    if self
                        .shell
                        .state()
                        .wifi
                        .networks
                        .get(*i)
                        .is_some_and(|n| n.saved) =>
                {
                    self.shell.activate(
                        output,
                        Action::Page(Page::Network(*i)),
                        None,
                        Instant::now(),
                    )
                }
                _ => return,
            },
            0x110 => match *action {
                Action::Workspace(id) => {
                    self.shell.close();
                    if !self.shell.state().read_only() {
                        // A workspace may disappear between hit-testing and dispatch.
                        let _ = self.feed.focus(output, id);
                    }
                }
                Action::Adjust(slider) if target.track.is_some_and(|r| x < r.x as f64) => {
                    // The leading icon isn't the start of the level track.
                    let module = match slider {
                        Slider::Volume => Module::Audio,
                        Slider::Brightness => Module::Brightness,
                        Slider::App(_) | Slider::Microphone => return,
                    };
                    if self
                        .shell
                        .panel
                        .as_ref()
                        .is_some_and(|p| p.location.page == Page::Main(Module::Controls))
                    {
                        self.shell.activate(
                            output,
                            Action::Page(Page::Main(module)),
                            None,
                            Instant::now(),
                        );
                    } else if slider == Slider::Volume {
                        self.shell.command(Command::Mute);
                    }
                }
                Action::Adjust(_) if target.track.is_some_and(|r| x > (r.x + r.w) as f64) => {
                    return;
                }
                Action::Hint if self.shell.state().is_mock() => self.shell.close(),
                Action::Hint => return,
                _ => {
                    let value = target.value(x);
                    if value.is_some() {
                        self.drag = Some(target.clone());
                    }
                    self.shell
                        .activate(output, action.clone(), value, Instant::now());
                }
            },
            _ => return,
        }
        self.dirty = true;
    }
    fn motion(&mut self, index: usize, role: Role, x: f64, y: f64) {
        let screen = &self.screens[index];
        let output = screen.name.as_str();
        let Some(surface) = screen.layers().find(|s| s.role == role) else {
            return;
        };
        if surface.stale_targets || !surface.configured {
            return;
        }
        let target = Target::hit(&surface.targets, x, y);
        if let Some(target) = target {
            if self
                .hover
                .as_ref()
                .is_some_and(|h| h.output == output && h.role == role && h.target == *target)
            {
                return;
            }
            let tip = role == Role::Bar || target.rect.w <= 90 || self.overflows(target);
            self.hover = Some(Hover {
                output: output.into(),
                role,
                target: target.clone(),
                deadline: tip.then(|| Instant::now() + Duration::from_millis(550)),
                shown: false,
            });

            if let Some(p) = &mut self.shell.panel {
                p.location.focus = None;
            }
            self.dirty = true;
        } else if self.hover.take().is_some() {
            self.dirty = true;
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &WlPointer,
        events: &[PointerEvent],
    ) {
        use PointerEventKind::*;
        for ev in events {
            if matches!(ev.kind, Motion { .. }) {
                self.stats.motions += 1;
                self.stats.pointer_start.get_or_insert_with(Instant::now);
                self.stats.pointer_commit_us = None;
            }
            if matches!(ev.kind, Release { .. }) {
                self.drag = None;
                self.selection.drag = false;
                continue;
            }
            if matches!(ev.kind, Leave { .. }) {
                self.wheel = Wheel::default();
                if self.hover.take().is_some() {
                    self.dirty = true;
                }
                continue;
            }
            if matches!(ev.kind, Enter { .. })
                && let Some((_, pointer)) = &self.pointer
            {
                let _ = pointer.set_cursor(conn, CursorIcon::Default);
            }
            let Some((index, role)) = self.screens.iter_mut().enumerate().find_map(|(i, s)| {
                s.layers_mut()
                    .find(|l| l.surface() == &ev.surface)
                    .map(|l| (i, l.role))
            }) else {
                continue;
            };
            if role == Role::Panel
                && self.shell.search_text().is_some()
                && !self.shell.composing()
                && let Some(field) = self.screens[index]
                    .panel
                    .as_ref()
                    .filter(|p| !p.stale_targets)
                    .and_then(|p| p.search_field)
            {
                let x = ev.position.0 as i32 - field.x;
                let width = field.w;
                let press = matches!(ev.kind, Press { button: 0x110, .. })
                    && field.contains(ev.position.0, ev.position.1);
                if press || (self.selection.drag && matches!(ev.kind, Motion { .. })) {
                    self.selection.invalidate();
                    let now = Instant::now();
                    let epoch = self.shell.editor_epoch;
                    let double = press
                        && self.selection.click.is_some_and(|(t, at, e)| {
                            e == epoch
                                && now.duration_since(t) < Duration::from_millis(400)
                                && x.abs_diff(at) < 5
                        });
                    if press {
                        self.selection.drag = !double;
                        self.selection.click = (!double).then_some((now, x, epoch));
                    }
                    self.dirty |=
                        self.shell
                            .place_text(x, width, !press || self.modifiers.shift, double);
                    continue;
                }
            }
            // Reuse what the user can see. Activation and scrolling still
            // validate against current state. A captured drag bypasses hover.
            if matches!(ev.kind, Motion { .. }) && self.drag.is_none() {
                self.motion(index, role, ev.position.0, ev.position.1);
                continue;
            }
            let name = self.screens[index].name.clone();
            if matches!(ev.kind, Enter { .. } | Press { .. } | Axis { .. })
                && self.last_output.as_deref() != Some(&name)
            {
                self.last_output = Some(name.clone());
                self.dirty |= self.osd.is_some();
            }
            let (x, y) = ev.position;
            if let Some(target) = &self.drag
                && matches!(ev.kind, Motion { .. })
            {
                self.shell.activate(
                    &name,
                    target.action.clone(),
                    target.value(x),
                    Instant::now(),
                );
                self.dirty = true;
                continue;
            }
            if matches!(ev.kind, Enter { .. }) {
                // Mapping a tooltip can re-enter the layer under a stationary
                // pointer. Only actual motion may supersede keyboard navigation.
                if self
                    .shell
                    .panel
                    .as_ref()
                    .and_then(|p| p.focused())
                    .is_none()
                {
                    self.motion(index, role, x, y);
                }
                continue;
            }
            let Some(frame) = self.view(index, role) else {
                continue;
            };
            let target = frame.hit(x, y);
            match ev.kind {
                Press { button, serial, .. } => {
                    if let Some(t) = target {
                        if button == 0x110
                            && self.activate_card(
                                &t.action,
                                serial,
                                self.pointer.as_ref().map(|p| p.0.clone()),
                            )
                        {
                            continue;
                        }
                        let old = self.shell.editor_epoch;
                        self.clicked(&name, t, x, button);
                        // A bar switch can arrive with leave for the previous
                        // menu. Remap the new one with a fresh focus lifetime.
                        if role == Role::Bar && old != self.shell.editor_epoch {
                            self.screens[index].panel = None;
                            self.settled_focus = false;
                            self.keyboard_focus = false;
                        }
                        if matches!(t.action, Action::Approval(..))
                            && self.shell.approval().is_none()
                            && let Some(layer) = self.screens[index].panel.as_mut()
                        {
                            layer.stale_targets = true;
                        }
                    } else if role == Role::Bar {
                        self.shell.close();
                        self.clear_input();
                        self.dirty = true;
                    }
                }
                Axis {
                    vertical,
                    source,
                    time,
                    ..
                } => {
                    let action = target.map(|t| &t.action);
                    let control = match action {
                        Some(Action::TrayItem(token)) => Control::Tray(*token),
                        Some(Action::Entry(Module::Mic) | Action::Device(Command::Mic)) => {
                            Control::Level(Slider::Microphone)
                        }
                        Some(
                            Action::Entry(Module::Audio) | Action::Page(Page::Main(Module::Audio)),
                        ) => Control::Level(Slider::Volume),
                        Some(
                            Action::Entry(Module::Brightness)
                            | Action::Page(Page::Main(Module::Brightness)),
                        ) => Control::Level(Slider::Brightness),
                        Some(Action::Adjust(slider)) => Control::Level(*slider),
                        _ if role == Role::Bar => {
                            self.wheel = Wheel::default();
                            continue;
                        }
                        _ if frame.notification_area.is_some_and(|r| r.contains(x, y)) => {
                            Control::Notices
                        }
                        _ => Control::List,
                    };
                    let delta = self
                        .wheel
                        .steps((index, role, control, source), time, vertical);
                    if delta == 0 {
                        continue;
                    }
                    match control {
                        Control::Tray(i) => {
                            self.shell.command(Command::TrayScroll(i, -delta * 120))
                        }
                        Control::Level(slider) => self.shell.adjust(slider, -delta * 2),
                        _ => self.shell.scroll(&frame, delta, Some((x, y))),
                    }
                    self.hover = None;
                    self.dirty = true;
                }
                _ => {}
            }
        }
    }
}

use smithay_client_toolkit::seat::pointer::AxisScroll;
use wayland_client::protocol::wl_pointer::AxisSource;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Tray(u64),
    Level(Slider),
    Notices,
    List,
}

type Destination = (usize, Role, Control, Option<AxisSource>);

#[derive(Default)]
pub(super) struct Wheel {
    target: Option<Destination>,
    time: u32,
    remainder: f64,
}

impl Wheel {
    fn steps(&mut self, target: Destination, time: u32, axis: AxisScroll) -> i32 {
        // SCTK already merges the components of one axis frame. Never add
        // the pixel fallback on top of either wheel representation.
        if self.target != Some(target) || time.wrapping_sub(self.time) > 400 {
            self.remainder = 0.;
        }
        self.target = Some(target);
        self.time = time;
        // Some legacy wheel bridges report one discrete tick in value120
        // alongside a full pixel step. A genuine 1/120 tick is subpixel.
        let distance = if matches!(target.3, Some(AxisSource::Wheel | AxisSource::WheelTilt))
            && axis.value120.unsigned_abs() == 1
            && axis.absolute.abs() >= 10.
        {
            f64::from(axis.value120)
        } else if axis.value120 != 0 {
            f64::from(axis.value120) / 120.
        } else if axis.discrete != 0 {
            f64::from(axis.discrete)
        } else {
            let pixels = match target.3 {
                Some(AxisSource::Wheel | AxisSource::WheelTilt) => 10.,
                _ if matches!(target.2, Control::Level(_)) => 24.,
                _ => 16.,
            };
            axis.absolute / pixels
        };
        let mut total = self.remainder + distance;
        if (total - total.round()).abs() < 1e-12 {
            total = total.round();
        }
        self.remainder = if axis.stop { 0. } else { total.fract() };
        (total as i32).clamp(-8, 8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scroll_uses_one_representation_and_separates_controls_and_gestures() {
        let mut wheel = Wheel::default();
        let volume = (
            0,
            Role::Panel,
            Control::Level(Slider::Volume),
            Some(AxisSource::Finger),
        );
        let mic = (
            0,
            Role::Panel,
            Control::Level(Slider::Microphone),
            Some(AxisSource::Finger),
        );
        let pixels = |absolute| AxisScroll {
            absolute,
            ..Default::default()
        };
        for i in 0..23 {
            assert_eq!(wheel.steps(volume, i, pixels(1.)), 0);
        }
        assert_eq!(wheel.steps(mic, 24, pixels(1.)), 0);
        assert_eq!(wheel.steps(mic, 25, pixels(23.)), 1);
        assert_eq!(
            wheel.steps(
                mic,
                27,
                AxisScroll {
                    stop: true,
                    ..pixels(20.)
                }
            ),
            0
        );
        assert_eq!(wheel.steps(mic, 28, pixels(9.)), 0);
        assert_eq!(wheel.steps(mic, 550, pixels(18.)), 0);
        let tray = (0, Role::Bar, Control::Tray(1), Some(AxisSource::Wheel));
        assert_eq!(
            wheel.steps(
                tray,
                0,
                AxisScroll {
                    value120: -1,
                    ..pixels(-15.)
                }
            ),
            -1
        );
        for t in 0..120 {
            assert_eq!(
                wheel.steps(
                    tray,
                    t,
                    AxisScroll {
                        value120: 1,
                        ..pixels(0.125)
                    }
                ),
                i32::from(t == 119)
            );
        }
        let fine = AxisScroll {
            value120: -30,
            discrete: -1,
            ..pixels(-10.)
        };
        for expected in [0, 0, 0, -1] {
            assert_eq!(wheel.steps(tray, 551, fine), expected);
        }
        assert_eq!(
            wheel.steps(
                tray,
                552,
                AxisScroll {
                    discrete: 2,
                    ..pixels(20.)
                }
            ),
            2
        );
    }
}
