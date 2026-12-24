//! Deserialize an explicit palette patch and legacy flat color keys before
//! filling defaults. The rest of SES sees only a validated, resolved Theme.
mod presets;

use presets::PRESETS;
use serde::{Deserialize, Serialize, Serializer};
use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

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

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:06x}", self.0)
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

// One declaration keeps the two input layers, compiled presets and exported
// keys in sync. Preserve direct field access for existing renderers and users.
macro_rules! roles {
    ($($field:ident => $key:literal),+ $(,)?) => {
        #[derive(Clone, Copy)]
        struct Palette { $($field: Color),+ }

        #[derive(Default, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        struct Patch {
            $(#[serde(rename = $key)] $field: Option<Color>),+
        }

        #[derive(Default, Deserialize)]
        #[serde(default, deny_unknown_fields, rename_all = "camelCase")]
        struct RawTheme {
            preset: Option<String>,
            palette: Patch,
            font: Option<String>,
            cjk_font: Option<String>,
            icon_font: Option<String>,
            media_cover: Option<PathBuf>,
            radius: i64,
            $(#[serde(rename = $key)] $field: Option<Color>),+
        }

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct Theme {
            pub preset: &'static str,
            pub font: String,
            pub cjk_font: String,
            pub icon_font: String,
            pub media_cover: Option<PathBuf>,
            /// Legacy configuration field. All SES surfaces have square corners.
            pub radius: u16,
            $(pub $field: Color),+
        }

        impl Theme {
            const ROLES: &'static [&'static str] = &[$($key),+];

            /// Excludes fonts, paths and geometry from the public color data.
            pub fn colors(&self) -> BTreeMap<&'static str, Color> {
                BTreeMap::from([$(($key, self.$field)),+])
            }
        }

        impl RawTheme {
            fn resolve(self, (preset, base): (&'static str, Palette)) -> Theme {
                let mut t = Theme {
                    preset,
                    font: self.font.unwrap_or_else(|| "JetBrains Mono".into()),
                    cjk_font: self.cjk_font.unwrap_or_else(|| "Noto Sans CJK SC".into()),
                    icon_font: self.icon_font.unwrap_or_else(|| "JetBrainsMono Nerd Font".into()),
                    media_cover: self.media_cover,
                    radius: 0,
                    $($field: self.$field.or(self.palette.$field).unwrap_or(base.$field)),+
                };
                // Preserve the appearance of existing SES configurations,
                // including user-supplied light themes with only the old keys.
                if preset == "ses" {
                    t.surface = self.surface.or(self.palette.surface).unwrap_or(t.background);
                    t.border = self.border.or(self.palette.border).unwrap_or(t.track);
                    t.success = self.success.or(self.palette.success).unwrap_or(t.accent);
                    t.warning = self.warning.or(self.palette.warning).unwrap_or(t.danger);
                }
                t
            }
        }
    }
}

roles! {
    background => "background", surface => "surface",
    foreground => "foreground", secondary => "secondary",
    accent => "accent", on_accent => "onAccent",
    track => "track", border => "border", hover => "hover",
    disabled => "disabled", danger => "danger",
    success => "success", warning => "warning",
}

impl Default for Theme {
    fn default() -> Self {
        RawTheme::default().resolve(PRESETS[0])
    }
}

impl<'de> Deserialize<'de> for Theme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::try_from(RawTheme::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<RawTheme> for Theme {
    type Error = String;

    fn try_from(input: RawTheme) -> Result<Self, String> {
        if input.radius != 0 {
            return Err("theme.radius is a compatibility setting. SES uses square corners. Remove this field or use 0.".into());
        }
        let id = input.preset.as_deref().unwrap_or("ses");
        let preset = PRESETS
            .iter()
            .find(|(name, _)| *name == id)
            .ok_or("unknown theme.preset (see 'ses theme list')")?;
        let theme = input.resolve(*preset);
        theme.validate()?;
        Ok(theme)
    }
}

impl Theme {
    pub fn presets() -> impl Iterator<Item = &'static str> {
        PRESETS.iter().map(|&(name, _)| name)
    }

    pub fn from_preset(name: &str) -> Result<Self, String> {
        Self::try_from(RawTheme {
            preset: Some(name.into()),
            ..RawTheme::default()
        })
    }

    fn validate(&self) -> Result<(), String> {
        for (key, value) in [
            ("font", &self.font),
            ("iconFont", &self.icon_font),
            ("cjkFont", &self.cjk_font),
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

        Ok(())
    }

    // Run once for the whole session. Output patches cannot override the theme.
    pub(super) fn collect_warnings(&self, raw: Option<&toml::Table>, warnings: &mut Vec<String>) {
        let Some(raw) = raw else { return };
        let palette = raw.get("palette").and_then(toml::Value::as_table);
        for &key in Self::ROLES {
            if !raw.contains_key(key) {
                continue;
            }
            if palette.is_some_and(|p| p.contains_key(key)) {
                warnings.push(format!(
                    "theme.{key} overrides theme.palette.{key}. Keep only one setting."
                ));
            } else if self.preset != "ses" {
                warnings.push(format!(
                    "theme.{key} overrides the {} preset. Remove this field to follow the preset.",
                    self.preset
                ));
            }
        }
        self.contrast_warnings(warnings);
    }

    fn contrast_warnings(&self, warnings: &mut Vec<String>) {
        let mut check = |a: &str, b: &str, fg: Color, bg: Color, min: f32| {
            let ratio = fg.contrast(bg);
            if ratio < min {
                warnings.push(format!(
                    "theme.{a}/{b} contrast is {ratio:.2}:1 (recommended at least {min}:1)"
                ));
            }
        };
        check("accent", "onAccent", self.accent, self.on_accent, 4.5);
        check("foreground", "hover", self.foreground, self.hover, 4.5);
        for (key, bg) in [("background", self.background), ("surface", self.surface)] {
            check("foreground", key, self.foreground, bg, 4.5);
            for (role, fg) in [
                ("accent", self.accent),
                ("secondary", self.secondary),
                ("danger", self.danger),
                ("success", self.success),
                ("warning", self.warning),
            ] {
                check(role, key, fg, bg, 3.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_keep_controls_distinct_in_each_state() {
        for name in Theme::presets() {
            let t = Theme::from_preset(name).unwrap();
            let mut warnings = vec![];
            t.contrast_warnings(&mut warnings);
            assert!(warnings.is_empty(), "{name}: {warnings:?}");
            assert!(t.accent.contrast(t.track) >= 3., "{name} slider");
            for bg in [t.background, t.surface] {
                assert!(t.disabled.contrast(bg) >= 2., "{name} disabled");
            }
            for role in [t.secondary, t.accent, t.danger, t.warning, t.success] {
                assert!(role.contrast(t.hover) >= 3., "{name} hover {role}");
            }
        }
    }
}
