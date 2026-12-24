//! One decode at a time across all screens. A reload invalidates same-path
//! content, but keeps the last good picture visible until replacement succeeds.
use super::{
    App, Config, Duration, Generic, Instant, Interest, LoopHandle, Mode, PathBuf, PostAction, Rect,
    RegistrationToken, Scene, Screen, watch,
};
use crate::wallpaper::{managed, policy};
use crate::{
    backend::Artwork,
    config::{WallpaperConfig, WallpaperMode, decode_wallpaper},
    render::{scale_rect, valid_buffer},
};
use serde_json::{Value, json};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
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
    watches: BTreeMap<PathBuf, RegistrationToken>,
    // Logical image path → symlink targets. Cache this between events so that
    // pointer motion and other repaints never probe the filesystem.
    links: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    existing: BTreeSet<PathBuf>,
    changed: BTreeSet<PathBuf>,
    pub deadline: Option<Instant>,
    degraded: bool,
    loaded: Cache,
    pending: Option<Pending>,
    current: BTreeMap<String, (WallpaperConfig, Option<Artwork>)>,
}

// Watch the link's directory for retargeting and the target's directory for
// edits, replacements and repairs. canonicalize alone loses dangling targets.
fn targets(path: &Path) -> BTreeSet<PathBuf> {
    let mut links = BTreeSet::new();
    let mut current = path.to_owned();
    for _ in 0..40 {
        let Ok(target) = current.read_link() else {
            break;
        };
        current = current.with_file_name(target);
        if current == path || !links.insert(current.clone()) {
            break;
        }
    }
    links
}

impl Wallpapers {
    pub(super) fn new(ping: Ping) -> Self {
        Self {
            ping,
            watches: BTreeMap::new(),
            links: BTreeMap::new(),
            existing: BTreeSet::new(),
            changed: BTreeSet::new(),
            deadline: None,
            degraded: false,
            loaded: Cache::default(),
            pending: None,
            current: BTreeMap::new(),
        }
    }

