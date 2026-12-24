//! Configuration is immutable between successful reloads. Runtime device state
//! and visibility on a particular output never change the module registry.
pub mod authentication;
mod clock;
mod commands;
pub use commands::{command, defaults};
mod declarative;
pub use declarative::Resolved;
mod display;
pub(crate) use display::decode_wallpaper;
pub use display::{
    OsdConfig, OsdOverride, Position, WallpaperConfig, WallpaperMode, WallpaperOverride,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

pub(crate) const CONFIG_LIMIT: usize = 1024 * 1024;

/// Accept symlinks to Nix store files. Do not block on a FIFO or trust the
/// initial length if a regular file grows during the read.
fn read_limited(path: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > limit as u64 {
        return Err(std::io::Error::other(format!(
            "expected a regular file up to {limit} bytes"
        )));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(std::io::Error::other("file grew beyond size limit"));
    }
    Ok(bytes)
}

fn missing(path: &Path) -> bool {
    matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

pub(crate) fn local_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    read_limited(path, limit).map_err(|e| format!("{}: {e}", path.display()))
}

// Serde errors can reproduce both the source line and the entire offending
// value. Only retain source coordinates, a simple field name and fixed hints.
fn parse_error(source: &str, err: toml::de::Error) -> String {
    let start = err.span().map_or(0, |s| s.start);
    let before = source.get(..start).unwrap_or_default();
    let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
    let offset = before.rfind('\n').map_or(0, |i| i + 1);
    let col = before[offset..].chars().count() + 1;
    let mut error = format!("TOML parse error at line {line}, column {col}");
    if let Some((key, _)) = source[offset..]
        .lines()
        .next()
        .and_then(|s| s.split_once('='))
    {
        let key = key.trim();
        if !key.is_empty()
            && key.len() <= 64
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        {
            error.push_str(&format!(" ({key})"));
        }
    }
    let message = err.message();
    let hint = if message.starts_with("theme.")
        || message.starts_with("unknown theme.preset")
        || message == "expected #RRGGBB"
    {
        // Our own RawTheme/Color validators never embed input values.
        message
    } else if message.starts_with("unknown field") {
        "unknown field"
    } else if message.starts_with("invalid type") {
        "invalid type"
    } else if message.starts_with("unknown variant") {
        "unknown option"
    } else {
        "invalid syntax or value"
    };
    format!("{error}: {hint}")
}

// Ownership and geometry are independent. A module may have several
// consumers even when its icon is absent from every output.
#[derive(Default)]
pub(crate) struct ModuleInfo {
    pub panel: bool,
    pub opt_in: bool,
    pub background: bool,
    pub bar_data: bool,
    pub observable: bool,
}

macro_rules! modules {
    ($( $name:ident => $key:literal, $label:literal $(, $flag:ident)*; )+) => {
        #[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Ord, PartialOrd)]
        pub enum Module {
            $(#[serde(rename = $key)] $name),+
        }

        impl Module {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => $key),+ }
            }
            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label),+ }
            }
            pub fn parse(id: &str) -> Option<Self> {
                match id { $($key => Some(Self::$name)),+, _ => None }
            }
            pub(crate) fn info(self)->ModuleInfo {
                match self { $(Self::$name => ModuleInfo { $($flag:true,)* ..Default::default() }),+ }
            }
        }
    }
}

modules! {
    Launcher => "launcher", "启动器", panel;
    Workspaces => "workspaces", "工作区";
    Title => "window-title", "窗口标题";
    Clock => "clock", "信息中心", panel;
    Bluetooth => "bluetooth", "Bluetooth", panel, bar_data, observable;
    Network => "network", "Wi-Fi", panel, bar_data, observable;
    Audio => "audio", "音量", panel, bar_data, observable;
    Brightness => "brightness", "亮度", panel, bar_data, observable;
    Battery => "battery", "电池", panel, bar_data, observable;
    Controls => "control-center", "控制中心", panel;
    Power => "power", "电源", panel, observable;
    Mic => "microphone", "麦克风", panel, bar_data, observable;
    Night => "night-light", "夜间色温";
    Display => "display", "显示";
    Keyboard => "keyboard", "键盘";
    Lock => "lock", "锁定", panel;
    Nearby => "nearby", "附近分享", panel;
    Calendar => "calendar", "日历", panel;
    Media => "media", "媒体", panel, observable;
    Notifications => "notifications", "通知", panel, opt_in, background, observable;
    Clipboard => "clipboard", "剪贴板", panel, opt_in;
    Tray => "tray", "系统托盘", panel, opt_in, background, observable;
    Osd => "osd", "屏幕提示", opt_in;
    Wallpaper => "wallpaper", "壁纸", opt_in;
    PowerProfiles => "power-profiles", "电源模式", panel, opt_in, observable;
}

