//! Deterministic in-process device simulation. No bus, subprocess, network,
//! file transfer or power management calls may originate in this adapter.
use super::*;

use std::time::{Duration, Instant};

#[derive(Default)]
struct Pending {
    scan: Option<(Provider, Instant)>,
    form: Option<Form>,
    serial: u64,
    force_read_only: bool,
}

struct Form {
    token: u64,
    revision: u64,
    row: usize,
    // Only a length, never a credential.
    count: usize,
    invalid: bool,
}

pub struct Mock(pub State, Pending);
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
        let notices = [
            ("Alacritty", "系统构建完成", "02:40"),
            ("Bluetooth", "WH-1000XM4 已连接", "02:38"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (app, message, time))| Notice {
            generation: i,
            id: i as u32 + 1,
            app: app.into(),
            summary: message.into(),
            time: time.into(),
            active: true,
            ..Default::default()
        })
        .collect();
        let mut state = State {
            source: Source::Mock,
            external_agents: true,
            night: Some(false),
            wifi: NetworkSnapshot {
                primary: LinkType::Wifi,
                networks,
                wifi_available: true,
                wifi_on: true,
                online: true,
                connected: Some(0),
                ..Default::default()
            },
            bluetooth: BluetoothSnapshot {
                bluetooth_on: true,
                devices,
                ..Default::default()
            },
            audio: AudioSnapshot {
                volume: 64,
                muted: false,
                mic_on: true,
                mic_volume: 80,
                headphones: vec![0],
                outputs: vec!["WH-1000XM4".into(), "内置扬声器".into()],
                output: Some(0),
                inputs: vec!["内置麦克风".into()],
                input: Some(0),
                apps: vec![("Helium".into(), 64), ("Amberol".into(), 82)],
            },
            battery: BatterySnapshot {
                percent: Some(100),
                state: Charge::Full,
                ac: Some(false),
                count: 1,
                ..Default::default()
            },
            profiles: ProfilesSnapshot {
                active: Some(PowerMode::Balanced),
                modes: vec![
                    PowerMode::Saver,
                    PowerMode::Balanced,
                    PowerMode::Performance,
                ],
                degraded: false,
            },
            backlight: BacklightSnapshot {
                device: String::new(),
                current: 80,
                maximum: 100,
                actual: None,
                writable: true,
            },
            session: SessionSnapshot {
                active: true,
                suspend: true,
                hibernate: false,
                reboot: true,
                shutdown: true,
            },
            notices: NotificationsSnapshot {
                items: notices,
                ..Default::default()
            },
            media: MediaSnapshot {
                players: 1,
                stepped: true,
                rate_milli: 1000,
                can_toggle: true,
                can_previous: true,
                can_next: true,
                can_seek: true,
                track: Some(Track {
                    name: "Duvet".into(),
                    artist: "bôa".into(),
                    position: 92,
                    duration: 197,
                    playing: true,
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        for provider in Provider::ALL {
            let status = if provider == Provider::Tray {
                Status::Unsupported
            } else {
                Status::Ready
            };
            state.health[provider as usize] = Health {
                revision: 1,
                status,
                feedback: Feedback::Idle,
            };
        }
        let mut mock = Self(state, Pending::default());
        mock.refresh();
        mock
    }
}

impl Mock {
    pub fn new(force_read_only: bool) -> Self {
        let mut mock = Self::default();
        mock.1.force_read_only = force_read_only;
        mock.0.read_only = force_read_only;
        mock
    }

    fn refresh(&mut self) {
        let s = &mut self.0;
        let net = &mut s.wifi;
        net.online = net.connected.is_some();
        net.network_details = NetworkDetails::default();
        if net.online {
            net.network_details.addresses.push("192.0.2.42".into());
            net.network_details.gateways.push("192.0.2.1".into());
            net.network_details.dns.push("192.0.2.53".into());
            net.network_details.can_disconnect = true;
        }
        for (i, _) in net.networks.iter().enumerate().filter(|(_, n)| n.saved) {
            net.network_details.editable.push(i);
            if net.connected != Some(i) {
                net.network_details.removable.push(i);
            }
        }
        let bt = &mut s.bluetooth;
        bt.details = BluetoothDetails::default();
        for (i, device) in bt.devices.iter().enumerate() {
            if !device.paired {
                bt.details.can_pair_and_connect.push(i);
                continue;
            }
            bt.details.can_set_trust.push(i);
            if !device.connected {
                bt.details.can_remove.push(i);
            }
        }
        if !bt.devices.first().is_some_and(|d| d.connected) && s.audio.outputs.len() > 1 {
            s.audio.outputs.remove(0);
            s.audio.headphones.clear();
            s.audio.output = Some(0);
        } else if bt.devices.first().is_some_and(|d| d.connected) && s.audio.outputs.len() == 1 {
            s.audio.outputs.insert(0, bt.devices[0].name.clone());
            s.audio.headphones.push(0);
            s.audio.output = Some(1);
        }
    }

    /// Override observations without installing or connecting a service.
    pub fn report(&mut self, provider: Provider, status: Status, feedback: Feedback) {
        if provider == Provider::Network {
            self.1.form = None;
        }
        if self.1.scan.is_some_and(|(kind, _)| kind == provider) {
            self.1.scan = None;
        }
        let health = &mut self.0.health[provider as usize];
        health.revision = health.revision.wrapping_add(1);
        health.status = status;
        health.feedback = feedback;
    }
}

impl Backend for Mock {
    fn state(&self) -> &State {
        &self.0
    }
    fn demand(&mut self, demand: Demand) {
        self.0.read_only = self.1.force_read_only || demand.services.read_only;
        if self.0.read_only {
            self.revoke_approval();
        }
    }
    fn send(&mut self, command: Command) -> Result<(), &'static str> {
        use Command::*;
        let s = &mut self.0;
        let kind = provider(command);
        if s.read_only {
            return Err("只读模式");
        }
        if let Some(kind) = kind {
            let h = s.health(kind);
            if h.status != Status::Ready || (h.feedback.busy() && !matches!(command, Cancel(_))) {
                return Err("当前不可用");
            }
        }
        match command {
            Scan(m) if matches!(m, Module::Bluetooth | Module::Network) => {
                self.revoke_approval();
                let kind = Provider::of(m).unwrap();
                self.0.health[kind as usize].feedback = Feedback::Scanning;
                self.1.scan = Some((kind, Instant::now() + Duration::from_millis(850)));
                return Ok(());
            }
            Cancel(Module::Network | Module::Bluetooth) => {
                self.revoke_approval();
                return Ok(());
            }
            Wifi => {
                s.wifi.wifi_on = !s.wifi.wifi_on;
                if !s.wifi.wifi_on {
                    s.wifi.connected = None;
                } else {
                    s.wifi.connected = s
                        .wifi
                        .networks
                        .iter()
                        .position(|n| n.saved && n.auto_connect);
                }
            }
            Connect(i) | ConnectNew(i) if s.wifi.wifi_on => {
                let n = s.wifi.networks.get_mut(i).ok_or("网络不可用")?;
                if n.saved != matches!(command, Connect(_))
                    || s.wifi.network_details.unavailable.contains(&i)
                {
                    return Err("连接状态已变化");
                }
                if n.secured && !n.saved {
                    self.1.serial = self.1.serial.wrapping_add(1);
                    let h = &mut s.health[Provider::Network as usize];
                    h.feedback = Feedback::Connecting;
                    self.1.form = Some(Form {
                        token: self.1.serial,
                        revision: h.revision,
                        row: i,
                        count: 0,
                        invalid: false,
                    });
                    return Ok(());
                }
                n.saved = true;
                s.wifi.connected = Some(i);
            }
            Disconnect if s.network().is_some() => s.wifi.connected = None,
            AutoConnect(i) => {
                let n = s
                    .wifi
                    .networks
                    .get_mut(i)
                    .filter(|n| n.saved)
                    .ok_or("未保存")?;
                n.auto_connect = !n.auto_connect;
            }
            Forget(i) => {
                let n = s.wifi.networks.get_mut(i).ok_or("网络不可用")?;
                n.saved = false;
                n.auto_connect = false;
                if s.wifi.connected == Some(i) {
                    s.wifi.connected = None;
                }
            }
            Bluetooth => {
                s.bluetooth.bluetooth_on = !s.bluetooth.bluetooth_on;
                if !s.bluetooth.bluetooth_on {
                    for d in &mut s.bluetooth.devices {
                        d.connected = false;
                    }
                }
            }
            Pair(i) | PairAndConnect(i) | Trust(i) | SetDeviceConnected(i, _) | Remove(i)
                if s.bluetooth.bluetooth_on =>
            {
                let d = s.bluetooth.devices.get_mut(i).ok_or("设备不可用")?;
                match command {
                    Pair(_) | PairAndConnect(_) if !d.paired => {
                        d.paired = true;
                        d.connected = matches!(command, PairAndConnect(_));
                    }
                    Trust(_) if d.paired => d.trusted = !d.trusted,
                    SetDeviceConnected(_, on) if d.paired => d.connected = on,
                    Remove(_) => {
                        d.paired = false;
                        d.trusted = false;
                        d.connected = false;
                    }
                    _ => return Err("需要配对"),
                }
            }
            Set(slider, value) | Lower(slider, value) => match slider {
                Slider::Volume => {
                    s.audio.volume = value;
                    s.audio.muted = false;
                }
                Slider::Microphone => s.audio.mic_volume = value,
                Slider::Brightness => s.backlight.current = value.into(),
                Slider::App(i) => s.audio.apps.get_mut(i).ok_or("应用已关闭")?.1 = value,
            },
            Mute => s.audio.muted = !s.audio.muted,
            Mic => s.audio.mic_on = !s.audio.mic_on,
            SelectOutput(i) if i < s.audio.outputs.len() => {
                s.audio.output = Some(i);
            }
            SelectInput(i) if i < s.audio.inputs.len() => s.audio.input = Some(i),
            Night => s.night = s.night.map(|n| !n),
            Profile(mode) if s.profiles.modes.contains(&mode) => s.profiles.active = Some(mode),
            Quiet => s.notices.quiet = !s.notices.quiet,
            Clear => s.notices.items.clear(),
            Dismiss(token) => {
                s.notices.items.retain(|n| n.generation != token);
            }
            PlayPause | Skip(_) | Seek(_) => {
                let t = s.media.track.as_mut().ok_or("没有媒体会话")?;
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
        if let Some(kind) = kind {
            let h = &mut s.health[kind as usize];
            h.feedback = Feedback::Idle;
            if matches!(
                kind,
                Provider::Network | Provider::Bluetooth | Provider::Notifications
            ) {
                h.revision = h.revision.wrapping_add(1);
            }
        }
        self.refresh();
        Ok(())
    }

    fn approval(&self) -> Option<Approval<'_>> {
        let form = self.1.form.as_ref()?;
        let h = self.0.health(Provider::Network);
        if form.revision != h.revision || h.status != Status::Ready || self.0.read_only {
            return None;
        }
        Some(Approval {
            token: form.token,
            provider: Provider::Network,
            target: &self.0.wifi.networks.get(form.row)?.name,
            title: "模拟口令 · 请勿输入真实密码",
            detail: zeroize::Zeroizing::new("•".repeat(form.count)),
            editable: true,
            display_only: false,
            invalid: form.invalid,
        })
    }
    fn edit_approval(&mut self, token: u64, text: Option<&str>) {
        if let Some(form) = self.1.form.as_mut().filter(|f| f.token == token) {
            form.count = match text {
                Some(value) => (form.count + value.chars().take(64).count()).min(64),
                None => form.count.saturating_sub(1),
            };
            form.invalid = false;
        }
    }
    fn answer(&mut self, token: u64, accept: bool) {
        if self.approval().is_none_or(|a| a.token != token) {
            return;
        }
        let form = self.1.form.as_mut().unwrap();
        if accept && !(8..=63).contains(&form.count) {
            form.invalid = true;
            return;
        }
        let row = form.row;
        self.revoke_approval();
        if accept {
            self.0.wifi.networks[row].saved = true;
            self.0.wifi.connected = Some(row);
            let h = &mut self.0.health[Provider::Network as usize];
            h.revision = h.revision.wrapping_add(1);
            self.refresh();
        }
    }
    fn revoke_approval(&mut self) {
        if let Some((kind, _)) = self.1.scan.take() {
            self.0.health[kind as usize].feedback = Feedback::Idle;
        }
        if self.1.form.take().is_some() {
            self.0.health[Provider::Network as usize].feedback = Feedback::Idle;
        }
    }
    fn deadline(&self) -> Option<Instant> {
        self.1.scan.map(|(_, at)| at)
    }
    fn expire(&mut self, now: Instant) -> bool {
        if self.deadline().is_some_and(|at| at <= now) {
            self.revoke_approval();
            true
        } else {
            false
        }
    }
    fn advance(&mut self, seconds: u32) {
        if let Some(t) = self.0.media.track.as_mut().filter(|t| t.playing) {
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
        assert_eq!(m.state().audio.output, Some(0));
        assert_eq!(m.state().audio.outputs, ["内置扬声器"]);
        assert!(m.send(Command::SetDeviceConnected(0, true)).is_err());
        assert!(m.send(Command::SelectOutput(1)).is_err());
        m.send(Command::Wifi).unwrap();
        assert!(m.send(Command::Connect(0)).is_err());
        assert!(m.state().network().is_none());
        m.send(Command::Wifi).unwrap();
        assert_eq!(m.state().network().unwrap().signal, 82);
    }
}
