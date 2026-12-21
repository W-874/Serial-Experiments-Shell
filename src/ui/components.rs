//! Native and data-driven lists use the same geometry, target registration,
//! focus inversion, truncation and trailing status column.
use super::{Action, View};
use crate::{
    backend::{DeviceKind, Slider, State},
    config::Color,
    layout::Rect,
    render::{Align, Icon, Scene},
};
impl Scene {
    /// SES-04 segmented track shared by interactive sliders and passive OSDs.
    pub(crate) fn meter(&mut self, track: Rect, value: u8, on: Color, off: Color) {
        let count = (track.w + 2) / 8;
        let filled = (i32::from(value) * count + 50) / 100;
        for i in 0..count {
            self.fill(
                Rect::new(track.x + i * 8, track.y, 6, track.h),
                if i < filled { on } else { off },
            );
        }
    }
}

pub(super) const PAD: i32 = 18;
pub(super) const ROW: i32 = 43;

pub(super) struct Row<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub detail: String,
    pub active: bool,
    pub checked: bool,
    pub action: Option<Action>,
    pub danger: bool,
}
impl<'a> Row<'a> {
    pub fn new(icon: Icon, label: &'a str, action: Action) -> Self {
        Self {
            icon,
            label,
            detail: String::new(),
            active: false,
            checked: false,
            action: Some(action),
            danger: false,
        }
    }
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }
    pub fn checked(mut self, selected: bool) -> Self {
        self.checked = selected;
        self.active = selected;
        self
    }
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    pub fn disabled(mut self) -> Self {
        self.action = None;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

pub(super) fn device_icon(kind: DeviceKind) -> Icon {
    match kind {
        DeviceKind::Headphones => Icon::Headphones,
        DeviceKind::Speaker => Icon::Volume,
        DeviceKind::Keyboard => Icon::Keyboard,
        DeviceKind::Phone => Icon::Phone,
        DeviceKind::Other => Icon::Bluetooth,
    }
}

pub(super) enum Leading<'a> {
    Icon(Icon),
    Name(&'a str),
}

impl View<'_> {
    pub(super) fn row(&mut self, y: i32, row: Row<'_>) {
        self.row_with_height(y, ROW, row);
    }
    pub(super) fn row_with_height(&mut self, y: i32, height: i32, row: Row<'_>) {
        let t = self.theme;
        let w = self.w();
        let enabled = row.action.is_some();
        let focused = if let Some(action) = row.action {
            let name = if row.detail.is_empty() {
                row.label.to_owned()
            } else {
                format!("{} · {}", row.label, row.detail)
            };
            self.target(Rect::new(0, y - height / 2, w, height), action, name)
        } else {
            false
        };
        let icon_color = if !enabled {
            t.disabled
        } else if row.danger {
            t.danger
        } else if row.active {
            t.accent
        } else {
            t.secondary
        };
        let size = match row.icon {
            Icon::Lock => 15,
            Icon::Bluetooth => 18,
            Icon::Keyboard => 17,
            Icon::Phone => 16,
            Icon::Check | Icon::Right => 12,
            _ => 16,
        };
        let c = self.color(focused, icon_color);
        self.frame.scene.icon(PAD + 9, y, row.icon, size, c);
        let fg = self.color(focused, t.foreground);
        let dim = self.color(focused, t.secondary);
        let status_end = w - 46;
        let status_width = if row.detail.is_empty() {
            0
        } else {
            row.detail
                .chars()
                .map(|c| if c.is_ascii() { 8 } else { 13 })
                .sum::<i32>()
                .min((w / 3).max(0))
                + 2
        };
        let x = if w < 250 { 41 } else { 52 };
        self.frame.scene.text(
            Rect::new(x, y - 12, status_end - status_width - x - 8, 24),
            row.label,
            14,
            fg,
            Align::Left,
        );
        self.frame.scene.text(
            Rect::new(status_end - status_width, y - 12, status_width, 24),
            row.detail,
            12,
            dim,
            Align::Right,
        );
        if row.checked {
            let checked = self.color(focused, t.accent);
            self.frame.scene.icon(w - 25, y, Icon::Check, 12, checked);
        } else if enabled {
            self.frame.scene.icon(w - 25, y, Icon::Right, 11, dim);
        }
    }

    pub(super) fn heading(
        &mut self,
        text: &str,
        action: Option<Action>,
        end: Option<(Icon, Action, &str)>,
    ) {
        let w = self.w();
        let t = self.theme;
        let left = if self.back_to_controls {
            let focused = self.target(Rect::new(0, 0, 42, 46), Action::Back, "返回控制中心");
            let color = self.color(focused, t.accent);
            self.frame.scene.icon(22, 24, Icon::Left, 13, color);
            42
        } else {
            0
        };
        let focused = if let Some(action) = action {
            self.target(
                Rect::new(left, 0, w - 52 - left, 46),
                action,
                format!("切换 {text}"),
            )
        } else {
            false
        };
        let color = self.color(focused, t.foreground);
        let start = if left > 0 { left + 6 } else { PAD };
        self.frame.scene.text(
            Rect::new(start, 9, w - 52 - start, 30),
            text,
            16,
            color,
            Align::Left,
        );
        if let Some((icon, action, hint)) = end {
            let focused = self.target(Rect::new(w - 52, 0, 52, 46), action, hint);
            let accent = self.color(focused, t.accent);
            self.frame.scene.icon(w - 28, 24, icon, 14, accent);
        }
    }

    pub(super) fn back_heading(&mut self, text: &str) {
        let t = self.theme;
        let focused = self.target(Rect::new(0, 0, self.w(), 46), Action::Back, "返回");
        let color = self.color(focused, t.foreground);
        let accent = self.color(focused, t.accent);
        self.frame.scene.icon(26, 24, Icon::Left, 13, accent);
        let w = self.w();
        self.frame
            .scene
            .text(Rect::new(48, 8, w - 66, 32), text, 16, color, Align::Left);
    }

    pub(super) fn message(&mut self, y: i32, text: &str) {
        let w = self.w();
        self.frame.scene.text(
            Rect::new(PAD, y - 12, w - 2 * PAD, 24),
            text,
            13,
            self.theme.secondary,
            Align::Left,
        );
    }

    pub(super) fn divider(&mut self, y: i32) {
        let w = self.w();
        self.frame
            .scene
            .fill(Rect::new(PAD, y, w - 2 * PAD, 1), self.theme.track);
    }

    pub(super) fn slider(&mut self, y: i32, slider: Slider, leading: Leading<'_>, s: &State) {
        let w = self.w();
        let t = self.theme;
        let value = s.level(slider).unwrap_or_default();
        let name = match leading {
            Leading::Name(label) => label,
            Leading::Icon(_) if slider == Slider::Brightness => "亮度",
            Leading::Icon(_) => "音量",
        };
        let enabled = !s.read_only()
            && s.level(slider).is_some()
            && (slider != Slider::Brightness
                || s.system.as_ref().is_none_or(|sys| sys.backlight.writable));
        let focused = enabled
            && self.target(
                Rect::new(0, y - 20, w, 41),
                Action::Adjust(slider),
                format!("{name} {value}%"),
            );
        let accent = self.color(focused, t.accent);
        let fg = self.color(focused, t.foreground);
        let dim = self.color(focused, t.secondary);
        let muted = slider == Slider::Volume && s.muted;
        let (x, max_segments, number_color, size) = match leading {
            Leading::Icon(icon) => {
                self.frame
                    .scene
                    .icon(PAD + 9, y, icon, 18, if muted { dim } else { accent });
                (54, 30, fg, 14)
            }
            Leading::Name(label) => {
                let start = (w / 3).min(98);
                self.frame.scene.text(
                    Rect::new(PAD, y - 12, start - PAD - 4, 24),
                    label,
                    13,
                    fg,
                    Align::Left,
                );
                (start, 24, dim, 13)
            }
        };
        let count = ((w - x - 65) / 8).clamp(1, max_segments);
        let track = Rect::new(x, y - 5, count * 8 - 2, 10);
        if enabled {
            self.frame.targets.last_mut().unwrap().track = Some(track);
        }
        self.frame.scene.meter(
            track,
            if muted { 0 } else { value },
            accent,
            if focused { t.secondary } else { t.track },
        );
        self.frame.scene.text(
            Rect::new(w - 58, y - 13, 40, 26),
            format!("{value}%"),
            size,
            number_color,
            Align::Right,
        );
    }

    pub(super) fn choice(&mut self, y: i32, action: Action, label: &str, danger: bool) {
        let w = self.w();
        let focused = self.target(Rect::new(0, y - 20, w, 40), action, label);
        let color = self.color(
            focused,
            if danger {
                self.theme.danger
            } else {
                self.theme.foreground
            },
        );
        self.frame.scene.text(
            Rect::new(PAD, y - 12, w - 2 * PAD, 24),
            label,
            14,
            color,
            Align::Left,
        );
    }
}
