//! Panel composition and input share a typed set of targets. A redraw never
//! sends a device command. Only events from the host may do that.
mod bar;
mod clips;
mod components;
mod hub;
mod interaction;
mod line;
mod menus;
pub(crate) mod notices;
mod search;
mod services;
mod tray;
pub use interaction::Shell;

use crate::{
    backend::{Command, SessionAction, Slider},
    config::{Color, Module, Theme},
    layout::Rect,
    render::Scene,
};
use chrono::NaiveDate;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Main(Module),
    Network(usize),
    Wired,
    BatteryInfo,
    Disconnect(usize, u64),
    Device(usize),
    Confirm(SessionAction),
    SessionRequest(SessionAction),
    RadioPower(Module),
    Remove(Module, usize, u64),
    Trust(usize, u64),
    Message(String),
    Share(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Entry(Module),
    Workspace(u64),
    Page(Page),
    Back,
    Close,
    Device(Command),
    ConfirmDevice(Command, u64),
    ShowNotice(usize),
    MoreNotice(usize, usize),
    TrayItem(u64),
    Launch(usize, Option<usize>),
    ProgramOptions(usize),
    ProgramBack,
    ClipSelect(u64),
    ClipRemove(u64),
    ClipClear,
    ClipConfirm,
    ClipCancel,
    ClipPrivacy,
    Approval(u64, bool),
    Wifi(usize),
    Scan(Module),
    Adjust(Slider),
    Seek,
    Month(i32),
    Today,
    Extension {
        generation: u64,
        rev: u64,
        id: String,
    },
    ShareConfirm,
    Retry,
    Hint,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Next,
    Previous,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    TogglePrivacy,
    ClearHistory,
    Backspace,
    Delete,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub rect: Rect,
    pub name: String,
    pub action: Action,
    pub track: Option<Rect>,
}
impl Target {
    pub(crate) fn hit(targets: &[Self], x: f64, y: f64) -> Option<&Self> {
        targets.iter().rev().find(|t| t.rect.contains(x, y))
    }

    pub fn value(&self, x: f64) -> Option<u8> {
        let r = self.track?;
        Some(
            (((x - r.x as f64) / r.w as f64) * 100.)
                .round()
                .clamp(0., 100.) as u8,
        )
    }
}

thread_local! {
    pub(crate) static FRAMES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
pub struct Frame {
    pub scene: Scene,
    pub targets: Vec<Target>,
    pub max_scroll: i32,
    pub notification_area: Option<Rect>,
    pub notification_limit: usize,
}

impl Frame {
    pub fn hit(&self, x: f64, y: f64) -> Option<&Target> {
        Target::hit(&self.targets, x, y)
    }
    pub fn find(&self, action: &Action) -> Option<&Target> {
        self.targets.iter().find(|t| &t.action == action)
    }
    fn viewport(&mut self, max_h: i32, offset: i32) {
        let limit = max_h.max(1);
        self.max_scroll = (self.scene.h - limit).max(0);
        self.scene.h = self.scene.h.min(limit);
        self.translate(-offset.clamp(0, self.max_scroll));
    }
    fn translate(&mut self, shift: i32) {
        if shift != 0 {
            self.scene.translate(0, shift);
            for target in &mut self.targets {
                target.rect.y += shift;
                if let Some(r) = &mut target.track {
                    r.y += shift;
                }
            }
            if let Some(r) = &mut self.notification_area {
                r.y += shift;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Location {
    pub page: Page,
    pub focus: Option<Action>,
    pub scroll: i32,
}
impl Location {
    fn new(page: Page) -> Self {
        Self {
            page,
            focus: None,
            scroll: 0,
        }
    }
}

pub struct Panel {
    pub output: String,
    pub root: Module,
    pub(crate) keyboard_open: bool,
    tray_all: bool,
    pub location: Location,
    pub month: NaiveDate,
    pub notification_offset: usize,
    history: Vec<Location>,
    error: Option<&'static str>,
}
impl Panel {
    fn section(&self) -> Module {
        std::iter::once(&self.location)
            .chain(self.history.iter().rev())
            .find_map(|location| match location.page {
                Page::Main(module) => Some(module),
                Page::Confirm(SessionAction::Lock) | Page::SessionRequest(SessionAction::Lock) => {
                    Some(Module::Lock)
                }
                Page::Confirm(_) | Page::SessionRequest(_) => Some(Module::Power),
                _ => None,
            })
            .unwrap_or(self.root)
    }
    fn push(&mut self, page: Page) {
        self.history
            .push(std::mem::replace(&mut self.location, Location::new(page)));
        self.reset_transient();
    }
    fn reset_transient(&mut self) {
        self.error = None;
    }
    fn pop(&mut self) -> bool {
        self.reset_transient();
        if let Some(previous) = self.history.pop() {
            self.location = previous;
            true
        } else {
            false
        }
    }
    pub fn focused(&self) -> Option<&Action> {
        self.location.focus.as_ref()
    }
}

struct View<'a> {
    frame: Frame,
    theme: &'a Theme,
    focus: Option<&'a Action>,
    hover: Option<&'a Action>,
    back_to_controls: bool,
}

impl<'a> View<'a> {
    fn new(
        theme: &'a Theme,
        w: i32,
        h: i32,
        focus: Option<&'a Action>,
        hover: Option<&'a Action>,
    ) -> Self {
        FRAMES.set(FRAMES.get() + 1);
        Self {
            theme,
            focus,
            hover,
            back_to_controls: false,
            frame: Frame {
                scene: Scene::new(w, h, theme.surface),
                targets: vec![],
                max_scroll: 0,
                notification_area: None,
                notification_limit: 0,
            },
        }
    }
    fn w(&self) -> i32 {
        self.frame.scene.w
    }

    fn target(&mut self, rect: Rect, action: Action, name: impl Into<String>) -> bool {
        let focused = self.focus == Some(&action);
        if focused {
            self.frame.scene.fill(rect, self.theme.accent);
        } else if self.hover == Some(&action) && action != Action::Hint {
            self.frame.scene.fill(rect, self.theme.hover);
        }
        self.frame.targets.push(Target {
            rect,
            name: name.into(),
            action,
            track: None,
        });
        focused
    }
    fn color(&self, focus: bool, normal: Color) -> Color {
        if focus { self.theme.on_accent } else { normal }
    }
}
