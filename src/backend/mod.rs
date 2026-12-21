pub mod compositor;
mod mock;
mod model;
mod native;
mod shortcut;
pub use native::{Approval, Native};
pub use shortcut::Shortcut;

use crate::config::Module;
pub use mock::Mock;
pub use model::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub name: String,
    pub signal: u8,
    pub secured: bool,
    pub saved: bool,
    pub auto_connect: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Headphones,
    Speaker,
    Phone,
    Keyboard,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub kind: DeviceKind,
    pub battery: Option<u8>,
    pub paired: bool,
    pub trusted: bool,
    pub connected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Volume,
    Brightness,
    App(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMode {
    Saver,
    Balanced,
    Performance,
}
impl PowerMode {
    pub fn id(self) -> &'static str {
        match self {
            Self::Saver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Saver => "节能",
            Self::Balanced => "平衡",
            Self::Performance => "性能",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionAction {
    Lock,
    Sleep,
    Hibernate,
    Logout,
    Reboot,
    Shutdown,
}
impl SessionAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lock => "锁定",
            Self::Sleep => "睡眠",
            Self::Hibernate => "休眠",
            Self::Logout => "注销",
            Self::Reboot => "重启",
            Self::Shutdown => "关机",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub app: String,
    pub message: String,
    pub time: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub name: String,
    pub artist: String,
    pub position: u32,
    pub duration: u32,
    pub playing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// Only the deterministic provider has no system observations.
    pub system: Option<Box<System>>,
    pub wifi_on: bool,
    pub networks: Vec<Network>,
    pub connected: Option<usize>,
    pub bluetooth_on: bool,
    pub devices: Vec<Device>,
    pub volume: u8,
    pub muted: bool,
    pub mic_on: bool,
    pub outputs: Vec<String>,
    pub output: usize,
    pub apps: Vec<(String, u8)>,
    pub brightness: u8,
    pub night: bool,
    pub battery: Option<u8>,
    pub charging: bool,
    pub mode: PowerMode,
    pub notifications: Vec<Notification>,
    pub quiet: bool,
    pub track: Option<Track>,
}
impl State {
    /// Begin with no reported observations or usable command targets.
    /// Only Ready data can supply device values to a view.
    pub fn unobserved(read_only: bool) -> Self {
        Self {
            system: Some(Box::new(System {
                read_only,
                ..Default::default()
            })),
            wifi_on: false,
            networks: vec![],
            connected: None,
            bluetooth_on: false,
            devices: vec![],
            volume: 0,
            muted: false,
            mic_on: false,
            outputs: vec![],
            output: usize::MAX,
            apps: vec![],
            brightness: 0,
            night: false,
            battery: None,
            charging: false,
            mode: PowerMode::Balanced,
            notifications: vec![],
            quiet: false,
            track: None,
        }
    }
    pub fn is_mock(&self) -> bool {
        self.system.is_none()
    }
    pub fn ready(&self, module: Module) -> bool {
        self.system.as_ref().is_none_or(|sys| {
            Provider::of(module).is_none_or(|provider| sys.health(provider).status == Status::Ready)
        })
    }
    pub fn read_only(&self) -> bool {
        self.system.as_ref().is_some_and(|s| s.read_only)
    }
    pub fn has_output(&self) -> bool {
        self.ready(Module::Audio) && self.outputs.get(self.output).is_some()
    }
    pub fn has_input(&self) -> bool {
        self.system
            .as_ref()
            .is_none_or(|s| s.input.is_some_and(|i| i < s.inputs.len()))
    }
    pub fn network(&self) -> Option<&Network> {
        self.connected
            .and_then(|i| self.networks.get(i))
            .filter(|_| self.wifi_on)
    }
    pub fn level(&self, slider: Slider) -> Option<u8> {
        if let Some((pending, value)) = self.system.as_ref().and_then(|s| s.preview)
            && slider == pending
        {
            return Some(value);
        }
        match slider {
            Slider::Volume => self.has_output().then_some(self.volume),
            Slider::Brightness => self.ready(Module::Brightness).then_some(self.brightness),
            Slider::App(i) => self.apps.get(i).map(|a| a.1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Wifi,
    Connect(usize),
    Disconnect,
    AutoConnect(usize),
    Forget(usize),
    Bluetooth,
    Pair(usize),
    Trust(usize),
    ToggleDevice(usize),
    Remove(usize),
    Set(Slider, u8),
    Mute,
    Mic,
    SelectOutput(usize),
    SelectInput(usize),
    CyclePlayer,
    Scan(Module),
    Cancel(Module),
    ConnectNew(usize),
    Night,
    Profile(PowerMode),
    Quiet,
    Clear,
    Dismiss(usize),
    InvokeNotice(usize, Option<usize>),
    TrayActivate(usize),
    TraySecondary(usize),
    TrayMenu(usize),
    TrayScroll(usize, i32),
    TraySelect(usize),
    TrayBack,
    TrayClose,
    PlayPause,
    Skip(i32),
    Seek(u8),
    Session(SessionAction),
}

pub trait Backend {
    fn state(&self) -> &State;
    fn send(&mut self, command: Command) -> Result<(), &'static str>;
    /// A native adapter may complete asynchronously. Keep the consumer
    /// alive until it returns the corresponding ticket, even without a Bar.
    fn shortcut(&mut self, key: Shortcut, limit: u8) -> Result<Option<u64>, &'static str> {
        if let Some(command) = key.command(self.state(), limit)? {
            self.send(command)?;
        }
        Ok(None)
    }
    fn result(&self, _provider: Provider, _ticket: u64) -> Option<Feedback> {
        None
    }
    fn demand(&mut self, _demand: Demand) {}
    fn approval(&self) -> Option<Approval<'_>> {
        None
    }
    fn edit_approval(&mut self, _token: u64, _text: Option<&str>) {}
    fn revoke_approval(&mut self) {}
    fn answer(&mut self, _token: u64, _accept: bool) {}
    fn drain(&mut self) -> bool {
        false
    }
    fn deadline(&self) -> Option<std::time::Instant> {
        None
    }
    fn expire(&mut self, _now: std::time::Instant) -> bool {
        false
    }
    fn diagnostics(&self) -> serde_json::Value {
        serde_json::json!({"mode":"mock", "subscriptions":0, "matches":0, "connections":0, "calls":0, "reconnects":0})
    }
    /// Update progress only while a subscriber needs it.
    fn advance(&mut self, seconds: u32);
}
