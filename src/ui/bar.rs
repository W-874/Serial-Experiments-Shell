use super::{Action, Frame, Shell, View};
use crate::{
    backend::{Provider, Slider, State, Status, compositor::Desktop},
    config::{Color, Module, Module::*, Theme},
    layout::{Capabilities, Layout, Rect},
    render::{Align, Icon},
};

fn battery_color(s: &State, theme: &Theme) -> Color {
    let low = s
        .battery
        .low
        .unwrap_or_else(|| s.battery.percent.is_some_and(|n| n <= 20));
    match s.battery.ac {
        Some(true) => theme.accent,
        Some(false) if low => theme.danger,
        _ => theme.foreground,
    }
}

// Layout, painting and hit testing must all agree about whether there is
// a percentage. A real 0% is distinct from an unavailable reading.
fn percentage(module: Module, s: &State) -> Option<u8> {
    match module {
        Network => s.network().map(|n| n.signal),
        Audio => s.level(Slider::Volume),
        Brightness => s.level(Slider::Brightness),
        Battery if s.ready(Battery) => s.battery.percent,
        _ => None,
    }
}

pub(super) fn status_widths(s: &State) -> [i32; Module::PERCENTAGES.len()] {
    Module::PERCENTAGES.map(|m| crate::layout::status_width(percentage(m, s)))
}

pub(super) fn icon(module: Module, s: &State) -> Icon {
    match module {
        Notifications => Icon::Bell,
        Media => Icon::Album,
        Calendar | Clock => Icon::Info,
        Launcher => Icon::Launcher,
        Bluetooth if !s.ready(Bluetooth) => Icon::Bluetooth,
        Network if !s.ready(Network) => Icon::Wifi,
        Battery if s.battery.ac == Some(true) => Icon::Bolt,
        Bluetooth if !s.bluetooth.bluetooth_on => Icon::BluetoothOff,
        Bluetooth => Icon::Bluetooth,
        Network if !s.wifi.wifi_on => Icon::WifiOff,
        Network => Icon::Wifi,
        Audio if s.audio.muted => Icon::Mute,
        Audio => Icon::Volume,
        Brightness => Icon::Sun,
        Battery => Icon::Battery,
        Controls => Icon::Controls,
        Power => Icon::Power,
        Mic if s.has_input() && !s.audio.mic_on => Icon::MicOff,
        Mic => Icon::Mic,
        Night => Icon::Moon,
        Display => Icon::Monitor,
        Keyboard => Icon::Keyboard,
        Lock => Icon::Lock,
        Nearby => Icon::Share,
        Clipboard => Icon::Clipboard,
        _ => Icon::Info,
    }
}

