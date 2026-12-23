//! A bounded snapshot of icon-theme directories, shared by the launcher and
//! tray. Never enumerate the thousands of image files in an installed theme.
use super::{
    Artwork, CWD, File, Mode, OFlags, RETRY, Read, ResolveFlags, candidate, decode, fs, roots,
};
use std::{
    collections::{HashMap, HashSet},
    env,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};

const MAX_THEMES: usize = 8;
const MAX_DIRS: usize = 1024;
const MAX_INDEX: u64 = 256 * 1024;

pub(super) fn lookup(name: &str, size: u32) -> Option<Artwork> {
    static CACHE: Mutex<Option<(Instant, Arc<Catalog>)>> = Mutex::new(None);
    let cache = || CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cached = cache()
        .as_ref()
        .filter(|(until, _)| *until > Instant::now())
        .map(|(_, c)| c.clone());
    let catalog = cached.unwrap_or_else(|| {
        let fresh = Arc::new(Catalog::new(&roots(), &preferred()));
        *cache() = Some((Instant::now() + RETRY, fresh.clone()));
        fresh
    });
    catalog.lookup(name, size)
}

fn component(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.chars().any(char::is_control)
}

fn preferred() -> String {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")));
    if let Some(root) = config {
        for file in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
            let Ok(data) = crate::config::local_bytes(&root.join(file), 64 * 1024) else {
                continue;
            };
            let text = String::from_utf8_lossy(&data);
            if let Some(name) = text
                .lines()
                .filter_map(|l| l.split_once('='))
                .find_map(|(k, v)| {
                    (k.trim() == "gtk-icon-theme-name").then(|| v.trim().trim_matches('"'))
                })
                .filter(|name| component(name))
            {
                return name.into();
            }
        }
    }
    "Adwaita".into()
}

#[derive(Default)]
struct Sizes {
    size: u32,
    scale: u32,
    min: Option<u32>,
    max: Option<u32>,
    threshold: Option<u32>,
    kind: String,
}

impl Sizes {
    fn range(&self) -> (u32, u32) {
        let size = self.size.clamp(1, 4096);
        let scale = self.scale.clamp(1, 8);
        let tolerance = self.threshold.unwrap_or(2).min(4096);
        let (lo, hi) = match self.kind.as_str() {
            "Scalable" => (self.min.unwrap_or(size), self.max.unwrap_or(size)),
            "Fixed" => (size, size),
            _ => (size.saturating_sub(tolerance), size + tolerance),
        };
        (lo.min(8192) * scale, hi.min(8192) * scale)
    }
}

#[derive(Default)]
struct Index {
    parents: Vec<String>,
    dirs: Vec<(String, (u32, u32))>,
}

fn index(text: &str) -> Index {
    let mut section = "";
    let mut parents = Vec::new();
    let mut paths = Vec::new();
    let mut sizes = HashMap::<&str, Sizes>::new();
    for line in text.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = s;
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if section == "Icon Theme" {
            let values = v.split(',').map(str::trim);
            match k {
                "Inherits" => parents.extend(
                    values
                        .filter(|name| component(name))
                        .take(MAX_THEMES.saturating_sub(parents.len()))
                        .map(str::to_owned),
                ),
                "Directories" | "ScaledDirectories" => {
                    for dir in values.take(MAX_DIRS.saturating_sub(paths.len())) {
                        if dir.len() <= 256
                            && dir.split('/').all(component)
                            && !sizes.contains_key(dir)
                        {
                            paths.push(dir);
                            sizes.insert(dir, Sizes::default());
                        }
                    }
                }
                _ => {}
            }
        } else if let Some(s) = sizes.get_mut(section) {
            match k {
                "Size" => s.size = v.parse().unwrap_or(0),
                "Scale" => s.scale = v.parse().unwrap_or(1),
                "MinSize" => s.min = v.parse().ok(),
                "MaxSize" => s.max = v.parse().ok(),
                "Threshold" => s.threshold = v.parse().ok(),
                "Type" => s.kind = v.into(),
                _ => {}
            }
        }
    }
    let dirs = paths
        .into_iter()
        .map(|name| (name.into(), sizes[name].range()))
        .collect();
    Index { parents, dirs }
}

