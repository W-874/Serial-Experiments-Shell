//! A visible item leads straight to its DBusMenu. Only the part of the tray
//! that did not fit on this output needs an application list.
use super::{Action, Key, Page, Shell, View};
use crate::{
    backend::{Command, Provider, Status, System, TrayItem},
    config::Module::Tray,
    layout::{Layout, Rect},
    render::{Align, Icon},
};

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Pending,
    Requested,
    Open,
}

#[derive(Clone, Copy)]
pub(super) struct Pick {
    token: u64,
    folded: bool,
    visible: usize,
    phase: Phase,
}

impl Shell {
    pub(crate) fn tray_item(&mut self, output: &str, token: u64, context: bool) {
        let Some(item) = self
            .state()
            .system
            .as_ref()
            .and_then(|s| s.tray.items.iter().find(|item| item.token == token))
        else {
            return;
        };
        if !item.has_menu {
            let context = context || item.is_menu;
            self.close();
            self.command(if context {
                Command::TrayMenu(token)
            } else {
                Command::TrayActivate(token)
            });
            return;
        }
        let same = self
            .panel
            .as_ref()
            .is_some_and(|p| p.output == output && p.section() == Tray);
        if same && self.tray_pick.is_some_and(|pick| pick.token == token) {
            self.close();
            return;
        }
        if same || self.open(output, Tray, false) {
            self.tray_pick = Some(Pick {
                token,
                folded: false,
                visible: 0,
                phase: Phase::Pending,
            });
            self.reset_tray_focus();
        }
    }

    fn reset_tray_focus(&mut self) {
        if let Some(p) = &mut self.panel {
            p.location.scroll = 0;
            p.location.focus = None;
        }
    }

    pub(super) fn tray_overflow(&mut self, output: &str) {
        if self.tray_pick.is_some()
            && self
                .panel
                .as_ref()
                .is_some_and(|p| p.output == output && p.root == Tray)
        {
            self.return_to_overflow();
        } else {
            self.open(output, Tray, true);
        }
    }

    fn return_to_overflow(&mut self) {
        self.tray_pick = None;
        self.command(Command::TrayClose);
        self.reset_tray_focus();
    }

    pub(super) fn tray_back(&mut self) -> bool {
        let Some(pick) = self.tray_pick else {
            return false;
        };
        if self.state().system.as_ref().is_some_and(|s| {
            s.tray.can_back
                && s.tray
                    .menu
                    .and_then(|i| s.tray.items.get(i))
                    .is_some_and(|it| it.token == pick.token)
        }) {
            self.command(Command::TrayBack);
            self.reset_tray_focus();
        } else if pick.folded {
            self.return_to_overflow();
        } else {
            self.close();
        }
        true
    }

    pub(crate) fn open_tray(&mut self, output: &str, layout: &Layout, toggle: bool) -> bool {
        if !self.available(Tray) {
            return false;
        }
        if self
            .panel
            .as_ref()
            .is_some_and(|p| p.root == Tray && p.output == output)
        {
            if toggle {
                self.close();
            }
            return true;
        }
        let Some(sys) = self.state().system.as_ref() else {
            return false;
        };
        if sys.tray.items.len() > layout.tray_visible {
            return self.open(output, Tray, false);
        }
        let Some(item) = sys
            .tray
            .items
            .iter()
            .find(|it| it.has_menu)
            .or_else(|| sys.tray.items.first())
        else {
            return false;
        };
        self.tray_item(output, item.token, true);
        true
    }

    pub(super) fn cycle_tray(&mut self, key: &Key) -> bool {
        let Some(pick) = self.tray_pick.filter(|p| !p.folded) else {
            return false;
        };
        let Some(output) = self.panel.as_ref().map(|p| p.output.clone()) else {
            return false;
        };
        let Some(sys) = self.state().system.as_ref() else {
            return false;
        };
        let menus = sys
            .tray
            .items
            .iter()
            .take(pick.visible)
            .filter(|it| it.has_menu)
            .collect::<Vec<_>>();
        let Some(i) = menus.iter().position(|it| it.token == pick.token) else {
            return false;
        };
        if menus.len() <= 1 {
            return false;
        }
        let step = if *key == Key::PageUp {
            menus.len() - 1
        } else {
            1
        };
        self.tray_item(&output, menus[(i + step) % menus.len()].token, false);
        true
    }

    // Establish demand for the menu before issuing a request. A delayed
    // response for a previous application must never display under this one.
    pub(super) fn request_tray_menu(&mut self) {
        if let Some(pick) = &mut self.tray_pick
            && pick.phase == Phase::Pending
        {
            pick.phase = Phase::Requested;
            let token = pick.token;
            self.command(Command::TrayMenu(token));
        }
    }

