use super::{Action, Frame, Shell, View};
use crate::{
    backend::{Provider, Slider, State, Status, compositor::Desktop},
    config::{Color, Module, Module::*, Theme},
    layout::{Capabilities, Layout, Rect},
    render::{Align, Icon},
};

fn battery_ac(s: &State) -> Option<bool> {
    s.system
        .as_ref()
        .map_or(Some(s.charging), |sys| sys.battery.ac)
}

fn battery_color(s: &State, theme: &Theme) -> Color {
    let low = s
        .system
        .as_ref()
        .and_then(|sys| sys.battery.low)
        .unwrap_or_else(|| s.battery.is_some_and(|n| n <= 20));
    match battery_ac(s) {
        Some(true) => theme.accent,
        Some(false) if low => theme.danger,
        _ => theme.foreground,
    }
}

pub(super) fn icon(module: Module, s: &State) -> Icon {
    match module {
        Launcher => Icon::Launcher,
        Bluetooth if !s.ready(Bluetooth) => Icon::Bluetooth,
        Network if !s.ready(Network) => Icon::Wifi,
        Battery if battery_ac(s) == Some(true) => Icon::Bolt,
        Bluetooth if !s.bluetooth_on => Icon::BluetoothOff,
        Bluetooth => Icon::Bluetooth,
        Network if !s.wifi_on => Icon::WifiOff,
        Network => Icon::Wifi,
        Audio if s.muted => Icon::Mute,
        Audio => Icon::Volume,
        Brightness => Icon::Sun,
        Battery => Icon::Battery,
        Controls => Icon::Controls,
        Power => Icon::Power,
        Mic if !s.mic_on => Icon::MicOff,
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
        if !self.available(Clipboard) {
            caps.unavailable.insert(Clipboard);
        }
        if !self.available(Tray) {
            caps.unavailable.insert(Tray);
        }
        if let Some(sys) = &self.state().system {
            caps.tray_items = sys.tray.items.len();
            caps.unavailable.insert(Night);
            if !self.available(Notifications) {
                caps.unavailable.insert(Notifications);
            }
            if sys.read_only {
                caps.unavailable.insert(Lock);
            }
            if sys.health(Provider::Battery).status == Status::Unsupported {
                caps.unavailable.insert(Battery);
            }
        } else if self.state().battery.is_none() {
            caps.unavailable.insert(Battery);
        }
        if self.nearby.is_none() {
            caps.unavailable.insert(Nearby);
        }
        if desktop.title.is_none() {
            caps.unavailable.insert(Title);
        }
        Layout::measure(&self.cfg, &caps, output, width)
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
                    v.target(
                        cell,
                        Action::Workspace(ws.id),
                        format!("工作区 {}", ws.name),
                    );
                    if ws.active {
                        v.frame.scene.fill(cell, t.accent);
                    }
                    let color = if ws.active {
                        t.on_accent
                    } else if ws.urgent {
                        t.danger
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
            if m == Tray
                && let Some(sys) = s.system.as_deref()
            {
                let selected = if active == Some(Tray) {
                    self.tray_anchor(layout)
                } else {
                    None
                };
                v.tray_bar(sys, layout, selected);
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
            let value = match m {
                Network => s.network().map(|n| n.signal),
                Battery => s.battery,
                Audio => s.level(Slider::Volume),
                Brightness => s.level(Slider::Brightness),
                _ => None,
            };
            let status = s
                .system
                .as_ref()
                .and_then(|sys| Provider::of(m).map(|kind| sys.health(kind)));
            let hint = match m {
                Power | Lock => m.label().to_owned(),
                Launcher => m.label().to_owned(),
                _ if status.is_some_and(|h| h.status != Status::Ready || h.feedback.failed()) => {
                    format!("{} · {}", m.label(), status.unwrap().label())
                }
                Audio if !s.has_output() => "没有音频输出".into(),
                Network
                    if s.system.as_ref().is_some_and(|sys| sys.wired) && s.network().is_none() =>
                {
                    "有线网络已连接".into()
                }
                Network if s.system.as_ref().is_some_and(|sys| !sys.wifi_available) => {
                    "未发现无线网卡".into()
                }
                Battery if s.system.is_some() => format!(
                    "{}% · {}",
                    s.battery.unwrap_or_default(),
                    s.system.as_ref().unwrap().battery.state.label()
                ),
                Network if s.network().is_some() => s.network().unwrap().name.clone(),
                Audio if s.muted => format!("静音 · {}%", s.volume),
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
                    _ if !s.ready(m) || (m == Audio && !s.has_output()) => t.disabled,
                    Launcher => t.accent,
                    Battery => battery_color(s, t),
                    Bluetooth if s.bluetooth_on => t.accent,
                    Bluetooth | Network
                        if (m == Bluetooth && !s.bluetooth_on) || (m == Network && !s.wifi_on) =>
                    {
                        t.disabled
                    }
                    Audio if s.muted => t.secondary,
                    Night if s.night => t.accent,
                    Mic if s.mic_on => t.accent,
                    _ => t.foreground,
                }
            };
            if m == Clock {
                v.frame.scene.text(
                    r,
                    self.now.format("%H:%M").to_string(),
                    14,
                    fg,
                    Align::Center,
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
