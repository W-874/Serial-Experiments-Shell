//! All device pages consume the same observations and capabilities. A missing observation must never be formatted as a zero or "off".
use super::{
    Action, Page, Panel, Shell, View,
    bar::icon,
    components::{Leading, ROW, Row, device_icon},
};
use crate::{
    backend::{Command as Cmd, Feedback, LinkType, Provider, SessionAction, Slider, State, Status},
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
            self.frame.scene.private = true;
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
        let module = panel.section();
        if module == Media {
            // The compact player owns its empty, loading and error states.
            return None;
        }
        let kind = Provider::of(module)?;
        let health = s.health(kind);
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
                if s.read_only || !s.session.supports(action) {
                    self.message(67, "当前会话无法执行此操作");
                    return Some(96);
                }
                self.message(
                    67,
                    if s.is_mock() {
                        "仅模拟 · 不会执行系统操作"
                    } else {
                        match action {
                            Lock => "请求当前会话的锁屏器锁定屏幕",
                            Sleep => "电脑将进入睡眠状态",
                            Hibernate => "将会话保存到磁盘并休眠",
                            Logout => "将结束本次会话，未保存的工作会丢失",
                            Reboot => "将重新启动电脑，请先保存工作",
                            Shutdown => "将关闭电脑，请先保存工作",
                        }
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
            Page::Main(Power) if s.read_only || !s.session.active => {
                self.message(
                    29,
                    if s.read_only {
                        "只读模式"
                    } else {
                        "当前会话未激活"
                    },
                );
                58
            }
            Page::Main(Tray) => self.tray(s, shell, layout),
            Page::Main(Audio) => self.audio(s, shell.cfg.on_output(&panel.output, Mic)),
            Page::Main(Mic) => {
                let end = self.inputs(s, 29);
                self.operation_note(s, Provider::Audio, end - 8)
            }
            Page::Main(Brightness) => {
                self.slider(29, Slider::Brightness, Leading::Icon(Icon::Sun), s);
                let height = if shell.available(Night) {
                    let on = s.night == Some(true);
                    let row = Row::new(Icon::Moon, Night.label(), Action::Device(Cmd::Night))
                        .detail(if on { "开启" } else { "关闭" })
                        .active(on);
                    self.row(77, if s.read_only { row.disabled() } else { row });
                    110
                } else {
                    58
                };
                let height = if s.backlight.device.is_empty() {
                    height
                } else {
                    self.message(height + 11, &format!("系统背光 · {}", s.backlight.device));
                    height + 36
                };
                self.operation_note(s, Provider::Backlight, height)
            }
            Page::Main(Battery) => {
                let data = &s.battery;
                if let Some(percent) = data.percent {
                    self.row(
                        29,
                        Row::new(
                            Icon::Battery,
                            &format!("{percent}%"),
                            Action::Page(Page::BatteryInfo),
                        )
                        .detail(data.state.label()),
                    );
                } else {
                    self.message(29, "无法读取电量");
                }
                if shell.cfg.on_output(&panel.output, PowerProfiles) && s.ready(PowerProfiles) {
                    self.power_profiles(s, 77)
                } else {
                    58
                }
            }
            Page::BatteryInfo => self.battery_details(s),
            Page::Main(PowerProfiles) => self.power_profiles(s, 29),
            Page::Main(Network | Bluetooth) => self.radios(s, panel, module, kind),
            Page::Network(i) => self.network(s, i),
            Page::Wired => {
                self.back_heading("有线网络");
                if s.wifi.primary != LinkType::Ethernet {
                    self.message(67, "主要连接已变化");
                    return Some(98);
                }
                self.message(67, super::bar::connectivity(s));
                self.link_details(s, 101) - 3
            }
            Page::Device(i) => self.device(s, i, shell.cfg.on_output(&panel.output, Audio)),
            Page::Disconnect(i, revision) => {
                let Some(n) = s.network().filter(|_| {
                    !s.read_only
                        && module == Network
                        && health.revision == revision
                        && !health.feedback.busy()
                        && s.wifi.connected == Some(i)
                        && s.wifi.network_details.can_disconnect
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
                let Some(d) = s.bluetooth.devices.get(i).filter(|d| {
                    !s.read_only
                        && s.bluetooth.bluetooth_on
                        && d.paired
                        && module == Bluetooth
                        && health.revision == revision
                        && s.bluetooth.details.can_set_trust.contains(&i)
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
                let current = if s.read_only || revision != health.revision || m != module {
                    None
                } else if m == Network {
                    s.wifi
                        .networks
                        .get(i)
                        .filter(|n| {
                            n.saved
                                && s.wifi.connected != Some(i)
                                && s.wifi.network_details.removable.contains(&i)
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
                    s.bluetooth
                        .devices
                        .get(i)
                        .filter(|d| {
                            d.paired
                                && !d.connected
                                && s.bluetooth.bluetooth_on
                                && s.bluetooth.details.can_remove.contains(&i)
                        })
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
            Page::RadioPower(m) => self.switch(s, m, kind),
            _ => return None,
        };
        Some(height)
    }

    fn operation_note(&mut self, s: &State, kind: Provider, h: i32) -> i32 {
        let feedback = s.health(kind).feedback;
        let note = if feedback.failed() {
            feedback.label()
        } else if s.read_only {
            "只读模式"
        } else if kind == Provider::Backlight && !s.backlight.writable {
            "亮度控制服务不可用"
        } else {
            return h;
        };
        self.message(h + 11, note);
        h + 36
    }

    fn power_profiles(&mut self, s: &State, mut y: i32) -> i32 {
        use crate::backend::PowerMode;
        let health = s.health(Provider::Profiles);
        let data = &s.profiles;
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
            self.row_with_height(
                y,
                42,
                if s.read_only || health.feedback.busy() {
                    row.disabled()
                } else {
                    row
                },
            );
            y += 42;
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
        self.operation_note(s, Provider::Profiles, y - 15)
    }

    fn battery_details(&mut self, s: &State) -> i32 {
        let data = &s.battery;
        let Some(percent) = data.percent else {
            self.back_heading("无法读取电量");
            return 58;
        };
        self.back_heading(&format!("电池   {percent}%   {}", data.state.label()));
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

    fn inputs(&mut self, s: &State, mut y: i32) -> i32 {
        if s.has_input() {
            let state = if s.audio.mic_on {
                format!("{}%", s.audio.mic_volume)
            } else {
                "静音".into()
            };
            let row = Row::new(icon(Mic, s), "麦克风", Action::Device(Cmd::Mic))
                .active(s.audio.mic_on)
                .detail(state);
            self.row_with_height(y, 39, if s.read_only { row.disabled() } else { row });
        } else {
            self.message(y, "没有默认音频输入");
        }
        y += 39;
        for (i, input) in s.audio.inputs.iter().enumerate() {
            let row = Row::new(Icon::Mic, input, Action::Device(Cmd::SelectInput(i)))
                .checked(s.audio.input == Some(i));
            self.row_with_height(y, 39, if s.read_only { row.disabled() } else { row });
            y += 39;
        }
        y
    }

    fn audio(&mut self, s: &State, inputs: bool) -> i32 {
        if s.has_output() {
            self.slider(29, Slider::Volume, Leading::Icon(icon(Audio, s)), s);
        } else {
            self.message(29, "没有默认音频输出");
        }
        let mut y = 76;
        for (i, out) in s.audio.outputs.iter().enumerate() {
            let icon = if s.audio.headphones.contains(&i) {
                Icon::Headphones
            } else {
                Icon::Volume
            };
            let row = Row::new(icon, out, Action::Device(Cmd::SelectOutput(i)))
                .checked(s.audio.output == Some(i));
            self.row_with_height(y, 39, if s.read_only { row.disabled() } else { row });
            y += 39;
        }
        // The dedicated microphone panel and Control Center own mute.
        // Inline the routing controls when there is a choice of sources.
        if inputs && (s.audio.inputs.len() > 1 || !s.has_output()) {
            self.divider(y - 14);
            y += 13;
            y = self.inputs(s, y);
        }
        if !s.audio.apps.is_empty() {
            self.divider(y - 14);
            for (i, (name, _)) in s.audio.apps.iter().enumerate() {
                self.slider(y + 19, Slider::App(i), Leading::Name(name), s);
                y += 41;
            }
        }
        self.operation_note(
            s,
            Provider::Audio,
            if s.audio.apps.is_empty() {
                y - 8
            } else {
                y + 14
            },
        )
    }

    fn radios(&mut self, s: &State, p: &Panel, m: Module, kind: Provider) -> i32 {
        let feedback = s.health(kind).feedback;
        let wifi = m == Network;
        let on = if wifi {
            s.wifi.wifi_on
        } else {
            s.bluetooth.bluetooth_on
        };
        let available = !wifi || s.wifi.wifi_available;
        let editable = !s.read_only && available;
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
        } else if wifi && s.wifi.primary == LinkType::Ethernet {
            if s.wifi.vpn {
                "有线 · VPN"
            } else {
                "有线网络"
            }
        } else if wifi && s.wifi.connectivity == crate::backend::Connectivity::Portal {
            "需要登录"
        } else if wifi && s.wifi.vpn {
            "VPN"
        } else if wifi && !s.wifi.online && (on || s.wifi.primary != LinkType::Wifi) {
            super::bar::connectivity(s)
        } else {
            ""
        };
        if !note.is_empty() {
            title.push_str(" · ");
            title.push_str(note);
        }
        if s.read_only {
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
        if !available || !on {
            if !available {
                self.message(67, "未发现无线网卡");
            } else if editable && !busy {
                self.choice(68, power, "已关闭 · 点击开启", false);
            } else {
                self.message(67, "已关闭");
            }
            return self.wired_link(s, m, 98);
        }
        let count = if wifi {
            for (i, n) in s.wifi.networks.iter().enumerate() {
                let connected = s.wifi.connected == Some(i);
                let glyph = if n.secured && !connected {
                    Icon::Lock
                } else {
                    Icon::Wifi
                };
                // Keep scan rows compact. The detail page reports profile
                // state and the supported actions for this particular AP.
                let detail = format!("{}%", n.signal);
                let row = Row::new(glyph, &n.name, Action::Wifi(i))
                    .detail(detail)
                    .checked(connected);
                self.row(67 + i as i32 * ROW, if busy { row.disabled() } else { row });
            }
            s.wifi.networks.len()
        } else {
            for (i, d) in s.bluetooth.devices.iter().enumerate() {
                let note = if d.connected {
                    d.battery.map(|n| format!("{n}%")).unwrap_or_default()
                } else if d.paired && s.bluetooth.details.link_only.contains(&i) {
                    "仅链路".into()
                } else {
                    String::new()
                };
                let row = Row::new(device_icon(d.kind), &d.name, Action::Page(Page::Device(i)))
                    .detail(note)
                    .checked(d.connected);
                let blocked = busy && feedback != Feedback::Scanning;
                self.row(
                    67 + i as i32 * ROW,
                    if blocked { row.disabled() } else { row },
                );
            }
            s.bluetooth.devices.len()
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
        self.wired_link(s, m, 52 + count.max(1) as i32 * ROW)
    }

    fn wired_link(&mut self, s: &State, m: Module, mut end: i32) -> i32 {
        if m == Network && s.wifi.primary == LinkType::Ethernet {
            self.row(
                end + 15,
                Row::new(Icon::Ethernet, "有线网络", Action::Page(Page::Wired))
                    .detail(super::bar::connectivity(s))
                    .checked(true),
            );
            end += ROW;
        }
        end
    }

    fn switch(&mut self, s: &State, m: Module, kind: Provider) -> i32 {
        self.back_heading(m.label());
        let (on, cmd, warning) = if m == Network {
            (s.wifi.wifi_on, Cmd::Wifi, "关闭 Wi-Fi 会中断无线连接")
        } else {
            (
                s.bluetooth.bluetooth_on,
                Cmd::Bluetooth,
                "关闭蓝牙会断开已连接的设备",
            )
        };
        self.message(
            67,
            if on {
                warning
            } else {
                "开启此设备的无线电"
            },
        );
        if !s.read_only {
            self.choice(
                112,
                Action::ConfirmDevice(cmd, s.health(kind).revision),
                if on { "确认关闭" } else { "确认开启" },
                on,
            );
        }
        142
    }

    fn link_details(&mut self, s: &State, mut y: i32) -> i32 {
        self.frame.scene.private = true;
        if let Some(link) = &s.wifi.link {
            if !link.name.is_empty() {
                self.message(y, &format!("连接    {}", link.name));
                y += 30;
            }
            if !link.interface.is_empty() {
                self.message(y, &format!("设备    {}", link.interface));
                y += 30;
            }
            if let Some(rate) = link.mbps {
                self.message(y, &format!("速率    {rate} Mb/s"));
                y += 30;
            }
        }
        let data = &s.wifi.network_details;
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
        y
    }

    fn network(&mut self, s: &State, i: usize) -> i32 {
        let Some(n) = s.wifi.networks.get(i) else {
            self.back_heading("网络已消失");
            return 52;
        };
        self.back_heading(&n.name);
        let connected = s.wifi.connected == Some(i);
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
        let data = &s.wifi.network_details;
        if connected && s.wifi.primary == LinkType::Wifi {
            y = self.link_details(s, y);
        }
        if !s.read_only && n.saved {
            let version = s.health(Provider::Network).revision;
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
        if s.read_only {
            return y - 3;
        }
        if connected {
            if data.can_disconnect {
                let revision = s.health(Provider::Network).revision;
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
        if !n.saved && !s.external_agents && s.agent != Some(Provider::Network) {
            self.message(101, "新网络需要启用认证代理");
            return 132;
        }
        let cmd = if n.saved {
            Cmd::Connect(i)
        } else {
            Cmd::ConnectNew(i)
        };
        let notice = if s.is_mock() && !n.saved {
            "模拟连接 · 请勿输入真实密码"
        } else if n.saved {
            "切换网络可能会中断当前连接"
        } else if s.agent == Some(Provider::Network) {
            "临时连接 · 切换会中断当前连接"
        } else {
            "临时连接 · 由系统代理处理认证"
        };
        self.message(y, notice);
        self.choice(
            y + 45,
            Action::ConfirmDevice(cmd, s.health(Provider::Network).revision),
            "确认连接",
            false,
        );
        y + 75
    }

    fn device(&mut self, s: &State, i: usize, route: bool) -> i32 {
        let Some(d) = s.bluetooth.devices.get(i) else {
            self.back_heading("设备已移除");
            return 52;
        };
        self.back_heading(&d.name);
        let link_only = s.bluetooth.details.link_only.contains(&i);
        let state = if d.connected {
            "已连接"
        } else if link_only && !d.paired {
            "未配对 · 临时链路"
        } else if link_only {
            "链路已建立 · 服务未确认"
        } else if d.paired {
            "已配对"
        } else {
            "未配对"
        };
        let detail = d
            .battery
            .map(|n| format!("{state}   电池 {n}%"))
            .unwrap_or_else(|| state.into());
        let detail = if s.read_only && d.paired && s.bluetooth.details.can_set_trust.contains(&i) {
            format!("{detail}   {}", if d.trusted { "已信任" } else { "未信任" })
        } else {
            detail
        };
        self.message(67, &detail);
        let mut y = 112;
        let revision = s.health(Provider::Bluetooth).revision;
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
        if s.read_only || !s.bluetooth.bluetooth_on {
            return y - 14;
        }
        if d.paired && !d.connected && s.bluetooth.details.can_remove.contains(&i) {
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
        if d.paired && s.bluetooth.details.can_set_trust.contains(&i) {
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
        if d.paired {
            if d.connected || link_only {
                self.choice(
                    y,
                    Action::ConfirmDevice(Cmd::SetDeviceConnected(i, false), revision),
                    if link_only {
                        "断开链路"
                    } else {
                        "确认断开"
                    },
                    true,
                );
                y += ROW;
            }
            if !d.connected {
                self.choice(
                    y,
                    Action::ConfirmDevice(Cmd::SetDeviceConnected(i, true), revision),
                    if link_only {
                        "连接服务"
                    } else {
                        "确认连接"
                    },
                    false,
                );
                y += ROW;
            }
            return y - ROW + 30;
        }
        let agent = if s.is_mock() {
            "模拟认证"
        } else if s.agent == Some(Provider::Bluetooth) {
            "SES 认证"
        } else if s.external_agents {
            "系统代理"
        } else {
            self.message(101, "配对需要启用认证代理");
            return 132;
        };
        let both = s.bluetooth.details.can_pair_and_connect.contains(&i);
        let pair = if both { "仅配对" } else { "确认配对" };
        self.choice(
            y,
            Action::ConfirmDevice(Cmd::Pair(i), revision),
            &format!("{pair} · {agent}"),
            false,
        );
        if both {
            y += ROW;
            self.choice(
                y,
                Action::ConfirmDevice(Cmd::PairAndConnect(i), revision),
                "配对并连接",
                false,
            );
        }
        y + 30
    }
}

// Recheck capabilities and identity at the action boundary. A previously
// rendered row is never sufficient authority to change a live device.
impl Shell {
    pub(super) fn accepts_device(&self, output: &str, cmd: Cmd, revision: u64) -> bool {
        let Some(panel) = self.panel.as_ref() else {
            return false;
        };
        let Some(kind) = crate::backend::provider(cmd) else {
            return false;
        };
        let s = self.state();
        let health = s.health(kind);
        if panel.output != output
            || s.read_only()
            || health.status != Status::Ready
            || health.revision != revision
            || health.feedback.busy()
            || (Provider::of(panel.section()) != Some(kind)
                && !(panel.section() == Battery && kind == Provider::Profiles))
        {
            return false;
        }
        match (&panel.location.page, cmd) {
            (Page::Main(Battery | PowerProfiles), Cmd::Profile(mode)) => {
                self.cfg.on_output(&panel.output, PowerProfiles) && s.profiles.modes.contains(&mode)
            }
            (Page::Confirm(a), Cmd::Session(b)) => {
                let module = if b == SessionAction::Lock {
                    Lock
                } else {
                    Power
                };
                *a == b
                    && self.available(module)
                    && self.cfg.on_output(output, module)
                    && s.session.supports(b)
            }
            (Page::RadioPower(Network), Cmd::Wifi)
            | (Page::RadioPower(Bluetooth), Cmd::Bluetooth) => true,
            (Page::Disconnect(i, origin), Cmd::Disconnect) => {
                kind == Provider::Network
                    && *origin == revision
                    && s.wifi.connected == Some(*i)
                    && s.network().is_some()
                    && s.wifi.network_details.can_disconnect
            }
            (Page::Remove(Network, i, origin), Cmd::Forget(j)) => {
                *origin == revision
                    && *i == j
                    && s.wifi.connected != Some(j)
                    && s.wifi.network_details.removable.contains(&j)
            }
            (Page::Trust(i, origin), Cmd::Trust(j)) => {
                *origin == revision
                    && *i == j
                    && kind == Provider::Bluetooth
                    && s.bluetooth.bluetooth_on
                    && s.bluetooth.devices.get(j).is_some_and(|d| d.paired)
                    && s.bluetooth.details.can_set_trust.contains(&j)
            }
            (Page::Remove(Bluetooth, i, origin), Cmd::Remove(j)) => {
                *origin == revision
                    && *i == j
                    && s.bluetooth.bluetooth_on
                    && s.bluetooth.details.can_remove.contains(&j)
                    && s.bluetooth
                        .devices
                        .get(j)
                        .is_some_and(|d| d.paired && !d.connected)
            }
            (Page::Network(i), Cmd::AutoConnect(j)) => {
                *i == j && s.wifi.network_details.editable.contains(&j)
            }
            (Page::Network(i), Cmd::Connect(j) | Cmd::ConnectNew(j)) => {
                *i == j
                    && s.wifi.connected != Some(j)
                    && (matches!(cmd, Cmd::Connect(_))
                        || s.is_mock()
                        || s.external_agents
                        || s.agent == Some(kind))
                    && s.wifi
                        .networks
                        .get(j)
                        .is_some_and(|network| network.saved == matches!(cmd, Cmd::Connect(_)))
                    && !s.wifi.network_details.unavailable.contains(&j)
            }
            (
                Page::Device(i),
                Cmd::Pair(j) | Cmd::PairAndConnect(j) | Cmd::SetDeviceConnected(j, _),
            ) => {
                *i == j
                    && s.bluetooth.bluetooth_on
                    && s.bluetooth.devices.get(j).is_some_and(|d| {
                        if d.paired {
                            match cmd {
                                Cmd::SetDeviceConnected(_, true) => !d.connected,
                                Cmd::SetDeviceConnected(_, false) => {
                                    d.connected || s.bluetooth.details.link_only.contains(&j)
                                }
                                _ => false,
                            }
                        } else {
                            (matches!(cmd, Cmd::Pair(_))
                                || (matches!(cmd, Cmd::PairAndConnect(_))
                                    && s.bluetooth.details.can_pair_and_connect.contains(&j)))
                                && (s.is_mock() || s.external_agents || s.agent == Some(kind))
                        }
                    })
            }
            _ => false,
        }
    }
}