    pub(crate) fn sync_tray(&mut self, layout: &Layout) {
        if !self
            .panel
            .as_ref()
            .is_some_and(|p| p.location.page == Page::Main(Tray))
        {
            return;
        }
        let Some(sys) = self.state().system.as_ref() else {
            return;
        };
        let data = &sys.tray;
        let Some(mut pick) = self.tray_pick else {
            if data.items.len() <= layout.tray_visible {
                self.close();
            }
            return;
        };
        let Some(i) = data.items.iter().position(|it| it.token == pick.token) else {
            self.close();
            return;
        };
        pick.visible = layout.tray_visible;
        pick.folded = i >= pick.visible;
        if data.menu == Some(i) && pick.phase != Phase::Pending {
            pick.phase = Phase::Open;
        } else if pick.phase == Phase::Open || sys.health(Provider::Tray).status != Status::Ready {
            self.close();
            return;
        }
        self.tray_pick = Some(pick);
    }

    pub(crate) fn tray_anchor(&self, layout: &Layout) -> Option<Rect> {
        let data = &self.state().system.as_ref()?.tray;
        let index = self
            .tray_pick
            .and_then(|pick| data.items.iter().position(|it| it.token == pick.token))
            .unwrap_or(layout.tray_visible);
        layout.tray_cell(index)
    }
}

impl View<'_> {
    fn tray_icon(&mut self, item: &TrayItem, x: i32, y: i32, focused: bool) {
        if let Some(ref icon) = item.icon {
            self.frame.scene.app_icon(
                Rect::new(x - 8, y - 8, 16, 16),
                icon,
                &item.icon_name,
                self.color(focused, self.theme.foreground),
            );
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

    pub(super) fn tray_bar(&mut self, sys: &System, layout: &Layout, selected: Option<Rect>) {
        let items = &sys.tray.items;
        for (i, item) in items.iter().take(layout.tray_visible).enumerate() {
            let Some(cell) = layout.tray_cell(i) else {
                continue;
            };
            self.target(cell, Action::TrayItem(item.token), &item.title);
            let active = selected == Some(cell);
            if active {
                self.frame.scene.fill(cell, self.theme.accent);
            }
            self.tray_icon(item, cell.cx(), cell.cy(), active);
        }
        if items.len() > layout.tray_visible
            && let Some(cell) = layout.tray_cell(layout.tray_visible)
        {
            self.target(
                cell,
                Action::Entry(Tray),
                format!("更多应用 · {}", items.len() - layout.tray_visible),
            );
            let active = selected == Some(cell);
            if active {
                self.frame.scene.fill(cell, self.theme.accent);
            }
            self.frame.scene.icon(
                cell.cx(),
                cell.cy(),
                Icon::Right,
                12,
                self.color(active, self.theme.secondary),
            );
        }
    }

    pub(super) fn tray(&mut self, sys: &System, shell: &Shell, layout: &Layout) -> i32 {
        let data = &sys.tray;
        let feedback = sys.health(Provider::Tray).feedback;
        let w = self.w();
        let Some(pick) = shell.tray_pick else {
            self.heading("更多应用", None, None);
            let mut y = 46;
            for item in data.items.iter().skip(layout.tray_visible) {
                let active = self.target(
                    Rect::new(0, y, w, 43),
                    Action::TrayItem(item.token),
                    &item.title,
                );
                self.tray_icon(item, 26, y + 22, active);
                let ink = self.color(active, self.theme.foreground);
                self.frame.scene.text(
                    Rect::new(48, y + 10, w - 88, 24),
                    &item.title,
                    14,
                    ink,
                    Align::Left,
                );
                if item.has_menu || item.is_menu {
                    self.frame.scene.icon(w - 24, y + 22, Icon::Right, 12, ink);
                }
                y += 43;
            }
            return y + 7;
        };
        let current = data
            .menu
            .and_then(|i| data.items.get(i))
            .filter(|item| item.token == pick.token);
        let Some(current) = current else {
            let note = if feedback.failed() && pick.phase == Phase::Requested {
                feedback.label()
            } else {
                "正在读取…"
            };
            self.message(27, note);
            return 55;
        };
        let mut y = if data.can_back || pick.folded {
            self.back_heading(&current.title);
            46
        } else {
            6
        };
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

        if feedback.failed() || data.entries.is_empty() {
            self.message(
                y + 20,
                if feedback.failed() {
                    feedback.label()
                } else if feedback.busy() {
                    "正在读取…"
                } else {
                    "菜单为空"
                },
            );
            y += 41;
        }
        y + 7
    }
}
