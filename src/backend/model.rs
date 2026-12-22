//! Normalized observations. Only the adapters know device paths, stream
//! indices and bus identities. A failed provider has no usable old targets.
use super::{Device, Network, Slider, Track};
use crate::config::Module;
use serde::Serialize;
use std::{path::PathBuf, sync::Arc, time::Instant};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Unsupported,
    Unavailable,
    #[default]
    Disabled,
    Loading,
    Ready,
    Error,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unsupported => "没有受支持的设备",
            Self::Unavailable => "服务暂不可用",
            Self::Disabled => "未启用",
            Self::Loading => "正在读取…",
            Self::Ready => "可用",
            Self::Error => "读取失败",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Feedback {
    #[default]
    Idle,
    Scanning,
    Connecting,
    Disconnecting,
    Applying,
    Success,
    Cancelled,
    Timeout,
    Denied,
    Failed,
    Stale,
    AgentRequired,
}

impl Feedback {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Scanning => "正在刷新…",
            Self::Connecting => "正在连接…",
            Self::Disconnecting => "正在断开…",
            Self::Applying => "正在应用…",
            Self::Success => "操作完成",
            Self::Cancelled => "已取消等待",
            Self::Timeout => "操作超时",
            Self::Denied => "权限不足",
            Self::Failed => "操作失败",
            Self::Stale => "设备已变化，请重新选择",
            Self::AgentRequired => "请使用系统认证代理",
        }
    }
    pub fn busy(self) -> bool {
        matches!(
            self,
            Self::Scanning | Self::Connecting | Self::Disconnecting | Self::Applying
        )
    }
    pub fn failed(self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::Denied | Self::Failed | Self::Stale | Self::AgentRequired
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Health {
    pub status: Status,
    pub feedback: Feedback,
    /// Opaque lifetime of the targets in a published snapshot.
    pub revision: u64,
}

impl Health {
    pub fn label(self) -> &'static str {
        if self.feedback.failed() || self.status == Status::Ready && self.feedback != Feedback::Idle
        {
            self.feedback.label()
        } else {
            self.status.label()
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Provider {
    Battery,
    Backlight,
    Audio,
    Network,
    Bluetooth,
    Media,
    Session,
    Notifications,
    Tray,
    Profiles,
}
impl Provider {
    pub const ALL: [Self; 10] = [
        Self::Battery,
        Self::Backlight,
        Self::Audio,
        Self::Network,
        Self::Bluetooth,
        Self::Media,
        Self::Session,
        Self::Notifications,
        Self::Tray,
        Self::Profiles,
    ];
    pub fn module(self) -> Module {
        match self {
            Self::Battery => Module::Battery,
            Self::Backlight => Module::Brightness,
            Self::Audio => Module::Audio,
            Self::Network => Module::Network,
            Self::Bluetooth => Module::Bluetooth,
            Self::Media => Module::Media,
            Self::Session => Module::Power,
            Self::Notifications => Module::Notifications,
            Self::Tray => Module::Tray,
            Self::Profiles => Module::PowerProfiles,
        }
    }
    pub fn of(module: Module) -> Option<Self> {
        match module {
            Module::Mic => Some(Self::Audio),
            Module::Lock => Some(Self::Session),
            _ => Self::ALL.into_iter().find(|p| p.module() == module),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charge {
    #[default]
    Unknown,
    Charging,
    Discharging,
    Empty,
    Full,
    PendingCharge,
    PendingDischarge,
}

impl Charge {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "状态未知",
            Self::Charging => "充电中",
            Self::Discharging => "使用电池",
            Self::Empty => "电量耗尽",
            Self::Full => "已充满",
            Self::PendingCharge => "等待充电",
            Self::PendingDischarge => "等待放电",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfilesSnapshot {
    pub active: Option<super::PowerMode>,
    pub modes: Vec<super::PowerMode>,
    pub degraded: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatterySnapshot {
    pub percent: Option<u8>,
    pub state: Charge,
    pub ac: Option<bool>,
    pub low: Option<bool>,
    pub seconds: Option<u64>,
    pub health: Option<u8>,
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BacklightSnapshot {
    pub current: u32,
    pub maximum: u32,
    pub actual: Option<u32>,
    pub writable: bool,
}
impl BacklightSnapshot {
    pub fn percent(&self) -> Option<u8> {
        let max = u64::from(self.maximum);
        let value = u64::from(self.actual.unwrap_or(self.current));
        (max > 0 && value <= max).then(|| ((value * 100 + max / 2) / max) as u8)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AudioSnapshot {
    pub volume: u8,
    pub muted: bool,
    pub mic_on: bool,
    pub mic_volume: u8,
    pub outputs: Vec<String>,
    pub output: Option<usize>,
    pub inputs: Vec<String>,
    pub input: Option<usize>,
    pub apps: Vec<(String, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkDetails {
    /// Only the current, unambiguous client connection may be deactivated.
    pub can_disconnect: bool,
    pub unavailable: Vec<usize>,
    pub addresses: Vec<String>,
    pub gateways: Vec<String>,
    pub dns: Vec<String>,
    /// Row numbers scoped to the current provider revision.
    pub editable: Vec<usize>,
    pub removable: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NetworkSnapshot {
    pub network_details: NetworkDetails,
    pub wifi_available: bool,
    pub wifi_on: bool,
    pub networks: Vec<Network>,
    pub connected: Option<usize>,
    pub online: bool,
    pub wired: bool,
    pub vpn: bool,
    pub connecting: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BluetoothDetails {
    pub can_set_trust: Vec<usize>,
    pub can_remove: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BluetoothSnapshot {
    pub details: BluetoothDetails,
    pub bluetooth_on: bool,
    pub devices: Vec<Device>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaSnapshot {
    pub track: Option<Track>,
    pub player: String,
    pub players: usize,
    pub album: String,
    pub(crate) art: Option<PathBuf>,
    pub can_toggle: bool,
    pub can_previous: bool,
    pub can_next: bool,
    pub can_seek: bool,
    pub anchor: Option<Instant>,
    pub position_us: u64,
    pub rate_milli: i32,
}

impl MediaSnapshot {
    pub fn position(&self, now: Instant) -> u32 {
        let Some(track) = &self.track else { return 0 };
        let micros = i128::from(self.position_us);
        let delta = self.anchor.filter(|_| track.playing).map_or(0, |from| {
            now.saturating_duration_since(from).as_micros() as i128 * i128::from(self.rate_milli)
                / 1000
        });
        let max = if track.duration == 0 {
            u32::MAX
        } else {
            track.duration
        };
        ((micros + delta) / 1_000_000).clamp(0, i128::from(max)) as u32
    }
}

/// Shared, bounded pixels. Identity is enough for damage and slot repair.
/// No metadata or file path reaches the renderer.
#[derive(Clone)]
pub struct Artwork(pub(crate) Arc<tiny_skia::Pixmap>);

impl std::fmt::Debug for Artwork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Artwork")
    }
}
impl PartialEq for Artwork {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for Artwork {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub active: bool,
    pub suspend: bool,
    pub hibernate: bool,
    pub reboot: bool,
    pub shutdown: bool,
}

impl SessionSnapshot {
    pub fn supports(self, action: super::SessionAction) -> bool {
        use super::SessionAction::*;
        self.active
            && match action {
                Lock | Logout => true,
                Sleep => self.suspend,
                Hibernate => self.hibernate,
                Reboot => self.reboot,
                Shutdown => self.shutdown,
            }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    pub time: String,
    pub active: bool,
    pub actions: Vec<String>,
    pub default_action: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationsSnapshot {
    pub items: Vec<Notice>,
    pub quiet: bool,
    pub popup: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayItem {
    /// Adapter-local identity. Survives title/icon updates and row reordering.
    pub token: u64,
    pub has_menu: bool,
    pub title: String,
    pub icon_name: String,
    pub icon: Option<Artwork>,
    pub attention: bool,
    pub is_menu: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayEntry {
    pub label: String,
    pub enabled: bool,
    pub submenu: bool,
    pub checked: Option<bool>,
    pub separator: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TraySnapshot {
    /// Changes on item replacement, reordering or removal, independently of
    /// the revision protecting the open menu's positional actions.
    pub items_revision: u64,
    pub items: Vec<TrayItem>,
    pub menu: Option<usize>,
    pub entries: Vec<TrayEntry>,
    pub can_back: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct System {
    pub bluetooth_details: BluetoothDetails,
    pub network_details: NetworkDetails,
    pub tray: TraySnapshot,
    pub notices: NotificationsSnapshot,
    pub session: SessionSnapshot,
    pub health: [Health; Provider::ALL.len()],
    pub read_only: bool,
    pub external_agents: bool,
    pub agent: Option<Provider>,
    pub battery: BatterySnapshot,
    pub profiles: ProfilesSnapshot,
    pub backlight: BacklightSnapshot,
    pub mic_volume: u8,
    pub inputs: Vec<String>,
    pub input: Option<usize>,
    pub wifi_available: bool,
    pub online: bool,
    pub wired: bool,
    pub vpn: bool,
    pub connecting: bool,
    pub media: MediaSnapshot,
    pub artwork: Option<Artwork>,
    pub(crate) preview: Option<(Slider, u8)>,
}

impl System {
    pub fn health(&self, provider: Provider) -> Health {
        self.health[provider as usize]
    }
}

/// Keep labels as plain single lines. Strip overrides that could visually
/// reorder trailing status or disguise confirmation text.
pub(crate) fn label(value: &str) -> String {
    value
        .chars()
        .take(512)
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn interpolation_handles_unknown_lengths_reverse_and_pause() {
        let now = Instant::now();
        let mut media = MediaSnapshot {
            track: Some(Track {
                name: String::new(),
                artist: String::new(),
                duration: 10,
                position: 3,
                playing: true,
            }),
            anchor: Some(now),
            position_us: 3_500_000,
            rate_milli: 1500,
            ..Default::default()
        };
        let end = now + Duration::from_secs(10);
        assert_eq!(media.position(now + Duration::from_secs(1)), 5);
        assert_eq!(media.position(end), 10);
        media.track.as_mut().unwrap().duration = 0;
        assert_eq!(media.position(end), 18);
        media.rate_milli = -1000;
        assert_eq!(media.position(end), 0);
        media.track.as_mut().unwrap().playing = false;
        assert_eq!(media.position(end), 3);
    }

    #[test]
    fn metadata_is_bounded_plain_text() {
        assert_eq!(label(" \u{202e}日\n本\0語🚃  "), "日本語🚃");
        assert_eq!(label(&"家".repeat(2000)).chars().count(), 512);
    }
}

/// Per-output layouts and visible pages are folded into one demand per provider.
/// None means detached. Some(true) requests a detailed panel snapshot.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Demand {
    /// Exact currently visible authentication surface. An automatic entry
    /// in the control center must never enable a credential agent.
    pub approval: Option<Provider>,
    pub services: crate::config::Services,
    pub notifications: crate::config::NotificationConfig,
    pub tray_limit: usize,
    pub modules: [Option<bool>; Provider::ALL.len()],
}

impl Demand {
    pub fn request(&mut self, module: Module, details: bool) {
        if let Some(provider) = Provider::of(module) {
            let item = &mut self.modules[provider as usize];
            *item = Some(details || *item == Some(true));
        }
    }
}
