//! Output settings overlay the global roles. Bar visibility is independent.
use super::{Color, Config, Module};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopLeft,
    Top,
    TopRight,
    Center,
    BottomLeft,
    #[default]
    Bottom,
    BottomRight,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct OsdConfig {
    pub output: String,
    pub margin: u32,
    pub position: Position,
    pub timeout_ms: u32,
}
impl Default for OsdConfig {
    fn default() -> Self {
        Self {
            output: "active".into(),
            margin: 48,
            position: Position::default(),
            timeout_ms: 1500,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct OsdOverride {
    pub enable: Option<bool>,
    pub margin: Option<u32>,
    pub position: Option<Position>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperMode {
    #[default]
    Solid,
    Fill,
    Fit,
    Center,
    Tile,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct WallpaperConfig {
    pub enable: bool,
    pub color: Color,
    pub mode: WallpaperMode,
    pub image: Option<PathBuf>,
}
impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            enable: true,
            mode: WallpaperMode::Solid,
            color: Color(0),
            image: None,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct WallpaperOverride {
    pub enable: Option<bool>,
    pub color: Option<Color>,
    pub mode: Option<WallpaperMode>,
    pub image: Option<PathBuf>,
}

pub(crate) const MAX_FILE: usize = 32 * 1024 * 1024;

pub(crate) const MAX_PIXELS: u64 = 32 * 1024 * 1024;

pub(crate) fn decode_wallpaper(path: &Path, budget: u64) -> Option<crate::backend::Artwork> {
    let bytes = super::local_bytes(path, MAX_FILE).ok()?;
    let pixels = crate::image::decode(&bytes, 8192, budget.min(MAX_PIXELS))?;
    Some(crate::backend::Artwork(std::sync::Arc::new(pixels)))
}

impl Config {
    pub(crate) fn osd_for(&self, name: &str, active: bool) -> Option<(Position, i32)> {
        let target = self.osd.output.as_str();
        if !self.enabled(Module::Osd)
            || !(target == "all" || (target == "active" && active) || target == name)
        {
            return None;
        }
        let over = self
            .outputs
            .get(name)
            .and_then(|o| o.osd)
            .unwrap_or_default();
        if over.enable == Some(false) {
            return None;
        }
        Some((
            over.position.unwrap_or(self.osd.position),
            over.margin.unwrap_or(self.osd.margin) as i32,
        ))
    }

    pub(crate) fn wallpaper_for(&self, name: &str) -> Option<WallpaperConfig> {
        if !self.enabled(Module::Wallpaper) {
            return None;
        }
        let mut settings = self.wallpaper.clone();
        if let Some(over) = self.outputs.get(name).and_then(|o| o.wallpaper.as_ref()) {
            settings.enable = over.enable.unwrap_or(settings.enable);
            settings.color = over.color.unwrap_or(settings.color);
            settings.mode = over.mode.unwrap_or(settings.mode);
            if over.image.is_some() {
                settings.image.clone_from(&over.image);
            }
        }
        if settings.mode == WallpaperMode::Solid {
            settings.image = None;
        }
        settings.enable.then_some(settings)
    }

    pub(super) fn validate_display(&self) -> Result<(), String> {
        let osd = &self.osd;
        if osd.output.trim().is_empty()
            || osd.output.chars().any(char::is_control)
            || !(100..=10000).contains(&osd.timeout_ms)
        {
            return Err("osd requires a nonempty output and timeoutMs in 100..10000".into());
        }
        if osd.margin > 4096
            || self
                .outputs
                .values()
                .any(|o| o.osd.and_then(|s| s.margin).is_some_and(|m| m > 4096))
        {
            return Err("osd.margin must be 0..4096".into());
        }
        self.check_wallpapers(|_| Ok(()))
    }

    pub fn check_wallpaper_images(&self) -> Result<(), String> {
        self.check_wallpapers(|path| {
            decode_wallpaper(path, MAX_PIXELS)
                .map(|_| ())
                .ok_or_else(|| "invalid, unsupported or too large wallpaper image".into())
        })
    }

    fn check_wallpapers(&self, check: impl Fn(&Path) -> Result<(), String>) -> Result<(), String> {
        for name in std::iter::once("").chain(self.outputs.keys().map(String::as_str)) {
            if let Some(wall) = self.wallpaper_for(name)
                && wall.mode != WallpaperMode::Solid
            {
                let path = wall
                    .image
                    .as_deref()
                    .filter(|p| !p.as_os_str().is_empty())
                    .ok_or("wallpaper.image is required for non-solid backgrounds")?;
                check(path)?;
            }
        }
        Ok(())
    }

    pub(super) fn load_display(&mut self, dir: &Path) -> Result<(), String> {
        if !self.enabled(Module::Wallpaper) {
            return Ok(());
        }
        if let Some(image) = &mut self.wallpaper.image {
            *image = dir.join(&*image);
        }
        for output in self.outputs.values_mut() {
            if let Some(image) = output.wallpaper.as_mut().and_then(|s| s.image.as_mut()) {
                *image = dir.join(&*image);
            }
        }
        // Reject missing files synchronously before replacing a running config.
        // Reading and decoding compressed pixels stays off the dispatch thread.
        self.check_wallpapers(|path| {
            let metadata = path.metadata().map_err(|e| {
                format!(
                    "wallpaper.image {:?}: {e}",
                    path.file_name().unwrap_or_default()
                )
            })?;
            if !metadata.is_file() || metadata.len() > MAX_FILE as u64 || metadata.len() == 0 {
                return Err("wallpaper.image must be a regular file of 1 byte to 32 MiB".into());
            }
            Ok(())
        })
    }
}
