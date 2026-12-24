use crate::config::Module;
pub mod compositor;
mod mock;
mod model;
mod native;
mod shortcut;
pub use native::Native;
pub use shortcut::Shortcut;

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
    Microphone,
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
pub struct Track {
    pub name: String,
    pub artist: String,
    pub position: u32,
    pub duration: u32,
    pub playing: bool,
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
    PairAndConnect(usize),
    Trust(usize),
    SetDeviceConnected(usize, bool),
    Remove(usize),
    Set(Slider, u8),
    // Only for a relative reduction from an externally amplified level.
    Lower(Slider, u8),
    Mute,
    Mic,
    SelectOutput(usize),
    SelectInput(usize),
    CyclePlayer,
    AutoPlayer,
    Scan(Module),
    Cancel(Module),
    ConnectNew(usize),
    Night,
    Profile(PowerMode),
    Quiet,
    Clear,
    Dismiss(usize),
    InvokeNotice(usize, Option<usize>),
    OpenNoticeApp(usize),
    TrayActivate(u64),
    TraySecondary(u64),
    TrayMenu(u64),
    TrayScroll(u64, i32),
    TraySelect(usize),
    TrayBack,
    TrayClose,
    PlayPause,
    Skip(i32),
    Seek(u8),
    Session(SessionAction),
}

pub(crate) fn provider(command: Command) -> Option<Provider> {
    use Command::*;
    match command {
        Lower(..)
        | Mute
        | Mic
        | SelectOutput(_)
        | SelectInput(_)
        | Set(Slider::Volume | Slider::Microphone | Slider::App(_), _) => Some(Provider::Audio),
        Session(_) => Some(Provider::Session),
        Profile(_) => Some(Provider::Profiles),
        TrayActivate(_)
        | TraySecondary(_)
        | TrayMenu(_)
        | TrayScroll(_, _)
        | TraySelect(_)
        | TrayBack
        | TrayClose => Some(Provider::Tray),
        Quiet | Clear | Dismiss(_) | InvokeNotice(_, _) | OpenNoticeApp(_) => {
            Some(Provider::Notifications)
        }
        Set(Slider::Brightness, _) => Some(Provider::Backlight),
        PlayPause | Skip(_) | Seek(_) | CyclePlayer | AutoPlayer => Some(Provider::Media),
        Wifi
        | Connect(_)
        | ConnectNew(_)
        | Disconnect
        | AutoConnect(_)
        | Forget(_)
        | Scan(Module::Network)
        | Cancel(Module::Network) => Some(Provider::Network),
        Bluetooth
        | Pair(_)
        | PairAndConnect(_)
        | SetDeviceConnected(..)
        | Trust(_)
        | Remove(_)
        | Scan(Module::Bluetooth)
        | Cancel(Module::Bluetooth) => Some(Provider::Bluetooth),
        _ => None,
    }
}

/// No Clone, Debug or Serialize. Even the editable view only reports a mask.
/// Pairing numbers are received for the sole purpose of showing them locally.
pub struct Approval<'a> {
    pub token: u64,
    pub provider: Provider,
    pub target: &'a str,
    pub title: &'static str,
    pub detail: zeroize::Zeroizing<String>,
    pub editable: bool,
    pub display_only: bool,
    pub invalid: bool,
}

pub trait Backend {
    fn state(&self) -> &State;
    fn send(&mut self, command: Command) -> Result<(), &'static str>;
    fn invoke_notice(&mut self, cmd: Command, _token: Option<String>) -> Result<u64, &'static str> {
        self.send(cmd)?;
        Ok(0)
    }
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
        let mut result = serde_json::json!({"mode":self.state().mode(), "subscriptions":0, "matches":0, "connections":0, "calls":0, "reconnects":0});
        self.state().describe(&mut result);
        result
    }
    /// Update progress only while a subscriber needs it.
    fn advance(&mut self, seconds: u32);
}
