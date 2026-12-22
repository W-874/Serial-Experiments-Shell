//! Configuration is immutable between successful reloads. Runtime device state
//! and visibility on a particular output never change the module registry.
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

/// Accept links to immutable Nix store files, but never block on a FIFO.
fn regular_file(path: &Path) -> std::io::Result<(std::fs::File, u64)> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(std::io::Error::other("expected a regular file"));
    }
    Ok((file, metadata.len()))
}

fn missing(path: &Path) -> bool {
    matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// Do not trust the initial length if a file grows while being read.
pub(crate) fn local_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let read = || -> std::io::Result<Vec<u8>> {
        let (file, len) = regular_file(path)?;
        if len > limit as u64 {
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
    };
    read().map_err(|e| format!("{}: {e}", path.display()))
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
    pub const COLLECT: &'static [Self] = &[
        Bluetooth, Network, Audio, Brightness, Battery, Power, Nearby, Mic, Night, Display,
        Keyboard, Lock, Tray, Clipboard,
    ];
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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct Color(pub u32);

impl TryFrom<String> for Color {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) {
            Ok(Self(u32::from_str_radix(&s[1..], 16).unwrap()))
        } else {
            Err("expected #RRGGBB")
        }
    }
}

impl Color {
    pub fn rgb(self) -> [u8; 3] {
        [(self.0 >> 16) as u8, (self.0 >> 8) as u8, self.0 as u8]
    }
    fn luminance(self) -> f32 {
        let [r, g, b] = self.rgb().map(|component| {
            let c = component as f32 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    fn contrast(self, rhs: Self) -> f32 {
        let (a, b) = (self.luminance(), rhs.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Theme {
    pub background: Color,
    pub foreground: Color,
    pub secondary: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub track: Color,
    pub hover: Color,
    pub disabled: Color,
    pub danger: Color,
    pub font: String,
    pub cjk_font: String,
    pub icon_font: String,
    pub media_cover: Option<PathBuf>,
    pub radius: u16,
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            background: Color(0),
            foreground: Color(0xe5e5e5),
            secondary: Color(0xa2a2a2),
            accent: Color(0x7dcfff),
            on_accent: Color(0),
            track: Color(0x323232),
            hover: Color(0x161616),
            disabled: Color(0x555555),
            danger: Color(0xf7768e),
            font: "JetBrains Mono".into(),
            cjk_font: "Noto Sans CJK SC".into(),
            icon_font: "JetBrainsMono Nerd Font".into(),
            media_cover: None,
            radius: 0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Bar {
    pub enable: bool,
    pub height: u32,
    pub left: Vec<Module>,
    pub center: Vec<Module>,
    pub right: Vec<Module>,
}
impl Default for Bar {
    fn default() -> Self {
        Self {
            enable: true,
            height: 26,
            left: vec![Launcher, Workspaces, Title],
            center: vec![Clock],
            right: Module::RIGHT.to_vec(),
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
    pub history_limit: usize,
    pub timeout_ms: u32,
    pub quiet: bool,
    pub popups: bool,
}
impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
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
        let cfg: Self = toml::from_str(source).map_err(|err| err.to_string())?;
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn load(path: &Path, optional: bool) -> Result<Self, String> {
        let mut cfg = match regular_file(path) {
            Ok((file, _)) => {
                let source = std::io::read_to_string(file)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Self::parse(&source).map_err(|e| format!("{}: {e}", path.display()))?
            }
            // A dangling user link is a configuration error. Falling back to
            // defaults could unexpectedly replace the declared service policy.
            Err(e) if optional && e.kind() == std::io::ErrorKind::NotFound && missing(path) => {
                return Ok(Self::default());
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        cfg.load_display(dir)?;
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
    pub fn default_path() -> Option<PathBuf> {
        let user = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".config"))
                    .filter(|p| p.is_absolute())
            })
            .map(|p| p.join("ses/config.toml"));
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
            .find(|p| !missing(p))
            .or(user)
    }
    pub fn enabled(&self, m: Module) -> bool {
        if m == Nearby && !self.extensions.nearby.enable {
            return false;
        }
        self.modules.get(&m).copied().unwrap_or(!m.info().opt_in)
    }
    pub fn bar_for(&self, name: &str) -> Bar {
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
            || !(500..=60000).contains(&self.notifications.timeout_ms)
        {
            return Err(
                "notifications.historyLimit must be 1..200 and timeoutMs 500..60000".into(),
            );
        }
        let t = &self.theme;
        if t.radius != 0 {
            return Err("theme.radius must be 0 in SES-04".into());
        }
        for (key, value) in [
            ("font", &t.font),
            ("iconFont", &t.icon_font),
            ("cjkFont", &t.cjk_font),
        ] {
            let is_path = Path::new(value).is_absolute();
            if value.trim().is_empty()
                || value.len() > (if is_path { 4096 } else { 128 })
                || (!is_path && value.contains('/'))
                || value.chars().any(char::is_control)
            {
                return Err(format!(
                    "theme.{key} must be a font family name or absolute path"
                ));
            }
        }
        for (key, a, b, min) in [
            ("accent/onAccent", t.accent, t.on_accent, 4.5),
            ("accent/background", t.accent, t.background, 3.0),
            ("foreground/background", t.foreground, t.background, 4.5),
            ("secondary/background", t.secondary, t.background, 3.0),
            ("danger/background", t.danger, t.background, 3.0),
            ("foreground/hover", t.foreground, t.hover, 4.5),
        ] {
            if a.contrast(b) < min {
                return Err(format!("theme.{key} contrast must be at least {min}:1"));
            }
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
                if !id.collectable() {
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
    fn validate(&self, key: &str) -> Result<(), String> {
        if !(20..=64).contains(&self.height) {
            return Err(format!("{key}.height must be 20..64"));
        }
        let mut seen = BTreeSet::new();
        for (group, items) in [
            ("left", &self.left),
            ("center", &self.center),
            ("right", &self.right),
        ] {
            for &m in items {
                let valid = match group {
                    "center" => m == Clock,
                    "left" => matches!(m, Launcher | Workspaces | Title),
                    _ => m == Controls || m.collectable(),
                };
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
            assert_eq!(Module::parse(module.id()),Some(module));
            assert_eq!(Module::from_panel(module.id()).is_some(),info.panel);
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
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }
    #[test]
    fn invalid_settings_have_diagnostics() {
        for (input, key) in [
            (
                "[controlCenter]\npinned=['audio']\nexclude=['audio']",
                "exclude",
            ),
            ("[bar]\nright=['network','network']", "right"),
            ("[bar]\ncenter=['battery']", "center"),
            ("[theme]\naccent='#010101'", "accent"),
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
