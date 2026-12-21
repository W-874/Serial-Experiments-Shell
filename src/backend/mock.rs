//! Deterministic in-process device simulation. No bus, subprocess, network,
//! file transfer or power management calls may originate in this adapter.
use super::*;

pub struct Mock(pub State);
const TRACKS: [(&str, u32); 3] = [("Duvet", 197), ("Twilight", 228), ("Rain", 241)];

fn change_track(t: &mut Track, delta: i32) {
    let old = TRACKS.iter().position(|a| a.0 == t.name).unwrap_or(0);
    let index = (old as i64 + i64::from(delta)).rem_euclid(TRACKS.len() as i64) as usize;
    t.name = TRACKS[index].0.into();
    t.duration = TRACKS[index].1;
    t.position = 0;
}

impl Default for Mock {
    fn default() -> Self {
        use DeviceKind::*;
        let networks = [
            ("serial port 874", 82, false, true),
            ("The Wired", 75, true, false),
            ("NAVI-5G", 62, true, true),
            ("Cafe Guest", 48, false, false),
        ]
        .into_iter()
        .map(|(name, signal, secured, saved)| Network {
            name: name.into(),
            signal,
            secured,
            saved,
            auto_connect: saved,
        })
        .collect();
        let devices = [
            ("WH-1000XM4", Headphones, Some(80), true, true),
            ("Xiaomi 15", Phone, None, false, false),
            ("ThinkPad Keyboard", Keyboard, None, true, false),
            ("NAVI", Other, None, false, false),
        ]
        .into_iter()
        .map(|(name, kind, battery, paired, connected)| Device {
            name: name.into(),
            kind,
            battery,
            paired,
            trusted: paired,
            connected,
        })
        .collect();
        let notifications = [
            ("Alacritty", "系统构建完成", "02:40"),
            ("Bluetooth", "WH-1000XM4 已连接", "02:38"),
        ]
        .into_iter()
        .map(|(app, message, time)| Notification {
            app: app.into(),
            message: message.into(),
            time: time.into(),
        })
        .collect();
        Self(State {
            system: None,
            networks,
            wifi_on: true,
            connected: Some(0),
            bluetooth_on: true,
            devices,
            volume: 64,
            muted: false,
            mic_on: true,
            outputs: vec!["WH-1000XM4".into(), "内置扬声器".into()],
            output: 0,
            apps: vec![("Helium".into(), 64), ("Amberol".into(), 82)],
            brightness: 80,
            night: false,
            battery: Some(100),
            charging: false,
            mode: PowerMode::Balanced,
            notifications,
            quiet: false,
            track: Some(Track {
                name: "Duvet".into(),
                artist: "bôa".into(),
                position: 92,
                duration: 197,
                playing: true,
            }),
        })
    }
}

impl Backend for Mock {
    fn state(&self) -> &State {
        &self.0
    }
    fn send(&mut self, command: Command) -> Result<(), &'static str> {
        use Command::*;
        let s = &mut self.0;
        match command {
            Wifi => {
                s.wifi_on = !s.wifi_on;
                if !s.wifi_on {
                    s.connected = None;
                } else {
                    s.connected = s.networks.iter().position(|n| n.saved && n.auto_connect);
                }
            }
            Connect(i) if s.wifi_on => {
                let n = s.networks.get_mut(i).ok_or("网络不可用")?;
                n.saved = true;
                s.connected = Some(i);
            }
            Disconnect => s.connected = None,
            AutoConnect(i) => {
                let n = s.networks.get_mut(i).filter(|n| n.saved).ok_or("未保存")?;
                n.auto_connect = !n.auto_connect;
            }
            Forget(i) => {
                let n = s.networks.get_mut(i).ok_or("网络不可用")?;
                n.saved = false;
                n.auto_connect = false;
                if s.connected == Some(i) {
                    s.connected = None;
                }
            }
            Bluetooth => {
                s.bluetooth_on = !s.bluetooth_on;
                if !s.bluetooth_on {
                    for d in &mut s.devices {
                        d.connected = false;
                    }
                }
            }
            Pair(i) | Trust(i) | ToggleDevice(i) | Remove(i) if s.bluetooth_on => {
                let d = s.devices.get_mut(i).ok_or("设备不可用")?;
                match command {
                    Pair(_) => {
                        d.paired = true;
                        d.connected = true;
                    }
                    Trust(_) if d.paired => d.trusted = !d.trusted,
                    ToggleDevice(_) if d.paired => d.connected = !d.connected,
                    Remove(_) => {
                        d.paired = false;
                        d.trusted = false;
                        d.connected = false;
                    }
                    _ => return Err("需要配对"),
                }
            }
            Set(slider, value) => {
                let value = value.min(100);
                match slider {
                    Slider::Volume => {
                        s.volume = value;
                        s.muted = false;
                    }
                    Slider::Brightness => s.brightness = value,
                    Slider::App(i) => s.apps.get_mut(i).ok_or("应用已关闭")?.1 = value,
                }
            }
            Mute => s.muted = !s.muted,
            Mic => s.mic_on = !s.mic_on,
            SelectOutput(i) if i < s.outputs.len() => {
                if i == 0 && !s.devices.first().is_some_and(|d| d.connected) {
                    return Err("耳机未连接");
                }
                s.output = i;
            }
            Night => s.night = !s.night,
            Profile(mode) if s.battery.is_some() => s.mode = mode,
            Quiet => s.quiet = !s.quiet,
            Clear => s.notifications.clear(),
            Dismiss(i) if i < s.notifications.len() => {
                s.notifications.remove(i);
            }
            PlayPause | Skip(_) | Seek(_) => {
                let t = s.track.as_mut().ok_or("没有媒体会话")?;
                match command {
                    PlayPause => t.playing = !t.playing,
                    Seek(pct) => {
                        t.position = (u64::from(t.duration) * u64::from(pct.min(100)) / 100) as u32
                    }
                    Skip(delta) => change_track(t, delta),
                    _ => unreachable!(),
                }
            }
            Session(_) => return Ok(()),
            _ => return Err("当前不可用"),
        }
        if !s.devices.first().is_some_and(|d| d.connected) && s.output == 0 && s.outputs.len() > 1 {
            s.output = 1;
        }
        Ok(())
    }
    fn advance(&mut self, seconds: u32) {
        if let Some(t) = self.0.track.as_mut().filter(|t| t.playing) {
            let mut remaining = u64::from(t.position) + u64::from(seconds);
            if remaining >= u64::from(t.duration) {
                remaining -= u64::from(t.duration);
                change_track(t, 1);
                let cycle: u64 = TRACKS
                    .iter()
                    .map(|(_, duration)| u64::from(*duration))
                    .sum();
                remaining %= cycle;
                while remaining >= u64::from(t.duration) {
                    remaining -= u64::from(t.duration);
                    change_track(t, 1);
                }
            }
            t.position = remaining as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_loss_and_late_actions() {
        let mut m = Mock::default();
        m.send(Command::Bluetooth).unwrap();
        assert_eq!(m.state().output, 1);
        assert!(m.send(Command::ToggleDevice(0)).is_err());
        assert!(m.send(Command::SelectOutput(0)).is_err());
        m.send(Command::Wifi).unwrap();
        assert!(m.send(Command::Connect(0)).is_err());
        assert!(m.state().network().is_none());
        m.send(Command::Wifi).unwrap();
        assert_eq!(m.state().network().unwrap().signal, 82);
    }
}
