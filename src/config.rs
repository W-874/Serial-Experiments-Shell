//! Configuration is immutable between successful reloads. Runtime device state
//! and visibility on a particular output never change the module registry.
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

macro_rules! modules {
    ($( $name:ident => $key:literal ),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Ord, PartialOrd)]
        pub enum Module {
            $(#[serde(rename = $key)] $name),+
        }

        impl Module {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => $key),+ }
            }
            pub fn parse(id: &str) -> Option<Self> {
                match id { $($key => Some(Self::$name)),+, _ => None }
            }
        }
    }
}

modules! {
    Launcher => "launcher", Workspaces => "workspaces", Title => "window-title",
    Clock => "clock", Bluetooth => "bluetooth", Network => "network", Audio => "audio",
    Brightness => "brightness", Battery => "battery", Controls => "control-center",
    Power => "power", Mic => "microphone", Night => "night-light", Display => "display",
    Keyboard => "keyboard", Lock => "lock", Nearby => "nearby", Calendar => "calendar",
    Media => "media", Notifications => "notifications", Clipboard => "clipboard",
}

use Module::*;

impl Module {
    pub const RIGHT: &'static [Self] = &[
        Bluetooth, Network, Audio, Brightness, Battery, Controls, Power,
    ];
    pub const COLLECT: &'static [Self] = &[
        Bluetooth, Network, Audio, Brightness, Battery, Power, Nearby, Mic, Night, Display,
        Keyboard, Lock,
    ];
    pub fn collectable(self) -> bool {
        Self::COLLECT.contains(&self)
    }
    pub fn panel(self) -> bool {
        matches!(
            self,
            Clock | Bluetooth | Network | Audio | Brightness | Battery | Controls | Power | Nearby
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            Launcher => "启动器",
            Workspaces => "工作区",
            Title => "窗口标题",
            Clock => "信息中心",
            Bluetooth => "Bluetooth",
            Network => "Wi-Fi",
            Audio => "音量",
            Brightness => "亮度",
            Battery => "电池",
            Controls => "控制中心",
            Power => "电源",
            Mic => "麦克风",
            Night => "夜间色温",
            Display => "显示",
            Keyboard => "键盘",
            Lock => "锁定",
            Nearby => "附近分享",
            Calendar => "日历",
            Media => "媒体",
            Notifications => "通知",
            Clipboard => "剪贴板",
        }
    }
    pub fn from_panel(id: &str) -> Option<Self> {
        if id == "hub" {
            return Some(Clock);
        }
        Self::parse(id).filter(|m| m.panel())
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
    pub icon_font: String,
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
            icon_font: "JetBrainsMono Nerd Font".into(),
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
            exclude: vec![Clipboard],
            order: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Extension {
    pub enable: bool,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Extensions {
    pub nearby: Extension,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Config {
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
        match std::fs::read_to_string(path) {
            Ok(source) => Self::parse(&source).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if optional && e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("ses/config.toml"))
    }
    pub fn enabled(&self, m: Module) -> bool {
        if m == Clipboard {
            return false;
        }
        if m == Nearby && !self.extensions.nearby.enable {
            return false;
        }
        self.modules.get(&m).copied().unwrap_or(true)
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
        let t = &self.theme;
        if t.radius != 0 {
            return Err("theme.radius must be 0 in SES-04".into());
        }
        for (key, value) in [("font", &t.font), ("iconFont", &t.icon_font)] {
            if value.trim().is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
                return Err(format!("theme.{key} must be a font family name"));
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
                if !id.collectable() && id != Clipboard {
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
            ("[bar]\nheigth=8", "heigth"),
            ("[extensions.nearby]\nautoAccept=true", "autoAccept"),
        ] {
            assert!(Config::parse(input).unwrap_err().contains(key), "{key}");
        }
    }
}