use Module::*;

impl Module {
    pub const RIGHT: &'static [Self] = &[
        Bluetooth, Network, Audio, Brightness, Battery, Controls, Power,
    ];
    pub(crate) const PERCENTAGES: [Self; 4] = [Network, Audio, Brightness, Battery];
    pub const COLLECT: &'static [Self] = &[
        Bluetooth, Network, Audio, Brightness, Battery, Power, Nearby, Mic, Night, Display,
        Keyboard, Lock, Tray, Clipboard,
    ];
    pub(crate) fn topic(self) -> &'static str {
        if self == Power { "session" } else { self.id() }
    }
    pub fn collectable(self) -> bool {
        Self::COLLECT.contains(&self)
    }
    pub fn panel(self) -> bool {
        self.info().panel
    }
    const PANEL_ALIASES: &[(&str, Self)] = &[("session", Power), ("hub", Clock)];
    pub fn panel_names() -> impl Iterator<Item = &'static str> {
        Self::ALL
            .iter()
            .copied()
            .filter(|m| m.panel())
            .map(Self::id)
            .chain(Self::PANEL_ALIASES.iter().map(|&(name, _)| name))
    }
    pub fn from_panel(id: &str) -> Option<Self> {
        Self::parse(id).filter(|m| m.panel()).or_else(|| {
            Self::PANEL_ALIASES
                .iter()
                .find_map(|&(name, target)| (id == name).then_some(target))
        })
    }
}