impl Shell {
    pub fn layout(&self, output: &str, width: i32, desktop: &Desktop) -> Layout {
        let mut caps = Capabilities {
            workspaces: desktop.workspaces.len(),
            ..Default::default()
        };
        let cfg = self.cfg.screen(output);
        caps.clock_width = if cfg.clock_format() == "%H:%M" {
            64
        } else {
            (self.measure(&self.now.format(cfg.clock_format()).to_string(), 14) + 22).clamp(44, 320)
        };
        caps.tray_items = self.state().tray.items.len();
        for module in Module::PERCENTAGES {
            caps.percentages[module as usize] = percentage(module, self.state());
        }
        for module in [Clipboard, Tray, Night, Notifications, Lock, Nearby, Battery] {
            if !self.available(module) {
                caps.unavailable.insert(module);
            }
        }
        if desktop.title.is_none() {
            caps.unavailable.insert(Title);
        }
        if !self.state().is_mock() {
            caps.unavailable.extend([Display, Keyboard]);
        }
        Layout::measure(cfg, &caps, output, width)
    }
    pub fn bar(
        &self,
        output: &str,
        width: i32,
        desktop: &Desktop,
        layout: &Layout,
        hover: Option<&Action>,
    ) -> Frame {
        let t = &self.cfg.theme;
        let s = self.state();
        let active = self
            .panel
            .as_ref()
            .filter(|p| p.output == output)
            .map(|p| p.root);
        let mut v = View::new(t, width, layout.height, None, hover);
        v.frame.scene.background = t.background;
        for slot in &layout.slots {
            let m = slot.module;
            let r = slot.rect;
            if m == Workspaces {
                let limit = r.w as usize / 32;
                let pos = desktop
                    .workspaces
                    .iter()
                    .position(|ws| ws.active)
                    .unwrap_or(0);
                let start = (pos + 1).saturating_sub(limit);
                for (i, ws) in desktop
                    .workspaces
                    .iter()
                    .skip(start)
                    .take(limit)
                    .enumerate()
                {
                    let cell = Rect::new(r.x + i as i32 * 32, 0, 32, r.h);
                    if ws.can_activate && !s.read_only() {
                        v.target(
                            cell,
                            Action::Workspace(ws.id),
                            format!("工作区 {}", ws.name),
                        );
                    }
                    if ws.active {
                        v.frame.scene.fill(cell, t.accent);
                    }
                    let color = if ws.active {
                        t.on_accent
                    } else if ws.urgent {
                        t.warning
                    } else {
                        t.secondary
                    };
                    v.frame.scene.icon(
                        cell.cx(),
                        cell.cy(),
                        if ws.active {
                            Icon::Active
                        } else {
                            Icon::Workspace
                        },
                        12,
                        color,
                    );
                }
                continue;
            }
            if m == Tray {
                let selected = if active == Some(Tray) {
                    self.tray_anchor(layout)
                } else {
                    None
                };
                v.tray_bar(s, layout, selected);
                continue;
            }
            if m == Title {
                if let Some(title) = &desktop.title {
                    v.target(r, Action::Hint, title);
                    v.frame.scene.text(
                        Rect::new(r.x + 11, 0, r.w - 16, r.h),
                        title,
                        13,
                        t.foreground,
                        Align::Left,
                    );
                }
                continue;
            }
            let value = percentage(m, s);
            let status = Provider::of(m).map(|kind| s.health(kind));
            let hint = match m {
                Power | Lock => m.label().to_owned(),
                Launcher => m.label().to_owned(),
                _ if status.is_some_and(|h| h.status != Status::Ready || h.feedback.failed()) => {
                    format!("{} · {}", m.label(), status.unwrap().label())
                }
                Audio if !s.has_output() => "没有音频输出".into(),
                Mic if !s.has_input() => "没有默认音频输入".into(),
                Network if s.wifi.wired && s.network().is_none() => "有线网络已连接".into(),
                Network if !s.wifi.wifi_available => "未发现无线网卡".into(),
                Battery => value.map_or_else(
                    || "无法读取电量".into(),
                    |n| format!("{n}% · {}", s.battery.state.label()),
                ),
                Network if s.network().is_some() => s.network().unwrap().name.clone(),
                Audio if s.audio.muted => format!("静音 · {}%", s.audio.volume),
                _ => value.map_or_else(|| m.label().into(), |n| format!("{} {n}%", m.label())),
            };
            v.target(r, Action::Entry(m), hint);
            let selected = active == Some(m);
            if selected {
                v.frame.scene.fill(r, t.accent);
            }
            let fg = if selected {
                t.on_accent
            } else {
                match m {
                    Power | Lock => t.foreground,
                    _ if !s.ready(m)
                        || (m == Mic && !s.has_input())
                        || (matches!(m, Audio | Brightness | Battery) && value.is_none()) =>
                    {
                        t.disabled
                    }
                    Launcher => t.accent,
                    Battery => battery_color(s, t),
                    Bluetooth if s.bluetooth.bluetooth_on => t.accent,
                    Bluetooth | Network
                        if (m == Bluetooth && !s.bluetooth.bluetooth_on)
                            || (m == Network && !s.wifi.wifi_on) =>
                    {
                        t.disabled
                    }
                    Audio if s.audio.muted => t.secondary,
                    Night if s.night == Some(true) => t.accent,
                    Mic if s.audio.mic_on => t.accent,
                    _ => t.foreground,
                }
            };
            if m == Clock {
                v.frame.scene.text(
                    r,
                    self.now
                        .format(self.cfg.screen(output).clock_format())
                        .to_string(),
                    14,
                    fg,
                    Align::Center,
                );
            } else if m == Media
                && r.w >= 70
                && let Some(track) = &s.media.track
            {
                v.frame.scene.text(
                    Rect::new(r.x + 8, 0, r.w - 16, r.h),
                    &track.name,
                    13,
                    fg,
                    Align::Left,
                );
            } else if slot.value
                && let Some(n) = value
            {
                v.frame.scene.indicator(r, icon(m, s), n, fg);
            } else {
                let size = match m {
                    Controls => 14,
                    Power => 15,
                    _ => 16,
                };
                v.frame.scene.icon(r.cx(), r.cy(), icon(m, s), size, fg);
            }
        }
        v.frame
    }
}
