//! Normalized observations. Only the adapters know device paths, stream
//! indices and bus identities. A failed provider has no usable old targets.
use super::{Device, Network, Slider, Track};
use crate::config::Module;
use serde::Serialize;
use serde_json::{Value, json};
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
    Pairing,
    Connecting,
    Disconnecting,
    Applying,
    Success,
    Cancelled,
    Timeout,
    Denied,
    Failed,
    PairingFailed,
    PairingRejected,
    ServiceConnectionFailed,
    Stale,
    AgentRequired,
    // The bus is online, but no daemon currently owns the requested name.
    NoOwner,
}

impl Feedback {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Scanning => "正在刷新…",
            Self::Pairing => "正在配对…",
            Self::Connecting => "正在连接…",
            Self::Disconnecting => "正在断开…",
            Self::Applying => "正在应用…",
            Self::Success => "操作完成",
            Self::Cancelled => "已取消等待",
            Self::Timeout => "操作超时",
            Self::Denied => "权限不足",
            Self::Failed => "操作失败",
            Self::PairingFailed => "配对失败，请检查配对模式",
            Self::PairingRejected => "配对被拒绝",
            Self::ServiceConnectionFailed => "已配对 · 服务连接失败",
            Self::Stale => "设备已变化，请重新选择",
            Self::AgentRequired => "请使用系统认证代理",
            Self::NoOwner => "系统服务未启动或未安装",
        }
    }
    pub fn busy(self) -> bool {
        matches!(
            self,
            Self::Scanning
                | Self::Pairing
                | Self::Connecting
                | Self::Disconnecting
                | Self::Applying
        )
    }
    pub fn failed(self) -> bool {
        matches!(
            self,
            Self::Timeout
                | Self::Denied
                | Self::Failed
                | Self::PairingFailed
                | Self::PairingRejected
                | Self::ServiceConnectionFailed
                | Self::Stale
                | Self::AgentRequired
                | Self::NoOwner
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
    /// Local-only name of the selected system backlight, never an output ID.
    pub device: String,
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
pub struct AudioSnapshot {
    pub volume: u8,
    pub muted: bool,
    pub mic_on: bool,
    pub mic_volume: u8,
    pub outputs: Vec<String>,
    pub headphones: Vec<usize>,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkType {
    #[default]
    Unknown,
    Offline,
    Ethernet,
    Wifi,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Connectivity {
    #[default]
    Unknown,
    None,
    Portal,
    Limited,
    Full,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkInfo {
    pub name: String,
    pub interface: String,
    pub mbps: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkSnapshot {
    pub primary: LinkType,
    pub connectivity: Connectivity,
    pub link: Option<LinkInfo>,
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
    /// A transport exists without a confirmed, paired service connection.
    /// These rows must not be shown as ready or offered for bond removal.
    pub link_only: Vec<usize>,
    pub can_pair_and_connect: Vec<usize>,
    pub can_set_trust: Vec<usize>,
    pub can_remove: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BluetoothSnapshot {
    pub details: BluetoothDetails,
    pub bluetooth_on: bool,
    pub devices: Vec<Device>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaEmpty {
    NoPlayer,
    Idle,
    Exited,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaSnapshot {
    pub track: Option<Track>,
    pub pinned: bool,
    pub empty: Option<MediaEmpty>,
    pub player: String,
    pub players: usize,
    pub album: String,
    pub(crate) art: Option<PathBuf>,
    pub can_toggle: bool,
    pub can_previous: bool,
    pub can_next: bool,
    pub can_seek: bool,
    /// A deterministic time source advances on explicit ticks, without a wall-clock anchor.
    pub stepped: bool,
    pub anchor: Option<Instant>,
    pub position_us: u64,
    pub rate_milli: i32,
}

impl MediaSnapshot {
    pub fn has_position(&self) -> bool {
        self.stepped || self.anchor.is_some()
    }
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
pub struct Artwork(pub(crate) Arc<Pixels>);

// Put the wipe on the shared allocation, not on the handles. A thumbnail can
// simultaneously belong to the capture worker, UI and Wayland display list.
#[derive(PartialEq)]
pub(crate) struct Pixels {
    image: tiny_skia::Pixmap,
    private: bool,
}
impl std::ops::Deref for Pixels {
    type Target = tiny_skia::Pixmap;
    fn deref(&self) -> &Self::Target {
        &self.image
    }
}
impl Drop for Pixels {
    fn drop(&mut self) {
        if self.private {
            use zeroize::Zeroize;
            self.image.data_mut().zeroize();
        }
    }
}
impl Artwork {
    pub(crate) fn new(image: tiny_skia::Pixmap) -> Self {
        Self(Arc::new(Pixels {
            image,
            private: false,
        }))
    }
    pub(crate) fn private(image: tiny_skia::Pixmap) -> Self {
        Self(Arc::new(Pixels {
            image,
            private: true,
        }))
    }
    pub(crate) fn pixels(&self) -> &tiny_skia::Pixmap {
        &self.0
    }
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeUrgency {
    Low,
    #[default]
    Normal,
    Critical,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    pub generation: usize,
    pub icon_name: String,
    pub action_icons: Vec<String>,
    pub art: Option<Artwork>,
    pub action_art: Vec<Option<Artwork>>,
    pub progress: Option<u8>,
    pub urgency: NoticeUrgency,
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    pub time: String,
    pub active: bool,
    pub actions: Vec<String>,
    pub default_action: bool,
    pub can_open_app: bool,
}

impl Notice {
    pub fn headline(&self) -> &str {
        if self.summary.is_empty() {
            &self.body
        } else {
            &self.summary
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationsSnapshot {
    pub items: Vec<Notice>,
    pub unread: usize,
    pub quiet: bool,
    pub popups: Vec<u32>,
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

/// Device data and capability flags are independent of the adapter driving it.
/// Mock and Native both publish these same snapshots and use the same UI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub source: Source,
    pub health: [Health; Provider::ALL.len()],
    pub read_only: bool,
    pub external_agents: bool,
    pub agent: Option<Provider>,
    pub audio: AudioSnapshot,
    pub wifi: NetworkSnapshot,
    pub bluetooth: BluetoothSnapshot,
    pub battery: BatterySnapshot,
    pub profiles: ProfilesSnapshot,
    pub backlight: BacklightSnapshot,
    pub media: MediaSnapshot,
    pub notices: NotificationsSnapshot,
    pub tray: TraySnapshot,
    pub session: SessionSnapshot,
    pub night: Option<bool>,
    pub artwork: Option<Artwork>,
    pub(crate) preview: Option<(Slider, u8)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Native,
    Mock,
}

impl State {
    pub fn unobserved(read_only: bool) -> Self {
        Self {
            read_only,
            ..Self::default()
        }
    }
    pub fn is_mock(&self) -> bool {
        self.source == Source::Mock
    }
    pub(super) fn mode(&self) -> &'static str {
        match self.source {
            Source::Mock => "mock",
            Source::Native if self.read_only => "readOnly",
            Source::Native => "native",
        }
    }
    pub fn health(&self, provider: Provider) -> Health {
        self.health[provider as usize]
    }
    pub fn ready(&self, module: Module) -> bool {
        Provider::of(module).is_none_or(|p| self.health(p).status == Status::Ready)
    }
    pub fn read_only(&self) -> bool {
        self.read_only
    }
    /// Filter entry points only. Keep subscriptions independent of visibility
    /// so that a USB adapter or a restarted service can reveal its controls.
    pub(crate) fn hidden_hardware(&self) -> impl Iterator<Item = Module> + '_ {
        use Module::*;
        [Battery, Brightness, Bluetooth, Mic, PowerProfiles]
            .into_iter()
            .filter(|&module| {
                if module == Mic {
                    return self.ready(module) && self.audio.inputs.is_empty();
                }
                let health = self.health(Provider::of(module).unwrap());
                health.status == Status::Unsupported || health.feedback == Feedback::NoOwner
            })
    }

    pub(crate) fn media_status(&self) -> &'static str {
        let health = self.health(Provider::Media);
        match (health.status, self.media.empty) {
            (Status::Unavailable, Some(MediaEmpty::NoPlayer)) => "暂无媒体播放器",
            (Status::Unavailable, Some(MediaEmpty::Exited)) => "播放器已退出",
            (Status::Unavailable, Some(MediaEmpty::Idle)) => "暂无播放内容",
            (Status::Ready, _) if self.media.track.is_none() => "暂无播放内容",
            (Status::Unavailable, None) => "媒体服务暂不可用",
            _ => health.label(),
        }
    }
    pub fn has_output(&self) -> bool {
        self.ready(Module::Audio)
            && self
                .audio
                .output
                .is_some_and(|i| i < self.audio.outputs.len())
    }
    pub fn has_input(&self) -> bool {
        self.ready(Module::Mic)
            && self
                .audio
                .input
                .is_some_and(|i| i < self.audio.inputs.len())
    }
    pub fn network(&self) -> Option<&Network> {
        self.wifi
            .connected
            .and_then(|i| self.wifi.networks.get(i))
            .filter(|_| self.wifi.wifi_on && self.ready(Module::Network))
    }
    pub fn level(&self, slider: Slider) -> Option<u8> {
        if let Some((pending, value)) = self.preview
            && slider == pending
        {
            return Some(value);
        }
        match slider {
            Slider::Microphone => self.has_input().then_some(self.audio.mic_volume),
            Slider::Volume => self.has_output().then_some(self.audio.volume),
            Slider::Brightness if self.ready(Module::Brightness) => self.backlight.percent(),
            Slider::App(i) if self.ready(Module::Audio) => self.audio.apps.get(i).map(|a| a.1),
            _ => None,
        }
    }
    pub(super) fn describe(&self, result: &mut Value) {
        let s = self;
        // Explicit whitelist. Diagnostics must never serialize a snapshot, a
        // target, untrusted text or a raw service error.
        for kind in Provider::ALL {
            let mut fields = match kind {
                Provider::Profiles => json!({
                    "count":s.profiles.modes.len(), "active":s.profiles.active.map(super::PowerMode::id),
                    "degraded":s.profiles.degraded,
                }),
                Provider::Battery => json!({
                    "count":s.battery.count, "percent":s.battery.percent, "charging":s.battery.state == Charge::Charging,
                    "ac":s.battery.ac, "health":s.battery.health, "seconds":s.battery.seconds,
                }),
                Provider::Backlight => json!({
                    "percent":s.backlight.percent(), "current":s.backlight.current,
                    "maximum":s.backlight.maximum,"actual":s.backlight.actual,
                    "writable":s.backlight.writable && !s.read_only,
                }),
                Provider::Audio => json!({
                    "outputs":s.audio.outputs.len(), "inputs":s.audio.inputs.len(), "apps":s.audio.apps.len(),
                    "volume":s.has_output().then_some(s.audio.volume), "muted":s.has_output().then_some(s.audio.muted),
                    "micOn":s.has_input().then_some(s.audio.mic_on), "micVolume":s.has_input().then_some(s.audio.mic_volume),
                }),
                Provider::Network => json!({
                    "primary":s.wifi.primary, "connectivity":s.wifi.connectivity,
                    "count":s.wifi.networks.len(), "powered":s.wifi.wifi_on, "available":s.wifi.wifi_available,
                    "connected":s.network().is_some(), "online":s.wifi.online, "wired":s.wifi.wired,
                    "canDisconnect":s.wifi.network_details.can_disconnect && !s.read_only,
                    "unavailableRows":s.wifi.network_details.unavailable.len(),
                    "vpn":s.wifi.vpn, "saved":s.wifi.networks.iter().filter(|n| n.saved).count(),
                    "addresses":s.wifi.network_details.addresses.len(),"gateways":s.wifi.network_details.gateways.len(),
                    "dns":s.wifi.network_details.dns.len(),"editable":s.wifi.network_details.editable.len(),
                    "removable":s.wifi.network_details.removable.len(),
                    "autoConnect":s.wifi.networks.iter().filter(|n|n.saved && n.auto_connect).count(),
                }),
                Provider::Bluetooth => json!({
                    "count":s.bluetooth.devices.len(), "powered":s.bluetooth.bluetooth_on,
                    "connected":s.bluetooth.devices.iter().any(|d| d.connected),
                    "paired":s.bluetooth.devices.iter().filter(|d| d.paired).count(),
                }),
                Provider::Tray => json!({"count":s.tray.items.len(), "menu":s.tray.menu.is_some(),
                    "entries":s.tray.entries.len(), "canBack":s.tray.can_back,
                    "icons":s.tray.items.iter().filter(|item|item.icon.is_some()).count(),
                    "attention":s.tray.items.iter().filter(|item|item.attention).count(),
                }),
                Provider::Notifications => json!({
                    "count":s.notices.items.len(),"quiet":s.notices.quiet,"unread":s.notices.unread,
                    "active":s.notices.items.iter().filter(|n|n.active).count(),
                    "popup":!s.notices.popups.is_empty(),
                }),
                Provider::Session => json!({
                    "active":s.session.active,"suspend":s.session.suspend,
                    "hibernate":s.session.hibernate,"reboot":s.session.reboot,"shutdown":s.session.shutdown,
                }),
                Provider::Media => json!({
                    "count":s.media.players, "pinned":s.media.pinned, "hasTrack":s.media.track.is_some(), "canSeek":s.media.can_seek,
                    "hasArt":s.artwork.is_some(), "playing":s.media.track.as_ref().is_some_and(|t| t.playing),
                }),
            };
            let health = s.health(kind);
            fields["status"] = json!(health.status);
            fields["feedback"] = json!(health.feedback);
            result[kind.module().topic()] = fields;
        }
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
    pub reading_notifications: bool,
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
