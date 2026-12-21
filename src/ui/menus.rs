use super::{
    Action, Frame, Page, Panel, Shell, View,
    bar::icon,
    components::{Leading, ROW, Row, device_icon},
};
use crate::{
    backend::{Command as Cmd, PowerMode, Provider, SessionAction, Slider, State, Status},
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
        let s = self.state();
        let h = if let Some(height) = v.services(self, p, layout) {
            height
        } else {
            match &p.location.page {
                Page::Main(Clock | Calendar | Media) => v.hub(self, p, width),
                Page::Main(Mic) => {
                    v.row(
                        29,
                        Row::new(icon(Mic, s), Mic.label(), Action::Device(Cmd::Mic))
                            .active(s.mic_on),
                    );
                    58
                }
                Page::Main(Launcher) => v.launcher(self, height - layout.height),
                Page::Main(Clipboard) => v.clipboard(self, height - layout.height),
                Page::Main(Notifications) => {
                    v.notifications(s, p, width.min(360), false);
                    300
                }
                Page::Main(Network) => v.network(s, p),
                Page::Main(Bluetooth) => v.bluetooth(s, p),
                Page::Main(Controls) => v.controls(self, &layout.collection),
                Page::Main(Audio) => v.audio(s),
                Page::Main(Brightness) => {
                    v.slider(29, Slider::Brightness, Leading::Icon(Icon::Sun), s);
                    if self.cfg.enabled(Night) {
                        v.row(
                            77,
                            Row::new(Icon::Moon, Night.label(), Action::Device(Cmd::Night))
                                .detail(if s.night { "开启" } else { "关闭" })
                                .active(s.night),
                        );
                        110
                    } else {
                        58
                    }
                }
                Page::Main(Battery) => {
                    v.battery(s, self.cfg.modules.get(&PowerProfiles) != Some(&false))
                }
                Page::Main(PowerProfiles) => v.mock_profiles(s, 29),
                Page::Main(Power) => v.power(self),
                Page::Main(Nearby) => v.extension(self, p),
                Page::Network(i) => v.network_details(s, *i),
                Page::Credentials(i) => {
                    v.back_heading(&s.networks.get(*i)?.name);
                    v.message(67, "模拟口令 · 请勿输入真实密码");
                    v.message(101, &"•".repeat(p.typed));
                    if let Some(err) = p.error {
                        v.message(132, err);
                    }
                    v.choice(170, Action::Submit(*i), "连接", false);
                    198
                }
                Page::Device(i) => v.device_details(s, *i),
                Page::Pair(i) => {
                    v.back_heading(&s.devices.get(*i)?.name);
                    v.message(68, "模拟配对 · 确认两端数字一致");
                    v.message(100, "874 021");
                    v.choice(140, Action::Device(Cmd::Pair(*i)), "配对", false);
                    168
                }
                Page::BatteryInfo => {
                    v.back_heading("电池");
                    v.message(68, &format!("当前电量   {}%", s.battery?));
                    v.message(102, &format!("性能模式   {}", s.mode.label()));
                    132
                }
                Page::Confirm(a) if s.is_mock() => {
                    v.back_heading(a.label());
                    v.message(67, "仅模拟 · 不会执行系统操作");
                    v.choice(
                        112,
                        Action::Device(Cmd::Session(*a)),
                        &format!("确认{}", a.label()),
                        true,
                    );
                    142
                }
                Page::Share(name) => {
                    v.heading("附近分享", None, None);
                    v.message(68, name);
                    v.choice(110, Action::Back, "取消", false);
                    v.choice(152, Action::ShareConfirm, "模拟选择 · 不传输文件", false);
                    182
                }
                Page::Notice(i) if !s.is_mock() => {
                    v.notice(s.system.as_ref()?.notices.items.get(*i)?, *i)
                }
                Page::Notice(i) => {
                    let n = s.notifications.get(*i)?;
                    v.back_heading(&n.app);
                    v.message(66, &n.message);
                    v.choice(110, Action::Device(Cmd::Dismiss(*i)), "移除", false);
                    138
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
        Mic => Action::Device(Cmd::Mic),
        Night => Action::Device(Cmd::Night),
        Lock => Action::Device(Cmd::Session(SessionAction::Lock)),
        Display => Action::Page(Page::Message("显示器排列 · 由合成器管理".into())),
        Keyboard => Action::Page(Page::Message("键盘布局 · 由合成器管理".into())),
        _ => Action::Page(Page::Main(m)),
    }
}

impl View<'_> {
    fn radio_heading(&mut self, m: Module, on: bool, p: &Panel) {
        let command = if m == Network {
            Cmd::Wifi
        } else {
            Cmd::Bluetooth
        };
        let refresh = if p.scan.is_some() {
            (Icon::Close, Action::Scan(m), "取消刷新")
        } else {
            (Icon::Refresh, Action::Scan(m), "刷新")
        };
        self.heading(
            m.label(),
            on.then_some(Action::Device(command)),
            on.then_some(refresh),
        );
        if !on {
            self.choice(68, Action::Device(command), "已关闭 · 点击开启", false);
        }
    }
    fn network(&mut self, s: &State, p: &Panel) -> i32 {
        self.radio_heading(Network, s.wifi_on, p);
        if !s.wifi_on {
            return 98;
        }
        for (i, n) in s.networks.iter().enumerate() {
            let connected = s.connected == Some(i);
            let icon = if n.secured && !connected {
                Icon::Lock
            } else {
                Icon::Wifi
            };
            self.row(
                67 + i as i32 * ROW,
                Row::new(icon, &n.name, Action::Wifi(i))
                    .detail(format!("{}%", n.signal))
                    .checked(connected),
            );
        }
        if s.networks.is_empty() {
            self.message(67, "未发现网络");
        }
        52 + s.networks.len().max(1) as i32 * ROW
    }
    fn bluetooth(&mut self, s: &State, p: &Panel) -> i32 {
        self.radio_heading(Bluetooth, s.bluetooth_on, p);
        if !s.bluetooth_on {
            return 98;
        }
        for (i, d) in s.devices.iter().enumerate() {
            let detail = d
                .battery
                .filter(|_| d.connected)
                .map(|n| format!("{n}%"))
                .unwrap_or_default();
            let page = if d.paired {
                Page::Device(i)
            } else {
                Page::Pair(i)
            };
            self.row(
                67 + i as i32 * ROW,
                Row::new(device_icon(d.kind), &d.name, Action::Page(page))
                    .detail(detail)
                    .checked(d.connected),
            );
        }
        if s.devices.is_empty() {
            self.message(67, "未发现设备");
        }
        52 + s.devices.len().max(1) as i32 * ROW
    }
    fn network_details(&mut self, s: &State, i: usize) -> i32 {
        let Some(n) = s.networks.get(i) else {
            self.back_heading("网络已消失");
            return 52;
        };
        self.back_heading(&n.name);
        let connected = s.connected == Some(i);
        let y = if connected {
            self.message(64, "IP      192.0.2.42");
            self.message(92, "网关    192.0.2.1");
            self.message(120, "DNS     192.0.2.53");
            160
        } else {
            67
        };
        self.row(
            y,
            Row::new(Icon::Wifi, "自动连接", Action::Device(Cmd::AutoConnect(i)))
                .checked(n.auto_connect),
        );
        self.row(
            y + ROW,
            if connected {
                Row::new(Icon::WifiOff, "断开", Action::Device(Cmd::Disconnect))
            } else {
                Row::new(Icon::Wifi, "连接", Action::Device(Cmd::Connect(i)))
            },
        );
        self.row(
            y + ROW * 2,
            Row::new(Icon::Delete, "忘记网络", Action::Device(Cmd::Forget(i))).danger(),
        );
        y + 115
    }
    fn device_details(&mut self, s: &State, i: usize) -> i32 {
        let Some(d) = s.devices.get(i) else {
            self.back_heading("设备已移除");
            return 52;
        };
        self.back_heading(&d.name);
        self.row(
            67,
            Row::new(
                device_icon(d.kind),
                if d.connected { "断开" } else { "连接" },
                Action::Device(Cmd::ToggleDevice(i)),
            )
            .active(d.connected),
        );
        self.row(
            110,
            Row::new(Icon::Check, "信任", Action::Device(Cmd::Trust(i))).checked(d.trusted),
        );
        self.row(
            153,
            Row::new(Icon::Delete, "移除设备", Action::Device(Cmd::Remove(i))).danger(),
        );
        181
    }
    fn audio(&mut self, s: &State) -> i32 {
        self.slider(29, Slider::Volume, Leading::Icon(icon(Audio, s)), s);
        let mut y = 76;
        for (i, out) in s.outputs.iter().enumerate() {
            if i == 0 && !s.devices.first().is_some_and(|d| d.connected) {
                continue;
            }
            let symbol = if i == 0 {
                Icon::Headphones
            } else {
                Icon::Volume
            };
            self.row_with_height(
                y,
                39,
                Row::new(symbol, out, Action::Device(Cmd::SelectOutput(i))).checked(s.output == i),
            );
            y += 39;
        }
        if !s.apps.is_empty() {
            self.divider(y - 14);
        }
        for (i, (name, _)) in s.apps.iter().enumerate() {
            self.slider(y + 19, Slider::App(i), Leading::Name(name), s);
            y += 41;
        }
        y + 14
    }
    fn battery(&mut self, s: &State, profiles: bool) -> i32 {
        let n = s.battery.unwrap_or_default();
        let state = if n == 100 {
            "已充满"
        } else if s.charging {
            "充电中"
        } else {
            "使用电池"
        };
        self.row(
            29,
            Row::new(
                Icon::Battery,
                &format!("{n}%"),
                Action::Page(Page::BatteryInfo),
            )
            .detail(state),
        );
        if profiles {
            self.mock_profiles(s, 77)
        } else {
            58
        }
    }

    fn mock_profiles(&mut self, s: &State, start: i32) -> i32 {
        for (i, (mode, icon)) in [
            (PowerMode::Saver, Icon::Moon),
            (PowerMode::Balanced, Icon::Sun),
            (PowerMode::Performance, Icon::Bolt),
        ]
        .into_iter()
        .enumerate()
        {
            self.row_with_height(
                start + 42 * i as i32,
                42,
                Row::new(icon, mode.label(), Action::Device(Cmd::Profile(mode)))
                    .checked(s.mode == mode),
            );
        }
        start + 111
    }
    fn power(&mut self, shell: &Shell) -> i32 {
        use SessionAction as S;
        let w = self.w();
        let sys = shell.state().system.as_deref();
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
                S::Lock => shell.cfg.enabled(Lock),
                S::Hibernate => sys.is_some_and(|sys| sys.session.hibernate),
                _ => true,
            })
            .collect();
        let count = actions.len();
        for (i, (act, icon)) in actions.into_iter().enumerate() {
            let x = w * i as i32 / count as i32;
            let rect = Rect::new(x, 0, w * (i + 1) as i32 / count as i32 - x, 106);
            let action = match act {
                S::Lock | S::Sleep if sys.is_none() => Action::Device(Cmd::Session(act)),
                _ => Action::Page(Page::Confirm(act)),
            };
            let enabled = sys.is_none_or(|sys| !sys.read_only && sys.session.supports(act));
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
            let condition = s
                .system
                .as_ref()
                .filter(|_| !matches!(m, Power | Lock))
                .and_then(|sys| Provider::of(m).map(|provider| sys.health(provider)));
            let missing =
                condition.is_some_and(|h| h.status != Status::Ready || h.feedback.failed());
            if missing || (m == Audio && !s.has_output()) || (m == Mic && !s.has_input()) {
                let note = condition
                    .filter(|_| missing)
                    .map_or("无设备", |health| health.label());
                let row = Row::new(icon(m, s), m.label(), toggle(m)).detail(note);
                self.row_with_height(cy, 41, if m == Mic { row.disabled() } else { row });
                y += 41;
                continue;
            }
            match m {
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
                    let device = s.devices.iter().find(|d| d.connected);
                    let title = device.map_or(m.label(), |d| &d.name);
                    let detail = if s.bluetooth_on {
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
                Brightness => self.slider(cy, Slider::Brightness, Leading::Icon(Icon::Sun), s),
                Network => {
                    let title = s.network().map_or(m.label(), |n| &n.name);
                    let detail = if s.system.as_ref().is_some_and(|sys| sys.wired)
                        && s.network().is_none()
                    {
                        "有线网络".to_owned()
                    } else if s.system.as_ref().is_some_and(|sys| !sys.wifi_available) {
                        "无无线网卡".to_owned()
                    } else if s.wifi_on {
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
                            .checked(s.network().is_some()),
                    );
                }
                Battery => self.row_with_height(
                    cy,
                    41,
                    Row::new(Icon::Battery, m.label(), toggle(m))
                        .detail(format!("{}%", s.battery.unwrap_or_default())),
                ),
                _ => self.row_with_height(
                    cy,
                    41,
                    Row::new(icon(m, s), m.label(), toggle(m))
                        .active(matches!(m, Mic) && s.mic_on || m == Night && s.night),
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
                let focused = enabled && self.target(cell, toggle(m), m.label());
                let on = match m {
                    Mic => s.mic_on,
                    Night => s.night,
                    Bluetooth => s.bluetooth_on,
                    Network => s.wifi_on,
                    Audio => s.has_output() && !s.muted,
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
