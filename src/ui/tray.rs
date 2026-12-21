//! A compact bar strip and a keyboard-accessible list share the same targets.
use super::{Action, View};
use crate::{
    backend::{Command, Feedback, Provider, System, TrayItem},
    layout::Rect,
    render::{Align, Icon},
};

impl View<'_> {
    fn tray_icon(&mut self, item: &TrayItem, x: i32, y: i32, focused: bool) {
        if let Some(ref icon) = item.icon {
            self.frame
                .scene
                .cover(Rect::new(x - 8, y - 8, 16, 16), Some(icon.clone()));
        } else {
            // A missing theme icon must not make the entry indistinguishable.
            let letter = item
                .title
                .chars()
                .find(|c| !c.is_whitespace())
                .unwrap_or('·');
            self.frame.scene.text(
                Rect::new(x - 11, y - 11, 22, 22),
                letter.to_string(),
                13,
                self.color(
                    focused,
                    if item.attention {
                        self.theme.danger
                    } else {
                        self.theme.foreground
                    },
                ),
                Align::Center,
            );
        }
        if item.attention {
            self.frame.scene.fill(
                Rect::new(x - 8, y + 10, 16, 1),
                self.color(focused, self.theme.danger),
            );
        }
    }

    pub(super) fn tray_bar(&mut self, sys: &System, rect: Rect, limit: usize) {
        let items = &sys.tray.items;
        let expanded = (rect.w / 28) as usize;
        let count = if items.len() > expanded {
            expanded.saturating_sub(1)
        } else {
            expanded
        }
        .min(items.len())
        .min(limit);
        for (i, item) in items.iter().take(count).enumerate() {
            let cell = Rect::new(rect.x + i as i32 * 28, 0, 28, rect.h);
            let active = self.target(cell, Action::TrayItem(i), &item.title);
            self.tray_icon(item, cell.cx(), cell.cy(), active);
        }
        if items.len() > count || items.is_empty() {
            let x = count as i32 * 28;
            let cell = Rect::new(rect.x + x, 0, rect.w - x, rect.h);
            let active = self.target(cell, Action::Entry(crate::config::Module::Tray), "系统托盘");
            self.frame.scene.icon(
                cell.cx(),
                cell.cy(),
                Icon::Right,
                12,
                self.color(active, self.theme.secondary),
            );
        }
    }

    pub(super) fn tray(&mut self, sys: &System) -> i32 {
        let data = &sys.tray;
        let feedback = sys.health(Provider::Tray).feedback;
        let w = self.w();
        let mut y = 46;
        if let Some(i) = data.menu {
            let title = data.items.get(i).map_or("系统托盘", |v| v.title.as_str());
            let active = self.target(
                Rect::new(0, 0, w, 46),
                Action::Device(Command::TrayBack),
                "返回",
            );
            self.frame.scene.icon(
                26,
                23,
                Icon::Left,
                13,
                self.color(active, self.theme.accent),
            );
            self.frame.scene.text(
                Rect::new(48, 7, w - 66, 32),
                title,
                16,
                self.color(active, self.theme.foreground),
                Align::Left,
            );
            for (index, item) in data.entries.iter().enumerate() {
                if item.separator {
                    self.divider(y + 4);
                    y += 9;
                    continue;
                }
                let active = item.enabled
                    && self.target(
                        Rect::new(0, y, w, 41),
                        Action::Device(Command::TraySelect(index)),
                        &item.label,
                    );
                let c = self.color(
                    active,
                    if !item.enabled {
                        self.theme.disabled
                    } else {
                        self.theme.foreground
                    },
                );
                if item.checked == Some(true) {
                    self.frame.scene.icon(
                        26,
                        y + 20,
                        Icon::Check,
                        13,
                        self.color(active, self.theme.accent),
                    );
                }
                self.frame.scene.text(
                    Rect::new(48, y + 8, w - 88, 24),
                    &item.label,
                    14,
                    c,
                    Align::Left,
                );
                if item.submenu {
                    self.frame.scene.icon(w - 24, y + 20, Icon::Right, 12, c);
                }
                y += 41;
            }
        } else {
            self.heading("系统托盘", None, None);
            for (i, item) in data.items.iter().enumerate() {
                let active = self.target(
                    Rect::new(0, y, w - 46, 43),
                    Action::TrayItem(i),
                    &item.title,
                );
                self.tray_icon(item, 26, y + 22, active);
                self.frame.scene.text(
                    Rect::new(48, y + 10, w - 100, 24),
                    &item.title,
                    14,
                    self.color(active, self.theme.foreground),
                    Align::Left,
                );
                let focused = self.target(
                    Rect::new(w - 46, y, 46, 43),
                    Action::Device(Command::TrayMenu(i)),
                    "打开菜单",
                );
                self.frame.scene.icon(
                    w - 24,
                    y + 22,
                    Icon::Right,
                    12,
                    self.color(focused, self.theme.secondary),
                );
                y += 43;
            }
        }
        if feedback.failed() || y == 46 {
            self.message(
                y + 20,
                if feedback != Feedback::Idle && feedback != Feedback::Success {
                    feedback.label()
                } else if data.menu.is_some() {
                    "菜单为空"
                } else {
                    "暂无托盘项目"
                },
            );
            y += 41;
        }
        y + 7
    }
}
