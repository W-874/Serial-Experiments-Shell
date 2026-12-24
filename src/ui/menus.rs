use super::{
    Action, Frame, Page, Panel, Shell, View,
    bar::icon,
    components::{Leading, ROW, Row},
};
use crate::{
    backend::{Command as Cmd, LinkType, Provider, SessionAction, Slider, Status},
    config::{Module, Module::*},
    layout::{Collection, Layout, Rect},
    render::{Align, Icon},
};
use ses_components::Item;

impl Shell {
    pub fn panel_frame(
        &self,
        layout: &Layout,
        width: i32,
        height: i32,
        hover: Option<&Action>,
    ) -> Option<Frame> {
        let p = self.panel.as_ref()?;
        let mut v = View::new(&self.cfg.theme, width.min(360), 1, p.focused(), hover);
        v.back_to_controls = (p.root == Controls
            && matches!(p.location.page, Page::Main(m) if m != Controls))
            || (p.root == Bluetooth && p.location.page == Page::Main(Audio));
        let h = if let Some(height) = v.services(self, p, layout) {
            height
        } else {
            match &p.location.page {
                Page::Main(Clock | Calendar | Media) => v.hub(self, p, width),
                Page::Main(Launcher) => v.launcher(self, height - layout.height),
                Page::Main(Clipboard) => v.clipboard(self, height - layout.height),
                Page::Main(Notifications) => v.notifications(self, p, width.min(360), false),
                Page::Main(Controls) => v.controls(self, &layout.collection),
                Page::Main(Power) => v.power(self, p),
                Page::Main(Nearby) => v.extension(self, p),
                Page::Share(name) => {
                    v.heading("附近分享", None, None);
                    v.message(68, name);
                    v.choice(110, Action::Back, "取消", false);
                    v.choice(152, Action::ShareConfirm, "模拟选择 · 不传输文件", false);
                    182
                }

                Page::Message(text) => {
                    v.message(28, text);
                    if p.history.is_empty() {
                        v.choice(70, Action::Close, "关闭", false);
                    } else {
                        v.choice(70, Action::Back, "返回", false);
                    }
                    98
                }
                _ => return None,
            }
        };
        v.frame.scene.h = h;
        if v.back_to_controls
            && let Page::Main(m) = p.location.page
            && !matches!(m, Bluetooth | Network | Nearby | Tray)
        {
            // Direct Bar panels have no redundant title. A nested panel must
            // still offer a pointer path back to the collection.
            v.frame.translate(46);
            v.frame.scene.h += 46;
            v.back_heading(m.label());
            v.frame.targets.rotate_right(1);
        }
        v.frame.viewport(height - layout.height, p.location.scroll);
        Some(v.frame)
    }
}

fn toggle(m: Module) -> Action {
    match m {
        Launcher | Clock | Calendar | Media | Notifications => Action::Entry(m),
        Mic => Action::Device(Cmd::Mic),
        Night => Action::Device(Cmd::Night),
        Lock => Action::Device(Cmd::Session(SessionAction::Lock)),
        Display => Action::Page(Page::Message("显示器排列 · 由合成器管理".into())),
        Keyboard => Action::Page(Page::Message("键盘布局 · 由合成器管理".into())),
        _ => Action::Page(Page::Main(m)),
    }
}

