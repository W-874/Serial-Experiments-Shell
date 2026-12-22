//! Real service pages. The geometry and primitives are shared with the offline
//! scenes. A missing observation must never be formatted as a zero or "off".
use super::{
    Action, Page, Panel, Shell, View,
    bar::icon,
    components::{Leading, ROW, Row, device_icon},
};
use crate::{
    backend::{Command as Cmd, Feedback, Provider, Slider, State, Status, System},
    config::Module::{self, *},
    render::Icon,
};

impl View<'_> {
    pub(super) fn services(
        &mut self,
        shell: &Shell,
        panel: &Panel,
        layout: &crate::layout::Layout,
    ) -> Option<i32> {
        if let Some(a) = shell.approval() {
            self.back_to_controls = false;
            self.heading(a.target, None, None);
            self.message(67, a.title);
            self.message(101, &a.detail);
            let mut y = 146;
            if a.invalid {
                self.message(133, "输入格式不正确，请检查后重试");
                y += 32;
            }
            if !a.display_only {
                self.choice(
                    y,
                    Action::Approval(a.token, true),
                    if a.editable { "提交" } else { "确认允许" },
                    false,
                );
                y += 41;
            }
            self.choice(y, Action::Approval(a.token, false), "取消", false);
            return Some(y + 28);
        }
        let s = shell.state();
        let sys = s.system.as_deref()?;
        let module = panel.section();
        if module == Media {
            // The compact player owns its empty, loading and error states.
            return None;
        }
        let kind = Provider::of(module)?;
        let health = sys.health(kind);
        if health.status != Status::Ready {
            if module == Notifications && health.status == Status::Unavailable {
                self.message(29, "通知由其他服务管理，或会话总线不可用");
                return Some(58);
            }
            if matches!(module, Network | Bluetooth) {
                self.heading(module.label(), None, None);
                self.message(67, health.label());
                return Some(98);
            }
            self.message(29, health.label());
            return Some(58);
        }
        let height = match panel.location.page {
            Page::Confirm(action) => {
                use crate::backend::SessionAction::*;
                self.back_heading(action.label());
                if sys.read_only || !sys.session.supports(action) {
                    self.message(67, "当前会话无法执行此操作");
                    return Some(96);
                }
                self.message(
                    67,
                    match action {
                        Lock => "请求当前会话的锁屏器锁定屏幕",
                        Sleep => "电脑将进入睡眠状态",
                        Hibernate => "将会话保存到磁盘并休眠",
                        Logout => "将结束本次会话，未保存的工作会丢失",
                        Reboot => "将重新启动电脑，请先保存工作",
                        Shutdown => "将关闭电脑，请先保存工作",
                    },
                );
                self.choice(
                    112,
                    Action::ConfirmDevice(Cmd::Session(action), health.revision),
                    &format!("确认{}", action.label()),
                    true,
                );
                142
            }
            Page::SessionRequest(action) => {
                self.back_heading(action.label());
                let text = match health.feedback {
                    Feedback::Success => "请求已被系统接受",
                    Feedback::Timeout if action == crate::backend::SessionAction::Lock => {
                        "未确认锁定，请检查会话锁屏器"
                    }
                    Feedback::Idle => "会话状态已变化",
                    other => other.label(),
                };
                self.message(67, text);
                96
            }
            Page::Main(Power) if sys.read_only || !sys.session.active => {
                self.message(
                    29,
                    if sys.read_only {
                        "只读模式"
                    } else {
                        "当前会话未激活"
                    },
                );
                58
            }
            Page::Main(Tray) => self.tray(sys, shell, layout),
            Page::Main(Audio) => self.live_audio(s, sys, shell.cfg.enabled(Mic)),
            Page::Main(Mic) => {
                let end = self.live_inputs(s, sys, 29);
                self.operation_note(sys, Provider::Audio, end - 8)
            }
            Page::Main(Brightness) => {
                self.slider(29, Slider::Brightness, Leading::Icon(Icon::Sun), s);
                self.operation_note(sys, Provider::Backlight, 58)
            }
            Page::Main(Battery) => {
                let h = self.live_battery(sys);
                if shell.cfg.enabled(PowerProfiles)
                    && sys.health(Provider::Profiles).status == Status::Ready
                {
                    self.divider(h - 10);
                    self.power_profiles(sys, h + 17)
                } else {
                    h
                }
            }
            Page::Main(PowerProfiles) => self.power_profiles(sys, 29),
            Page::Main(Network | Bluetooth) => self.radios(s, sys, panel, module, kind),
            Page::Network(i) => self.live_network(s, sys, i),
            Page::Device(i) => self.live_device(s, sys, i, shell.cfg.enabled(Audio)),
            Page::Disconnect(i, revision) => {
                let Some(n) = s.network().filter(|_| {
                    !sys.read_only
                        && module == Network
                        && health.revision == revision
                        && !health.feedback.busy()
                        && s.connected == Some(i)
                        && sys.network_details.can_disconnect
                }) else {
                    self.back_heading("当前连接已变化");
                    return Some(52);
                };
                self.back_heading(&n.name);
                self.message(67, "断开当前 Wi-Fi 连接，保留已保存的配置");
                self.choice(
                    112,
                    Action::ConfirmDevice(Cmd::Disconnect, revision),
                    "确认断开",
                    true,
                );
                142
            }
            Page::Trust(i, revision) => {
                let Some(d) = s.devices.get(i).filter(|d| {
                    !sys.read_only
                        && s.bluetooth_on
                        && d.paired
                        && module == Bluetooth
                        && health.revision == revision
                        && sys.bluetooth_details.can_set_trust.contains(&i)
                }) else {
                    self.back_heading("设备已变化，请重新选择");
                    return Some(52);
                };
                self.back_heading(&d.name);
                let (note, confirm) = if d.trusted {
                    ("保留配对，以后可能需要重新授权", "确认取消信任")
                } else {
                    ("允许系统信任此设备的后续连接", "确认信任设备")
                };
                self.message(67, note);
                self.choice(
                    112,
                    Action::ConfirmDevice(Cmd::Trust(i), revision),
                    confirm,
                    !d.trusted,
                );
                142
            }
            Page::Remove(m, i, revision) => {
                let current = if sys.read_only || revision != health.revision || m != module {
                    None
                } else if m == Network {
                    s.networks
                        .get(i)
                        .filter(|n| {
                            n.saved
                                && s.connected != Some(i)
                                && sys.network_details.removable.contains(&i)
                        })
                        .map(|n| {
                            (
                                &n.name,
                                Cmd::Forget(i),
                                "删除已保存的配置和凭据",
                                "确认忘记网络",
                            )
                        })
                } else {
                    s.devices
                        .get(i)
                        .filter(|d| d.paired && !d.connected && s.bluetooth_on)
                        .map(|d| {
                            (
                                &d.name,
                                Cmd::Remove(i),
                                "删除配对信息，使用时需要重新配对",
                                "确认移除设备",
                            )
                        })
                };
                let Some((label, command, note, confirm)) = current else {
                    self.back_heading("设备已变化，请重新选择");
                    return Some(52);
                };
                self.back_heading(label);
                self.message(67, note);
                self.choice(112, Action::ConfirmDevice(command, revision), confirm, true);
                142
            }
            Page::RadioPower(m) => self.switch(s, sys, m, kind),
            _ => return None,
        };
        Some(height)
    }

    fn operation_note(&mut self, sys: &System, kind: Provider, h: i32) -> i32 {
        let feedback = sys.health(kind).feedback;
        let note = if feedback.failed() {
            feedback.label()
        } else if sys.read_only {
            "只读模式"
        } else if kind == Provider::Backlight && !sys.backlight.writable {
            "亮度控制服务不可用"
        } else {
            return h;
        };
        self.message(h + 11, note);
        h + 36
    }

    fn power_profiles(&mut self, sys: &System, mut y: i32) -> i32 {
        use crate::backend::PowerMode;
        let health = sys.health(Provider::Profiles);
        let data = &sys.profiles;
        for &mode in &data.modes {
            let glyph = match mode {
                PowerMode::Saver => Icon::Moon,
                PowerMode::Balanced => Icon::Sun,
                PowerMode::Performance => Icon::Bolt,
            };
            let row = Row::new(
                glyph,
                mode.label(),
                Action::ConfirmDevice(Cmd::Profile(mode), health.revision),
            )
            .checked(data.active == Some(mode));
            self.row(
                y,
                if sys.read_only || health.feedback.busy() {
                    row.disabled()
                } else {
                    row
                },
            );
            y += ROW;
        }
        if data.degraded || data.modes.is_empty() {
            self.message(
                y,
                if data.modes.is_empty() {
                    "系统未提供电源模式"
                } else {
                    "系统暂时限制性能模式"
                },
            );
            y += 34;
        }
        self.operation_note(sys, Provider::Profiles, y - 14)
    }

    fn live_battery(&mut self, sys: &System) -> i32 {
        let data = &sys.battery;
        let Some(percent) = data.percent else {
            self.message(29, "无法读取电量");
            return 58;
        };
        self.row(
            29,
            Row::new(Icon::Battery, &format!("{percent}%"), Action::Hint)
                .detail(data.state.label())
                .disabled(),
        );
        let mut y = 70;
        if let Some(online) = data.ac {
            self.message(
                y,
                if online {
                    "已接入外部电源"
                } else {
                    "未接入外部电源"
                },
            );
            y += 34;
        }
        if let Some(seconds) = data.seconds {
            let label = if data.state == crate::backend::Charge::Charging {
                "预计充满"
            } else {
                "预计剩余"
            };
            let minutes = seconds.div_ceil(60);
            self.message(
                y,
                &format!("{label}   {} 小时 {:02} 分钟", minutes / 60, minutes % 60),
            );
            y += 34;
        }
        if let Some(health) = data.health {
            self.message(y, &format!("电池健康度   {health}%"));
            y += 34;
        }
        if data.count > 1 {
            self.message(y, &format!("合计   {} 块电池", data.count));
            y += 34;
        }
        y
    }

    fn live_inputs(&mut self, s: &State, sys: &System, mut y: i32) -> i32 {
        if s.has_input() {
            let state = if s.mic_on {
                format!("{}%", sys.mic_volume)
            } else {
                "静音".into()
            };
            let row = Row::new(icon(Mic, s), "麦克风", Action::Device(Cmd::Mic))
                .active(s.mic_on)
                .detail(state);
            self.row_with_height(y, 39, if sys.read_only { row.disabled() } else { row });
        } else {
            self.message(y, "没有默认音频输入");
        }
        y += 39;
        for (i, input) in sys.inputs.iter().enumerate() {
            let row = Row::new(Icon::Mic, input, Action::Device(Cmd::SelectInput(i)))
                .checked(sys.input == Some(i));
            self.row_with_height(y, 39, if sys.read_only { row.disabled() } else { row });
            y += 39;
        }
        y
    }

    fn live_audio(&mut self, s: &State, sys: &System, inputs: bool) -> i32 {
        if s.has_output() {
            self.slider(29, Slider::Volume, Leading::Icon(icon(Audio, s)), s);
        } else {
            self.message(29, "没有默认音频输出");
        }
        let mut y = 76;
        for (i, out) in s.outputs.iter().enumerate() {
            let row = Row::new(Icon::Volume, out, Action::Device(Cmd::SelectOutput(i)))
                .checked(s.output == i);
            self.row_with_height(y, 39, if sys.read_only { row.disabled() } else { row });
            y += 39;
        }
        if inputs {
            self.divider(y - 14);
            y += 13;
            y = self.live_inputs(s, sys, y);
        }
        if !s.apps.is_empty() {
            self.divider(y - 14);
            for (i, (name, _)) in s.apps.iter().enumerate() {
                self.slider(y + 14, Slider::App(i), Leading::Name(name), s);
                y += 41;
            }
        }
        self.operation_note(
            sys,
            Provider::Audio,
            if s.apps.is_empty() { y - 8 } else { y + 1 },
        )
    }

    fn radios(&mut self, s: &State, sys: &System, p: &Panel, m: Module, kind: Provider) -> i32 {
        let feedback = sys.health(kind).feedback;
        let wifi = m == Network;
        let on = if wifi { s.wifi_on } else { s.bluetooth_on };
        let available = !wifi || sys.wifi_available;
        let editable = !sys.read_only && available;
        let power = Action::Page(Page::RadioPower(m));
        let header = if wifi && !available {
            "网络"
        } else {
            m.label()
        };
        let mut title = header.to_owned();
        let note = if let Some(error) = p.error {
            error
        } else if feedback != Feedback::Idle {
            feedback.label()
        } else if wifi && sys.connecting {
            "正在连接…"
        } else if wifi && sys.wired && sys.vpn {
            "有线 · VPN"
        } else if wifi && sys.vpn {
            "VPN"
        } else if wifi && sys.wired {
            "有线网络"
        } else if wifi && !sys.online {
            "未连接"
        } else {
            ""
        };
        if !note.is_empty() {
            title.push_str(" · ");
            title.push_str(note);
        }
        if sys.read_only {
            title.push_str(" · 只读");
        }
        let busy = feedback.busy();
        let end = if busy {
            Some((Icon::Close, Action::Device(Cmd::Cancel(m)), "取消"))
        } else if editable && on {
            Some((Icon::Refresh, Action::Scan(m), "刷新"))
        } else {
            None
        };
        self.heading(
            &title,
            (on && editable && !busy).then(|| power.clone()),
            end,
        );
        if !available {
            self.message(
                67,
                if sys.wired {
                    "有线网络已连接 · 无无线网卡"
                } else {
                    "未发现无线网卡"
                },
            );
            return 98;
        }
        if !on {
            if editable && !busy {
                self.choice(68, power, "已关闭 · 点击开启", false);
            } else {
                self.message(67, "已关闭");
            }
            return 98;
        }
        let count = if wifi {
            for (i, n) in s.networks.iter().enumerate() {
                let connected = s.connected == Some(i);
                let glyph = if n.secured && !connected {
                    Icon::Lock
                } else {
                    Icon::Wifi
                };
                let detail = if n.saved && !connected {
                    format!("已保存 {}%", n.signal)
                } else {
                    format!("{}%", n.signal)
                };
                let row = Row::new(glyph, &n.name, Action::Wifi(i))
                    .detail(detail)
                    .checked(connected);
                self.row(67 + i as i32 * ROW, if busy { row.disabled() } else { row });
            }
            s.networks.len()
        } else {
            for (i, d) in s.devices.iter().enumerate() {
                let note = if d.connected {
                    d.battery.map(|n| format!("{n}%")).unwrap_or_default()
                } else if d.paired {
                    "已配对".into()
                } else {
                    String::new()
                };
                let row = Row::new(device_icon(d.kind), &d.name, Action::Page(Page::Device(i)))
                    .detail(note)
                    .checked(d.connected);
                self.row(67 + i as i32 * ROW, if busy { row.disabled() } else { row });
            }
            s.devices.len()
        };
        if count == 0 {
            self.message(
                67,
                if wifi {
                    "未发现网络"
                } else {
                    "未发现设备"
                },
            );
        }
        52 + count.max(1) as i32 * ROW
    }

    fn switch(&mut self, s: &State, sys: &System, m: Module, kind: Provider) -> i32 {
        self.back_heading(m.label());
        let (on, cmd, warning) = if m == Network {
            (s.wifi_on, Cmd::Wifi, "关闭 Wi-Fi 会中断无线连接")
        } else {
            (s.bluetooth_on, Cmd::Bluetooth, "关闭蓝牙会断开已连接的设备")
        };
        self.message(
            67,
            if on {
                warning
            } else {
                "开启此设备的无线电"
            },
        );
        if !sys.read_only {
            self.choice(
                112,
                Action::ConfirmDevice(cmd, sys.health(kind).revision),
                if on { "确认关闭" } else { "确认开启" },
                on,
            );
        }
        142
    }

    fn live_network(&mut self, s: &State, sys: &System, i: usize) -> i32 {
        let Some(n) = s.networks.get(i) else {
            self.back_heading("网络已消失");
            return 52;
        };
        self.back_heading(&n.name);
        let connected = s.connected == Some(i);
        let kind = if connected {
            "已连接"
        } else if n.saved {
            "已保存"
        } else {
            "新网络"
        };
        let security = if n.secured { "加密" } else { "开放" };
        self.message(67, &format!("{kind}   {security}   信号 {}%", n.signal));
        let mut y = 101;
        let data = &sys.network_details;
        if connected {
            for (label, items) in [
                ("IP", &data.addresses),
                ("网关", &data.gateways),
                ("DNS", &data.dns),
            ] {
                for value in items {
                    self.message(y, &format!("{label}    {value}"));
                    y += 30;
                }
            }
        }
        if !sys.read_only && n.saved {
            let version = sys.health(Provider::Network).revision;
            let enabled = data.editable.contains(&i);
            let row = Row::new(
                Icon::Wifi,
                "自动连接",
                Action::ConfirmDevice(Cmd::AutoConnect(i), version),
            )
            .checked(n.auto_connect);
            self.row(y + 6, if enabled { row } else { row.disabled() });
            y += ROW;
            if !connected && data.removable.contains(&i) {
                self.row(
                    y + 6,
                    Row::new(
                        Icon::Delete,
                        "忘记网络",
                        Action::Page(Page::Remove(Network, i, version)),
                    )
                    .danger(),
                );
                y += ROW;
            }
        }
        if sys.read_only {
            return y - 3;
        }
        if connected {
            if data.can_disconnect {
                let revision = sys.health(Provider::Network).revision;
                self.row(
                    y + 6,
                    Row::new(
                        Icon::WifiOff,
                        "断开连接",
                        Action::Page(Page::Disconnect(i, revision)),
                    )
                    .danger(),
                );
                y += ROW;
            }
            return y - 3;
        }
        if data.unavailable.contains(&i) {
            self.message(y, "无法确认唯一配置或不支持此认证方式");
            return y + 30;
        }
        if !n.saved && !sys.external_agents && sys.agent != Some(Provider::Network) {
            self.message(101, "新网络需要启用认证代理");
            return 132;
        }
        let cmd = if n.saved {
            Cmd::Connect(i)
        } else {
            Cmd::ConnectNew(i)
        };
        let notice = if n.saved {
            "切换网络可能会中断当前连接"
        } else if sys.agent == Some(Provider::Network) {
            "临时连接 · 切换会中断当前连接"
        } else {
            "临时连接 · 由系统代理处理认证"
        };
        self.message(y, notice);
        self.choice(
            y + 45,
            Action::ConfirmDevice(cmd, sys.health(Provider::Network).revision),
            "确认连接",
            false,
        );
        y + 75
    }

    fn live_device(&mut self, s: &State, sys: &System, i: usize, route: bool) -> i32 {
        let Some(d) = s.devices.get(i) else {
            self.back_heading("设备已移除");
            return 52;
        };
        self.back_heading(&d.name);
        let state = if d.connected {
            "已连接"
        } else if d.paired {
            "已配对"
        } else {
            "未配对"
        };
        let detail = d
            .battery
            .map(|n| format!("{state}   电池 {n}%"))
            .unwrap_or_else(|| state.into());
        let detail =
            if sys.read_only && d.paired && sys.bluetooth_details.can_set_trust.contains(&i) {
                format!("{detail}   {}", if d.trusted { "已信任" } else { "未信任" })
            } else {
                detail
            };
        self.message(67, &detail);
        let mut y = 112;
        let revision = sys.health(Provider::Bluetooth).revision;
        use crate::backend::DeviceKind;
        if d.connected && route && matches!(d.kind, DeviceKind::Headphones | DeviceKind::Speaker) {
            self.row(
                y,
                Row::new(
                    Icon::Volume,
                    "音频输入与输出",
                    Action::Page(Page::Main(Audio)),
                ),
            );
            y += ROW;
        }
        if sys.read_only || d.connected && !d.paired {
            return y - 14;
        }
        if d.paired
            && !d.connected
            && s.bluetooth_on
            && sys.bluetooth_details.can_remove.contains(&i)
        {
            self.row(
                y,
                Row::new(
                    Icon::Delete,
                    "移除设备",
                    Action::Page(Page::Remove(Bluetooth, i, revision)),
                )
                .danger(),
            );
            y += ROW;
        }
        if d.paired && s.bluetooth_on && sys.bluetooth_details.can_set_trust.contains(&i) {
            self.row(
                y,
                Row::new(
                    Icon::Check,
                    "信任设备",
                    Action::Page(Page::Trust(i, revision)),
                )
                .checked(d.trusted),
            );
            y += ROW;
        }
        let (cmd, label) = if d.paired {
            (
                Cmd::ToggleDevice(i),
                if d.connected {
                    "确认断开"
                } else {
                    "确认连接"
                },
            )
        } else if sys.agent == Some(Provider::Bluetooth) {
            (Cmd::Pair(i), "确认配对 · 由 SES 处理认证")
        } else if sys.external_agents {
            (Cmd::Pair(i), "确认配对 · 使用系统代理")
        } else {
            self.message(101, "配对需要启用认证代理");
            return 132;
        };
        self.choice(y, Action::ConfirmDevice(cmd, revision), label, d.connected);
        y + 30
    }
}
