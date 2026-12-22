//! One decode at a time across all screens. A reload invalidates same-path
//! content, but keeps the last good picture visible until replacement succeeds.
use super::{Config, PathBuf, Rect, Scene, Screen};
use crate::{
    backend::Artwork,
    config::{WallpaperConfig, decode_wallpaper},
    render::{scale_rect, valid_buffer},
};
use serde_json::{Value, json};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

type Cache = BTreeMap<PathBuf, Option<Artwork>>;

struct Pending {
    result: mpsc::Receiver<Cache>,
    cancel: Arc<AtomicBool>,
}

pub(super) enum Update {
    Remove,
    Keep,
    Paint(Rect, Scene),
}

pub(super) struct Wallpapers {
    ping: Ping,
    degraded: bool,
    loaded: Cache,
    pending: Option<Pending>,
    current: BTreeMap<String, (WallpaperConfig, Option<Artwork>)>,
}

impl Wallpapers {
    pub(super) fn new(ping: Ping) -> Self {
        Self {
            ping,
            degraded: false,
            loaded: Cache::default(),
            pending: None,
            current: BTreeMap::new(),
        }
    }

    pub(super) fn reload(&mut self) {
        self.loaded.clear();
        if let Some(worker) = &self.pending {
            worker.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn sync(&mut self, cfg: &Config, screens: &[Screen]) {
        self.degraded = false;
        if let Some(worker) = &self.pending {
            match worker.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    if !worker.cancel.load(Ordering::Relaxed)
                        && let Ok(cache) = result
                    {
                        self.loaded.extend(cache);
                    }
                    self.pending = None;
                }
            }
        }
        let wants: BTreeMap<_, _> = screens
            .iter()
            .filter_map(|s| {
                cfg.wallpaper_for(&s.name)
                    .map(|settings| (s.name.clone(), settings))
            })
            .collect();
        self.current.retain(|name, _| wants.contains_key(name));
        let paths: BTreeSet<_> = wants.values().filter_map(|s| s.image.clone()).collect();
        self.loaded.retain(|path, _| paths.contains(path));
        if paths.is_empty() {
            self.reload();
        }
        if self.pending.is_none() {
            let missing = paths
                .into_iter()
                .filter(|p| !self.loaded.contains_key(p))
                .collect::<Vec<_>>();
            if !missing.is_empty() {
                self.load(missing);
            }
        }
        for (name, settings) in wants {
            let image = settings
                .image
                .as_ref()
                .and_then(|p| self.loaded.get(p))
                .cloned()
                .flatten();
            if settings.image.is_some() && image.is_none() && self.current.contains_key(&name) {
                continue;
            }
            self.current.insert(name, (settings, image));
        }
    }

    fn load(&mut self, paths: Vec<PathBuf>) {
        let (tx, result) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let aborted = cancel.clone();
        let ping = self.ping.clone();
        // Limit total live decoded pixels per generation to 256 MiB.
        let mut budget = 64 * 1024 * 1024u64;
        for art in self.loaded.values().flatten() {
            budget = budget.saturating_sub((art.0.data().len() / 4) as u64);
        }
        let work = paths.clone();
        let spawned = thread::Builder::new()
            .name("ses-wallpaper".into())
            .spawn(move || {
                let mut batch = Cache::new();
                for path in work {
                    if aborted.load(Ordering::Relaxed) {
                        break;
                    }
                    let art = (budget > 0)
                        .then(|| decode_wallpaper(&path, budget))
                        .flatten();
                    if let Some(art) = &art {
                        budget -= (art.0.data().len() / 4) as u64;
                    }
                    batch.insert(path, art);
                }
                if tx.send(batch).is_ok() {
                    ping.ping();
                }
            });
        if spawned.is_ok() {
            self.pending = Some(Pending { result, cancel });
        } else {
            self.loaded
                .extend(paths.into_iter().map(|path| (path, None)));
        }
    }

    pub(super) fn update(&mut self, screen: &Screen, stretch: bool) -> Update {
        let Some((style, art)) = self.current.get(&screen.name) else {
            return Update::Remove;
        };
        let rect = Rect::new(0, 0, screen.w, screen.h);
        let scale = screen
            .wallpaper
            .as_ref()
            .map_or(screen.scale.clamp(1, 8) as u32 * 120, |s| s.scale);
        let (size, degraded) = canvas(rect, scale, stretch, art.is_some());
        self.degraded |= degraded;
        let Some(size) = size else {
            return Update::Remove;
        };
        let art = art.as_ref().filter(|_| !degraded);
        // Compare only with an accepted buffer. An unconfigured or queued
        // surface may not have displayed the latest requested picture.
        if let Some(layer) = &screen.wallpaper
            && layer.rect == rect
            && let Some(front) = layer.front_scene()
            && front.matches_wallpaper(size, style.color, art, style.mode)
        {
            return Update::Keep;
        }
        let mut scene = Scene::new(size.w, size.h, style.color);
        if let Some(image) = art {
            scene.wallpaper(image.clone(), style.mode);
        }
        Update::Paint(rect, scene)
    }

    pub(super) fn diagnostics(&self) -> Value {
        json!({"loading": self.pending.is_some(), "error":self.degraded || self.loaded.values().any(Option::is_none)})
    }
}

// An oversized optional background must never take down the Bar or the other
// displays. Let viewporter stretch the declared color until the scale changes.
fn canvas(rect: Rect, scale: u32, stretch: bool, image: bool) -> (Option<Rect>, bool) {
    let solid = Some(Rect::new(0, 0, 1, 1));
    if stretch && !image {
        return (solid, false);
    }
    if valid_buffer(scale_rect(rect, scale as f32 / 120.0)) {
        (Some(rect), false)
    } else if stretch {
        (solid, true)
    } else {
        (None, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oversized_wallpaper_falls_back_per_output_at_physical_scale() {
        let rect = Rect::new(0, 0, 5120, 2880);
        let solid = Some(Rect::new(0, 0, 1, 1));
        assert_eq!(canvas(rect, 150, true, true), (Some(rect), false));
        assert_eq!(canvas(rect, 240, true, true), (solid, true));
        assert_eq!(canvas(rect, 240, true, false), (solid, false));
        assert_eq!(canvas(rect, 240, false, true), (None, true));
        assert_eq!(canvas(rect, 120, false, true), (Some(rect), false));
    }
}
