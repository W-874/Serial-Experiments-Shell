//! Presentation only. No setting here enables a login service or grants access.
use super::Resolved;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Authentication {
    pub clock: Clock,
    pub input: Input,
    pub wallpaper: Background,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Clock {
    pub format: String,
    pub size: u8,
    pub show_date: bool,
    #[serde(skip)]
    pub seconds: bool,
}
impl Default for Clock {
    fn default() -> Self {
        Self {
            format: "%H:%M".into(),
            size: 96,
            show_date: false,
            seconds: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Input {
    pub width: u16,
    pub height: u16,
    pub always_visible: bool,
    pub timeout: u16,
}
impl Default for Input {
    fn default() -> Self {
        Self {
            width: 320,
            height: 42,
            always_visible: false,
            timeout: 30,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
    pub blur: u8,
    #[serde(deserialize_with = "dim")]
    pub dim: u8,
}
fn dim<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let f = f64::deserialize(d)?;
    if !(0.0..=1.0).contains(&f) {
        return Err(serde::de::Error::custom("dim expects 0 to 1"));
    }
    Ok((f * 100.).round() as u8)
}
impl Default for Background {
    fn default() -> Self {
        Self { blur: 32, dim: 35 }
    }
}
impl Authentication {
    pub(super) fn parse(table: toml::Table) -> Result<Self, String> {
        let mut settings: Self = table
            .try_into()
            .map_err(|e: toml::de::Error| format!("authentication: {}", e.message()))?;
        for (valid, path) in [
            (
                (24..=180).contains(&settings.clock.size),
                "clock.size expects 24–180",
            ),
            (
                (120..=960).contains(&settings.input.width),
                "input.width expects 120–960",
            ),
            (
                (28..=96).contains(&settings.input.height),
                "input.height expects 28–96",
            ),
            (
                (5..=600).contains(&settings.input.timeout),
                "input.timeout expects 5–600 seconds",
            ),
            (settings.wallpaper.blur <= 96, "wallpaper.blur expects 0–96"),
        ] {
            if !valid {
                return Err(format!("authentication.{path}"));
            }
        }
        let mut r = Resolved::default();
        r.set_clock(&settings.clock.format)
            .map_err(|e| e.replace("modules.", "authentication."))?;
        settings.clock.seconds = r.clock_seconds;
        Ok(settings)
    }
}

#[test]
fn appearance_does_not_enable_services() {
    use super::Config;
    let c = Config::parse(
        "version=2\nauthentication.clock.format='%H:%M:%S'\nauthentication.wallpaper.dim=0.4",
    )
    .unwrap();
    assert!(!c.bar.enable && c.resolved.authentication.clock.seconds);
    assert_eq!(c.resolved.authentication.wallpaper.dim, 40);
    for key in [
        "input.typo=1",
        "input.timeout=0",
        "wallpaper.dim=nan",
        "clock.format='%Q'",
        "enable=true",
    ] {
        assert!(
            Config::parse(&format!("version=2\nauthentication.{key}"))
                .unwrap_err()
                .contains("authentication")
        );
    }
}