fn open(root: &Path) -> Option<std::os::fd::OwnedFd> {
    fs::openat2(
        CWD,
        root,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_MAGICLINKS,
    )
    .ok()
}

fn read_index(root: &Path, theme: &str) -> Option<Index> {
    let path = Path::new(theme).join("index.theme");
    let file = File::from(candidate(&open(root)?, root, &path)?);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_INDEX {
        return None;
    }
    let mut text = String::new();
    file.take(MAX_INDEX + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= MAX_INDEX).then(|| index(&text))
}

struct Directory {
    root: usize,
    path: PathBuf,
    range: (u32, u32),
    priority: usize,
}

pub(super) struct Catalog {
    roots: Vec<PathBuf>,
    dirs: Vec<Directory>,
}

impl Catalog {
    pub(super) fn new(roots: &[PathBuf], preferred: &str) -> Self {
        let roots = roots
            .iter()
            .filter(|p| p.is_dir())
            .cloned()
            .collect::<Vec<_>>();
        let mut dirs = Vec::new();
        let mut seen = HashSet::new();
        let mut pending = vec!["hicolor".to_owned(), preferred.to_owned()];
        while let Some(theme) = pending.pop() {
            if (theme != "hicolor" && seen.len() >= MAX_THEMES - 1)
                || !component(&theme)
                || !seen.insert(theme.clone())
            {
                continue;
            }
            let mut idx = roots
                .iter()
                .filter(|root| !root.ends_with("pixmaps"))
                .find_map(|root| read_index(root, &theme))
                .unwrap_or_default();
            pending.extend(idx.parents.into_iter().rev().filter(|s| s != "hicolor"));
            if theme == "hicolor" {
                // Partial XDG exports and bundled applications often have no index.
                let mut listed = idx
                    .dirs
                    .iter()
                    .map(|(s, _)| s.clone())
                    .collect::<HashSet<_>>();
                for edge in [
                    0, 16, 20, 22, 24, 32, 36, 40, 48, 64, 72, 96, 128, 192, 256, 512, 1024,
                ] {
                    let (dir, range) = if edge == 0 {
                        ("scalable".into(), (1, 4096))
                    } else {
                        (format!("{edge}x{edge}"), (edge, edge))
                    };
                    for section in [
                        "apps",
                        "status",
                        "actions",
                        "devices",
                        "mimetypes",
                        "places",
                    ] {
                        let path = format!("{dir}/{section}");
                        if listed.insert(path.clone()) {
                            idx.dirs.push((path, range));
                        }
                    }
                }
            }
            for (dir, range) in idx.dirs {
                let path = Path::new(&theme).join(dir);
                for (root, base) in roots.iter().enumerate() {
                    if !base.ends_with("pixmaps") && base.join(&path).is_dir() {
                        dirs.push(Directory {
                            root,
                            path: path.clone(),
                            range,
                            priority: seen.len(),
                        });
                    }
                }
            }
        }
        for root in 0..roots.len() {
            dirs.push(Directory {
                root,
                path: PathBuf::new(),
                range: (1, 4096),
                priority: MAX_THEMES + 1,
            });
        }
        Self { roots, dirs }
    }

    pub(super) fn lookup(&self, name: &str, size: u32) -> Option<Artwork> {
        let handles: Vec<_> = self.roots.iter().map(|p| open(p)).collect();
        let mut order: Vec<_> = self.dirs.iter().collect();
        order.sort_by_key(|dir| {
            let (lo, hi) = dir.range;
            (
                dir.priority,
                lo.saturating_sub(size).max(size.saturating_sub(hi)),
                hi < size,
            )
        });
        let files = [format!("{name}.png"), format!("{name}.svg")];
        let mut attempts = 0;
        for dir in order {
            let Some(handle) = &handles[dir.root] else {
                continue;
            };
            for file in &files {
                let path = dir.path.join(file);
                let Some(fd) = candidate(handle, &self.roots[dir.root], &path) else {
                    continue;
                };
                if let Some(pixels) = decode(fd, size) {
                    return Some(pixels);
                }
                attempts += 1;
                if attempts >= 4 {
                    return None;
                }
            }
        }
        None
    }
}