mod theme;
pub use theme::{Color, Theme};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Bar {
    pub enable: bool,
    pub height: u32,
    pub left: Vec<Module>,
    pub center: Vec<Module>,
    pub right: Vec<Module>,
    /// Hide only the percentage. Keep the entry and its full tooltip.
    #[serde(rename = "iconOnly")]
    pub icon_only: Vec<Module>,
}
impl Default for Bar {
    fn default() -> Self {
        Self {
            enable: true,
            height: 26,
            left: vec![Launcher, Workspaces, Title],
            center: vec![Clock],
            right: Module::RIGHT.to_vec(),
            icon_only: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    pub osd: Option<OsdOverride>,
    pub wallpaper: Option<WallpaperOverride>,
    pub enable: Option<bool>,
    pub height: Option<u32>,
    pub left: Option<Vec<Module>>,
    pub right: Option<Vec<Module>>,
    pub center: Option<Vec<Module>>,
    #[serde(rename = "iconOnly")]
    pub icon_only: Option<Vec<Module>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ControlCenter {
    pub auto_collect: bool,
    pub pinned: Vec<Module>,
    pub exclude: Vec<Module>,
    /// Priority for hidden actions. Omitted IDs follow in registry order.
    pub order: Vec<Module>,
}
impl Default for ControlCenter {
    fn default() -> Self {
        Self {
            auto_collect: true,
            pinned: vec![Mic, Night, Display, Keyboard, Lock],
            exclude: Vec::new(),
            order: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Extension {
    pub enable: bool,
    pub snapshot: Option<PathBuf>,
    #[serde(skip)]
    pub(crate) initial: Vec<u8>,
}
impl Extension {
    pub(crate) fn read_snapshot(&mut self, path: &Path) -> Result<(), String> {
        let bytes = local_bytes(path, ses_components::MAX_FRAME)?;
        let mut check = ses_components::Session::new("nearby");
        check
            .receive(check.generation(), &bytes)
            .map_err(|_| format!("invalid nearby snapshot in {}", path.display()))?;
        self.initial = bytes;
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Extensions {
    pub nearby: Extension,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Services {
    pub read_only: bool,
    pub external_agents: bool,
    pub network_agent: bool,
    pub bluetooth_agent: bool,
    pub volume_limit: u8,
}

impl Default for Services {
    fn default() -> Self {
        Self {
            read_only: false,
            external_agents: false,
            network_agent: false,
            bluetooth_agent: false,
            volume_limit: 100,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct TrayConfig {
    pub max_items: usize,
}
impl Default for TrayConfig {
    fn default() -> Self {
        Self { max_items: 64 }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct NotificationConfig {
    pub max_visible: usize,
    #[serde(skip)]
    pub hovered: Option<usize>,
    #[serde(skip)]
    pub slots: Option<usize>,
    pub history_limit: usize,
    pub timeout_ms: u32,
    pub quiet: bool,
    pub popups: bool,
}
impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            max_visible: 3,
            hovered: None,
            slots: None,
            history_limit: 50,
            timeout_ms: 5000,
            quiet: false,
            popups: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Adapter {
    #[default]
    Auto,
    Niri,
    Wayland,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct CompositorConfig {
    pub adapter: Adapter,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Config {
    #[serde(skip)]
    pub resolved: Box<Resolved>,
    pub compositor: CompositorConfig,
    pub osd: OsdConfig,
    pub wallpaper: WallpaperConfig,
    pub launcher: crate::launcher::Settings,
    pub clipboard: crate::clipboard::Settings,
    pub tray: TrayConfig,
    pub notifications: NotificationConfig,
    pub services: Services,
    pub theme: Theme,
    pub bar: Bar,
    pub control_center: ControlCenter,
    pub modules: BTreeMap<Module, bool>,
    pub outputs: BTreeMap<String, Output>,
    pub extensions: Extensions,
}

impl Config {
    pub fn parse(source: &str) -> Result<Self, String> {
        declarative::parse(source)
    }
    pub fn load(path: &Path, optional: bool) -> Result<Self, String> {
        Self::read(path, optional, false)
    }
    pub fn read(path: &Path, optional: bool, schema_only: bool) -> Result<Self, String> {
        let mut cfg = match read_limited(path, CONFIG_LIMIT) {
            Ok(bytes) => {
                let source = std::str::from_utf8(&bytes)
                    .map_err(|_| format!("{}: config must be UTF-8", path.display()))?;
                Self::parse(source).map_err(|e| format!("{}: {e}", path.display()))?
            }
            // A dangling user link is a configuration error. Falling back to
            // defaults could unexpectedly replace the declared service policy.
            Err(e) if optional && e.kind() == std::io::ErrorKind::NotFound && missing(path) => {
                // Keep the daemon, config init and the exported preset on the
                // same resolver. An existing empty file follows the v2 path.
                Self::parse(&defaults()?)?
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        if cfg.enabled(Nearby) && cfg.extensions.nearby.snapshot.is_none() {
            return Err("extensions.nearby.snapshot is required".into());
        }
        if schema_only {
            return Ok(cfg);
        }
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        cfg.load_display(dir)?;
        for screen in cfg.resolved.screens.values_mut() {
            screen.load_display(dir)?;
        }
        if cfg.enabled(Nearby) {
            let ext = &mut cfg.extensions.nearby;
            let file = ext
                .snapshot
                .as_deref()
                .ok_or("extensions.nearby.snapshot is required")?;
            ext.read_snapshot(&dir.join(file))?;
        }
        if cfg.enabled(Media) {
            cfg.theme.media_cover = cfg.theme.media_cover.map(|file| dir.join(file));
        } else {
            cfg.theme.media_cover = None;
        }
        Ok(cfg)
    }
    pub fn user_path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".config"))
                    .filter(|p| p.is_absolute())
            })
            .map(|p| p.join("ses/config.toml"))
    }
    pub fn candidates() -> Vec<PathBuf> {
        let user = Self::user_path();
        let dirs = std::env::var_os("XDG_CONFIG_DIRS")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/etc/xdg".into());
        // Choose exactly one file. A malformed or unreadable user config must
        // fail visibly rather than enabling a system-wide configuration.
        user.iter()
            .cloned()
            .chain(
                std::env::split_paths(&dirs)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join("ses/config.toml")),
            )
            .collect()
    }
    pub fn default_path() -> Option<PathBuf> {
        Self::candidates()
            .into_iter()
            .find(|p| !missing(p))
            .or_else(Self::user_path)
    }
    pub fn enabled(&self, m: Module) -> bool {
        self.local(m)
            || self
                .resolved
                .screens
                .values()
                .any(|s| !s.resolved.off && s.local(m))
    }
    /// Shared services may be requested globally or by a connected output.
    /// Unlike enabled(), declarations for absent monitors grant no permission.
    pub(crate) fn session_enabled<'a>(
        &self,
        m: Module,
        mut connected: impl Iterator<Item = &'a str>,
    ) -> bool {
        self.local(m) || connected.any(|name| self.on_output(name, m))
    }
    pub fn local(&self, m: Module) -> bool {
        if self.resolved.off {
            return false;
        }
        if m == Nearby && !self.extensions.nearby.enable {
            return false;
        }
        self.modules.get(&m).copied().unwrap_or(!m.info().opt_in)
    }
    pub fn bar_for(&self, name: &str) -> Bar {
        if let Some(screen) = self.resolved.screens.get(name) {
            return screen.bar.clone();
        }
        let mut bar = self.bar.clone();
        if let Some(over) = self.outputs.get(name) {
            if let Some(enable) = over.enable {
                bar.enable = enable;
            }
            if let Some(height) = over.height {
                bar.height = height;
            }
            if let Some(left) = &over.left {
                bar.left.clone_from(left);
            }
            if let Some(center) = &over.center {
                bar.center.clone_from(center);
            }
            if let Some(right) = &over.right {
                bar.right.clone_from(right);
            }
            if let Some(icon_only) = &over.icon_only {
                bar.icon_only.clone_from(icon_only);
            }
        }
        bar
    }
    fn validate(&self) -> Result<(), String> {
        if !(1..=100).contains(&self.services.volume_limit) {
            return Err("services.volumeLimit must be 1..100".into());
        }
        self.validate_display()?;
        self.launcher.validate()?;
        self.clipboard.validate()?;
        if !(1..=64).contains(&self.tray.max_items) {
            return Err("tray.maxItems must be 1..64".into());
        }
        if !(1..=200).contains(&self.notifications.history_limit)
            || !(1..=6).contains(&self.notifications.max_visible)
            || !(500..=60000).contains(&self.notifications.timeout_ms)
        {
            return Err(
                "notifications.historyLimit must be 1..200 and timeoutMs 500..60000 and maxVisible 1..6".into(),
            );
        }
        self.bar.validate("bar")?;
        for key in self.outputs.keys() {
            if key.trim().is_empty() {
                return Err("outputs must have nonempty names".into());
            }
            self.bar_for(key).validate(&format!("outputs.{key}"))?;
        }
        let c = &self.control_center;
        for &id in &c.pinned {
            if c.exclude.contains(&id) {
                return Err(format!(
                    "controlCenter.pinned conflicts with exclude: {}",
                    id.id()
                ));
            }
        }
        for (field, list) in [
            ("pinned", &c.pinned),
            ("order", &c.order),
            ("exclude", &c.exclude),
        ] {
            for &id in list {
                if !id.collectable() && !(self.resolved.declarative && id.control_item()) {
                    return Err(format!(
                        "controlCenter.{field}: {} is not collectable",
                        id.id()
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Bar {
    pub fn entries(&self) -> impl Iterator<Item = Module> + '_ {
        self.left
            .iter()
            .chain(&self.center)
            .chain(&self.right)
            .copied()
    }
    fn validate(&self, key: &str) -> Result<(), String> {
        if !(20..=64).contains(&self.height) {
            return Err(format!("{key}.height must be 20..64"));
        }
        let mut seen = BTreeSet::new();
        for &m in &self.icon_only {
            if !Module::PERCENTAGES.contains(&m) {
                return Err(format!("{} has no percentage in {key}.iconOnly", m.id()));
            }
            if !seen.insert(m) {
                return Err(format!("duplicate {key}.iconOnly entry: {}", m.id()));
            }
        }
        seen.clear();
        for (group, items) in [
            ("left", &self.left),
            ("center", &self.center),
            ("right", &self.right),
        ] {
            for &m in items {
                let valid = m.placeable() || matches!(m, Display | Keyboard);
                if !valid {
                    return Err(format!("{} cannot be placed in {key}.{group}", m.id()));
                }
                if !seen.insert(m) {
                    return Err(format!("duplicate {key}.{group} entry: {}", m.id()));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn module_metadata_drives_public_consumers() {
        for &module in Module::ALL {
            let info = module.info();
            assert_eq!(Module::parse(module.id()), Some(module));
            assert_eq!(Module::from_panel(module.id()).is_some(), info.panel);
            if info.observable || info.bar_data || info.background {
                assert!(crate::backend::Provider::of(module).is_some(), "{module:?}");
            }
            if info.background {
                assert!(info.opt_in);
            }
        }
    }
    #[test]
    fn original_example_and_defaults() {
        let c = Config::parse(include_str!("../example.toml")).unwrap();
        assert_eq!(c.theme.icon_font, "Symbols Nerd Font");
        assert_eq!(Config::default().theme.icon_font, "JetBrainsMono Nerd Font");
        assert!(c.enabled(Bluetooth));
        assert!(!c.bar.right.contains(&Bluetooth));
        assert!(!c.enabled(Nearby));
        assert!(!Config::parse("").unwrap().bar.enable);
    }
    #[test]
    fn shared_services_require_global_permission_or_a_connected_output() {
        let cfg = Config::parse("version=2\noutputs.A.layout.right=['tray','notifications','clipboard','audio']\noutputs.B.enable=false\noutputs.B.layout.left=['tray']").unwrap();
        for module in [Tray, Notifications, Clipboard, Audio] {
            assert!(cfg.enabled(module));
            assert!(!cfg.session_enabled(module, ["B", "C"].into_iter()));
            assert!(cfg.session_enabled(module, ["B", "A"].into_iter()));
        }
        let cfg = Config::parse(
            "modules.clipboard.enable=true\noutputs.A.modules.clipboard.enable=false",
        )
        .unwrap();
        assert!(!cfg.on_output("A", Clipboard));
        assert!(cfg.session_enabled(Clipboard, ["A"].into_iter()));
    }
    #[test]
    fn custom_low_contrast_is_only_a_warning() {
        let cfg = Config::parse("[theme]\naccent='#010101'").unwrap();
        assert!(cfg.resolved.warnings.iter().any(|w| w.contains("accent")));
        assert_eq!(cfg.theme.accent, Color(0x010101));
    }
    #[test]
    fn invalid_settings_have_diagnostics() {
        for (input, key) in [
            (
                "[controlCenter]\npinned=['audio']\nexclude=['audio']",
                "exclude",
            ),
            ("[bar]\nright=['network','network']", "right"),
            ("[bar]\ncenter=['wallpaper']", "center"),
            ("[bar]\niconOnly=['audio','audio']", "iconOnly"),
            ("[bar]\niconOnly=['bluetooth']", "iconOnly"),
            ("[outputs.DP-1]\niconOnly=['tray']", "DP-1.iconOnly"),
            ("[theme]\naccent='#zzzzzz'", "accent"),
            ("[theme]\niconFont=''", "iconFont"),
            ("[outputs.DP-1]\nheight=0", "DP-1"),
            ("[modules]\nblutooth=true", "blutooth"),
            ("[services]\nvolumeLimit=0", "volumeLimit"),
            ("[services]\nvolumeLimit=101", "volumeLimit"),
            ("[services]\npassword='ignored'", "password"),
            ("[bar]\nheigth=8", "heigth"),
            ("[extensions.nearby]\nautoAccept=true", "autoAccept"),
        ] {
            assert!(Config::parse(input).unwrap_err().contains(key), "{key}");
        }
    }
}