    pub fn observe(&mut self, cfg: &Config, screens: &[Screen], handle: LoopHandle<'_, App>) {
        let mut paths = BTreeSet::new();
        for screen in screens {
            let name = screen.name.as_str();
            let Some(wall) = cfg.wallpaper_for(name) else {
                continue;
            };
            if wall.mode != WallpaperMode::Solid {
                paths.extend(wall.image);
            }
            if cfg.resolved.declarative && !cfg.screen(name).resolved.local_wall {
                paths.extend(managed(Some(name)));
                if !cfg.resolved.fixed_wall {
                    paths.extend(managed(None));
                }
            }
        }
        self.existing.retain(|p| paths.contains(p));
        self.links.retain(|p, _| paths.contains(p));
        let mut added = Vec::new();
        for path in &paths {
            self.links.entry(path.clone()).or_insert_with(|| {
                added.push(path.clone());
                targets(path)
            });
        }
        paths.extend(self.links.values().flatten().cloned());
        self.watches.retain(|path, token| {
            if paths.contains(path) {
                true
            } else {
                handle.remove(*token);
                false
            }
        });
        for path in paths {
            if self.watches.contains_key(&path) {
                continue;
            }
            let Ok((fd, mut watcher)) = watch::watch(&path) else {
                continue;
            };
            let key = path.clone();
            if let Ok(token) = handle.insert_source(
                Generic::new(fd, Interest::READ, Mode::Level),
                move |_, fd, app| {
                    if watcher.changed(fd, &key).unwrap_or(false) {
                        app.wallpapers.schedule(Some(key.clone()));
                    }
                    Ok(PostAction::Continue)
                },
            ) {
                self.watches.insert(path, token);
            }
        }
        // Read after arming the watches. Explicit refresh still works if an
        // inotify watch could not be allocated.
        self.existing
            .extend(added.into_iter().filter(|p| p.is_file()));
    }
    pub fn schedule(&mut self, path: Option<PathBuf>) {
        if let Some(p) = path {
            self.changed.insert(p);
        } else {
            self.changed.extend(self.links.keys().cloned());
        }
        self.deadline = Some(Instant::now() + Duration::from_millis(85));
    }
    pub fn expire(&mut self, now: Instant) -> bool {
        if self.deadline.is_none_or(|d| d > now) {
            return false;
        }
        self.deadline = None;
        let changed = std::mem::take(&mut self.changed);
        self.links.retain(|path, links| {
            if !changed.contains(path) && changed.is_disjoint(links) {
                return true;
            }
            self.loaded.remove(path);
            self.existing.remove(path);
            false
        });
        if let Some(worker) = &self.pending {
            worker.cancel.store(true, Ordering::Relaxed);
        }
        true
    }
    fn effective(&self, cfg: &Config, name: &str) -> Option<WallpaperConfig> {
        let mut style = cfg.wallpaper_for(name)?;
        if cfg.resolved.declarative && !cfg.screen(name).resolved.local_wall {
            if let Some(p) = managed(Some(name)).filter(|p| self.existing.contains(p)) {
                style.image = Some(p);
                if style.mode == WallpaperMode::Solid {
                    style.mode = WallpaperMode::Fill;
                }
            } else if !cfg.resolved.fixed_wall {
                style.image = managed(None).filter(|p| self.existing.contains(p));
            }
        }
        if style.mode == WallpaperMode::Solid {
            style.image = None;
        }
        Some(style)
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
                self.effective(cfg, &s.name)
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

    // A queued decode is not a displayed image. Report only a scene that
    // reached a submitted buffer, including the last good frame on failure.
    // Keep paths out of general diagnostics and the event stream.
    pub(super) fn info(&self, cfg: &Config, screens: &[Screen], output: Option<&str>) -> Value {
        let mut outputs = Vec::new();
        for screen in screens
            .iter()
            .filter(|s| output.is_none_or(|n| n == s.name))
        {
            let name = &screen.name;
            let Some(wanted) = self.effective(cfg, name) else {
                outputs.push(json!({
                    "name": name, "source":"disabled", "state":"disabled",
                    "policy":"disabled", "image":null, "declared":null, "color":null,
                }));
                continue;
            };
            let local_file = managed(Some(name));
            // A global choice can be shadowed by either kind of local choice.
            let rule = if output.is_some() {
                policy(cfg, output)
            } else if cfg.screen(name).resolved.local_wall || !cfg.resolved.declarative {
                "declarative"
            } else if local_file
                .as_ref()
                .is_some_and(|p| self.existing.contains(p))
            {
                "output-managed"
            } else if cfg.resolved.fixed_wall {
                "declarative"
            } else {
                "managed"
            };
            let front = screen.wallpaper.as_ref().and_then(|s| s.front_scene());
            let mut source = "pending";
            let mut image = None;
            if let Some(scene) = front
                && let Some((style, art)) = self.current.get(name)
            {
                if art.is_some()
                    && scene.matches_wallpaper(
                        scene.bounds(),
                        style.color,
                        art.as_ref(),
                        style.mode,
                    )
                {
                    image = style.image.as_deref();
                    source = if image == local_file.as_deref() {
                        "output-managed"
                    } else if image == managed(None).as_deref() {
                        "managed"
                    } else {
                        "declarative"
                    };
                } else if scene.matches_wallpaper(scene.bounds(), style.color, None, style.mode) {
                    source = if style.mode == WallpaperMode::Solid {
                        "solid"
                    } else {
                        "fallback"
                    };
                }
            }
            let state = if self.deadline.is_some()
                || source == "pending"
                || wanted
                    .image
                    .as_ref()
                    .is_some_and(|p| !self.loaded.contains_key(p))
            {
                "pending"
            } else if wanted.image.is_some()
                && (image.is_none()
                    || wanted
                        .image
                        .as_ref()
                        .is_some_and(|p| self.loaded.get(p).is_some_and(Option::is_none)))
            {
                "error"
            } else {
                "active"
            };
            let declared = cfg
                .wallpaper_for(name)
                .filter(|wall| wall.mode != WallpaperMode::Solid)
                .and_then(|wall| wall.image);
            outputs.push(json!({
                "name": name, "policy":rule, "source":source, "state":state,
                "declared":declared.as_deref().map(|p| p.to_string_lossy()),
                "image":image.map(|p| p.to_string_lossy()),
                "color":front.map(|scene| format!("#{:06x}", scene.background.0)),
            }));
        }
        json!({"policy":policy(cfg,output), "outputs":outputs})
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