impl View<'_> {
    fn power(&mut self, shell: &Shell, panel: &Panel) -> i32 {
        use SessionAction as S;
        let w = self.w();
        let sys = shell.state();
        let actions = [
            (S::Lock, Icon::Lock),
            (S::Sleep, Icon::Moon),
            (S::Hibernate, Icon::Hibernate),
            (S::Logout, Icon::Logout),
            (S::Reboot, Icon::Restart),
            (S::Shutdown, Icon::Power),
        ];
        let actions: Vec<_> = actions
            .into_iter()
            .filter(|(action, _)| match action {
                S::Lock => shell.cfg.on_output(&panel.output, Lock),
                S::Hibernate => sys.session.hibernate,
                _ => true,
            })
            .collect();
        let count = actions.len();
        for (i, (act, icon)) in actions.into_iter().enumerate() {
            let x = w * i as i32 / count as i32;
            let rect = Rect::new(x, 0, w * (i + 1) as i32 / count as i32 - x, 106);
            let action = Action::Page(Page::Confirm(act));
            let enabled = !sys.read_only && sys.session.supports(act);
            let focused = enabled && self.target(rect, action, act.label());
            let fg = self.color(
                focused,
                if !enabled {
                    self.theme.disabled
                } else if act == S::Shutdown {
                    self.theme.danger
                } else {
                    self.theme.foreground
                },
            );
            let dim = self.color(
                focused,
                if enabled {
                    self.theme.secondary
                } else {
                    self.theme.disabled
                },
            );
            self.frame.scene.icon(rect.cx(), 37, icon, 20, fg);
            self.frame.scene.text(
                Rect::new(x, 61, rect.w, 24),
                act.label(),
                13,
                dim,
                Align::Center,
            );
        }
        106
    }

    fn controls(&mut self, shell: &Shell, collection: &Collection) -> i32 {
        let s = shell.state();
        let w = self.w();
        let mut y = 0;
        for &m in &collection.automatic {
            let cy = y + 23;
            let condition = Provider::of(m)
                .filter(|_| !matches!(m, Power | Lock))
                .map(|provider| s.health(provider));
            let missing =
                condition.is_some_and(|h| h.status != Status::Ready || h.feedback.failed());
            if missing || (m == Audio && !s.has_output()) || (m == Mic && !s.has_input()) {
                let note = condition.filter(|_| missing).map_or("无设备", |health| {
                    if m == Media {
                        s.media_status()
                    } else {
                        health.label()
                    }
                });
                let row = Row::new(icon(m, s), m.label(), toggle(m)).detail(note);
                self.row_with_height(cy, 41, if m == Mic { row.disabled() } else { row });
                y += 41;
                continue;
            }
            match m {
                Brightness
                    if !s.backlight.writable
                        && !s.read_only()
                        && s.backlight.percent().is_some() =>
                {
                    self.row_with_height(
                        cy,
                        41,
                        Row::new(Icon::Sun, "系统背光", toggle(m)).detail("无法调节"),
                    );
                }
                Audio | Brightness if s.read_only() => {
                    let slider = if m == Audio {
                        Slider::Volume
                    } else {
                        Slider::Brightness
                    };
                    let level = s.level(slider).map(|v| format!("{v}%")).unwrap_or_default();
                    self.row_with_height(
                        cy,
                        41,
                        Row::new(icon(m, s), m.label(), toggle(m)).detail(level),
                    );
                }
                Mic if s.read_only() => self.row_with_height(
                    cy,
                    41,
                    Row::new(icon(m, s), m.label(), toggle(m)).disabled(),
                ),
                Bluetooth => {
                    let device = s.bluetooth.devices.iter().find(|d| d.connected);
                    let title = device.map_or(m.label(), |d| &d.name);
                    let detail = if s.bluetooth.bluetooth_on {
                        device
                            .and_then(|d| d.battery)
                            .map(|n| format!("{n}%"))
                            .unwrap_or_default()
                    } else {
                        "关闭".into()
                    };
                    self.row_with_height(
                        cy,
                        41,
                        Row::new(icon(m, s), title, toggle(m))
                            .detail(detail)
                            .checked(device.is_some()),
                    );
                }
                Audio => self.slider(cy, Slider::Volume, Leading::Icon(icon(m, s)), s),
                Brightness if !s.backlight.device.is_empty() => {
                    self.slider(cy, Slider::Brightness, Leading::Name("系统背光"), s)
                }
                Brightness => self.slider(cy, Slider::Brightness, Leading::Icon(Icon::Sun), s),
                Network => {
                    let wired = s.wifi.primary == LinkType::Ethernet;
                    let title = if wired {
                        "有线网络"
                    } else {
                        s.network().map_or("网络", |n| &n.name)
                    };
                    let detail = if s.wifi.primary != LinkType::Wifi {
                        super::bar::connectivity(s).to_owned()
                    } else if s.wifi.wifi_on {
                        s.network()
                            .map(|n| format!("{}%", n.signal))
                            .unwrap_or_default()
                    } else {
                        "关闭".into()
                    };
                    self.row_with_height(
                        cy,
                        41,
                        Row::new(icon(m, s), title, toggle(m))
                            .detail(detail)
                            .checked(wired || s.network().is_some()),
                    );
                }
                Notifications => self.row_with_height(
                    cy,
                    41,
                    Row::new(icon(m, s), m.label(), toggle(m))
                        .detail(format!("{} 条未读", s.notices.unread)),
                ),
                Battery => self.row_with_height(
                    cy,
                    41,
                    Row::new(Icon::Battery, m.label(), toggle(m)).detail(
                        s.battery
                            .percent
                            .map_or_else(|| "无法读取电量".into(), |n| format!("{n}%")),
                    ),
                ),
                _ => self.row_with_height(
                    cy,
                    41,
                    Row::new(icon(m, s), m.label(), toggle(m)).active(
                        matches!(m, Mic) && s.audio.mic_on || m == Night && s.night == Some(true),
                    ),
                ),
            }
            y += 41;
        }
        if collection.pinned.is_empty() {
            if y == 0 {
                self.message(28, "暂无可用操作");
                return 56;
            }
            return y + 7;
        }
        let row_h = if y > 0 {
            self.divider(y + 8);
            y += 8;
            66
        } else {
            72
        };
        let columns = (w / 46).clamp(1, 6) as usize;
        for row in collection.pinned.chunks(columns) {
            for (i, &m) in row.iter().enumerate() {
                let x = i as i32 * w / row.len() as i32;
                let cell = Rect::new(x, y, (i + 1) as i32 * w / row.len() as i32 - x, row_h);
                let enabled = m != Mic || !s.read_only() && s.has_input();
                let name = if m == Brightness && !s.backlight.device.is_empty() {
                    format!("系统背光 · {}", s.backlight.device)
                } else {
                    m.label().to_owned()
                };
                let focused = enabled && self.target(cell, toggle(m), name);
                let on = match m {
                    Mic => s.audio.mic_on,
                    Night => s.night == Some(true),
                    Notifications => s.notices.unread > 0,
                    Bluetooth => s.bluetooth.bluetooth_on,
                    Network => s.wifi.primary == LinkType::Ethernet || s.wifi.wifi_on,
                    Audio => s.has_output() && !s.audio.muted,
                    _ => false,
                };
                let fg = self.color(
                    focused,
                    if !enabled || !s.ready(m) {
                        self.theme.disabled
                    } else if on {
                        self.theme.accent
                    } else {
                        self.theme.foreground
                    },
                );
                self.frame
                    .scene
                    .icon(cell.cx(), cell.cy(), icon(m, s), 18, fg);
            }
            y += row_h;
        }
        y
    }

    fn extension(&mut self, shell: &Shell, p: &Panel) -> i32 {
        let Some(ext) = &shell.nearby else {
            return 1;
        };
        let Some(frame) = ext.snapshot() else {
            self.heading("附近分享", None, None);
            self.message(66, "暂无数据");
            return 98;
        };
        self.heading(
            &frame.label,
            None,
            (!ext.live()).then_some((Icon::Refresh, Action::Retry, "重新读取示例")),
        );
        let mut y = 67;
        for it in &frame.items {
            let action = Action::Extension {
                generation: ext.generation(),
                rev: frame.rev,
                id: it.action().to_owned(),
            };
            let row = match it {
                Item::Toggle { label, value, .. } => {
                    Row::new(if *value { Icon::On } else { Icon::Off }, label, action)
                        .checked(*value)
                        .detail(if *value { "开启" } else { "关闭" })
                }
                Item::Device { label, detail, .. } => {
                    Row::new(Icon::Phone, label, action).detail(detail)
                }
            };
            self.row(y, if ext.live() { row } else { row.disabled() });
            y += ROW;
        }
        if !ext.live() {
            self.message(y, "快照无效 · 请重新读取");
            y += 36;
        } else if let Some(message) = p.error {
            self.message(y, message);
            y += 36;
        }
        y - 14
    }
}
