//! Local icon resolution for worker threads. StatusNotifier clients supply
//! names only. Desktop-entry paths have a separate, explicitly local API.
use crate::{backend::Artwork, image};
use rustix::fs::{self, CWD, Mode, OFlags, ResolveFlags};
use std::{
    collections::VecDeque,
    env,
    fs::File,
    io::Read,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_SIDE: u32 = 512;
const MAX_SIZE: u32 = 128;
const MAX_ROOTS: usize = 12;
const CACHE_LIMIT: usize = 128;
pub(crate) const RETRY: Duration = Duration::from_secs(15);
const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

pub(crate) fn theme_name(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".png").unwrap_or(name);
    if stem.is_empty()
        || stem.len() > 128
        || stem.starts_with('.')
        || !stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
    {
        return None;
    }
    Some(stem)
}

struct Entry {
    name: String,
    size: u32,
    until: Instant,
    pixels: Option<Weak<tiny_skia::Pixmap>>,
}

#[derive(Default)]
struct Cache(VecDeque<Entry>);

impl Cache {
    fn find(&mut self, name: &str, size: u32, now: Instant) -> Option<Option<Artwork>> {
        self.0.retain(|entry| entry.until > now);
        let entry = self.0.iter().find(|e| e.name == name && e.size == size)?;
        match &entry.pixels {
            None => Some(None),
            Some(weak) => weak.upgrade().map(|p| Some(Artwork(p))),
        }
    }

    fn put(&mut self, name: &str, size: u32, pixels: Option<&Artwork>, now: Instant) {
        self.0.retain(|e| e.name != name || e.size != size);
        if self.0.len() >= CACHE_LIMIT {
            self.0.pop_front();
        }
        self.0.push_back(Entry {
            name: name.to_owned(),
            size,
            until: now
                + if pixels.is_some() {
                    Duration::from_secs(120)
                } else {
                    RETRY
                },
            pixels: pixels.map(|art| Arc::downgrade(&art.0)),
        });
    }
}

/// No I/O under the lock. The cache does not keep a single pixel alive when
/// a panel, launcher page or entire module is closed.
pub(crate) fn resolve(name: &str, size: u32) -> Option<Artwork> {
    static CACHE: Mutex<Cache> = Mutex::new(Cache(VecDeque::new()));
    let name = theme_name(name)?;
    if !(1..=MAX_SIZE).contains(&size) {
        return None;
    }
    let cache = || CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = cache().find(name, size, Instant::now()) {
        return found;
    }
    let found = lookup(&roots(), name, size);
    cache().put(name, size, found.as_ref(), Instant::now());
    found
}

/// Use only for a local, trusted desktop file. A tray item's IconName and
/// IconThemePath must never reach this function.
pub(crate) fn resolve_application(name: &str, size: u32) -> Option<Artwork> {
    let path = Path::new(name);
    if !path.is_absolute() {
        return resolve(name, size);
    }
    if name.len() > 4096
        || name.contains('\0')
        || !(1..=MAX_SIZE).contains(&size)
        || !matches!(path.extension()?.to_str()?, "png" | "jpg" | "jpeg")
    {
        return None;
    }
    let file = fs::openat2(CWD, path, READ, Mode::empty(), ResolveFlags::NO_SYMLINKS)
        .ok()
        .or_else(|| store_file(path))?;
    decode(file, size)
}

fn roots() -> Vec<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let user = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.as_ref().map(|p| p.join(".local/share")));
    let dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut roots = Vec::new();
    if let Some(home) = home {
        roots.push(home.join(".icons"));
    }
    for base in user
        .into_iter()
        .chain(env::split_paths(&dirs))
        .filter(|p| p.is_absolute())
        .take(MAX_ROOTS)
    {
        for path in [base.join("icons"), base.join("pixmaps")] {
            if !roots.contains(&path) {
                roots.push(path);
            }
        }
    }
    roots
}

/// Resolve relative to the trusted theme root. Nix profiles can use absolute
/// links into the immutable store. Reopen only the canonical store target.
fn store_file(path: &Path) -> Option<OwnedFd> {
    let target = path.canonicalize().ok()?;
    if !target.starts_with("/nix/store") {
        return None;
    }
    fs::openat2(CWD, target, READ, Mode::empty(), ResolveFlags::NO_SYMLINKS).ok()
}

fn candidate(dir: &OwnedFd, root: &Path, name: &Path) -> Option<OwnedFd> {
    match fs::openat2(
        dir,
        name,
        READ,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS,
    ) {
        Ok(file) => Some(file),
        Err(rustix::io::Errno::XDEV) => store_file(&root.join(name)),
        Err(_) => None,
    }
}

fn lookup(roots: &[PathBuf], name: &str, size: u32) -> Option<Artwork> {
    let dirs: Vec<_> = roots
        .iter()
        .filter_map(|root| {
            let dir = fs::openat2(
                CWD,
                root,
                OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
                ResolveFlags::NO_MAGICLINKS,
            )
            .ok()?;
            Some((root, dir))
        })
        .collect();
    let mut sizes = [16u32, 20, 22, 24, 32, 48, 64, 96, 128, 192, 256, 512];
    sizes.sort_unstable_by_key(|&edge| (edge.abs_diff(size), edge < size));
    let file = format!("{name}.png");
    let mut attempts = 0;
    for edge in sizes {
        for section in ["apps", "status", "actions", "devices"] {
            let path = PathBuf::from(format!("hicolor/{edge}x{edge}/{section}/{file}"));
            for (root, dir) in &dirs {
                if root.ends_with("pixmaps") {
                    continue;
                }
                if let Some(fd) = candidate(dir, root, &path) {
                    if let Some(icon) = decode(fd, size) {
                        return Some(icon);
                    }
                    attempts += 1;
                    if attempts >= 3 {
                        return None;
                    }
                }
            }
        }
    }
    for (root, dir) in &dirs {
        if let Some(fd) = candidate(dir, root, Path::new(&file)) {
            if let Some(icon) = decode(fd, size) {
                return Some(icon);
            }
            attempts += 1;
            if attempts >= 3 {
                return None;
            }
        }
    }
    None
}

fn decode(fd: OwnedFd, size: u32) -> Option<Artwork> {
    let file = File::from(fd);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !(24..=MAX_BYTES).contains(&meta.len()) {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let pixels = image::decode(&bytes, MAX_SIDE, u64::from(MAX_SIDE).pow(2))?;
    Some(Artwork(Arc::new(image::thumbnail(pixels, size)?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use tiny_skia::Pixmap;

    #[test]
    fn tray_names_never_select_a_file_or_escape_a_theme() {
        for invalid in [
            "",
            ".",
            "..",
            ".hidden",
            "/tmp/test.png",
            "../probe",
            "file:///test",
            "sub/item",
            "x\0",
        ] {
            assert!(resolve(invalid, 32).is_none());
        }
        assert_eq!(
            theme_name("org.example.Console-symbolic.png"),
            Some("org.example.Console-symbolic")
        );
        assert!(resolve("valid", MAX_SIZE + 1).is_none());
    }

    #[test]
    fn private_theme_resolution_checks_size_preference_and_symlinks() {
        let root = env::temp_dir().join(format!("ses-icon-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let icons = root.join("icons");
        let app = icons.join("hicolor/48x48/apps");
        let plain = root.join("pixmaps");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir(&plain).unwrap();
        let roots = [icons, plain.clone()];
        let file = app.join("fixture.png");
        std::fs::write(&file, Pixmap::new(48, 24).unwrap().encode_png().unwrap()).unwrap();
        let fallback = plain.join("fixture.png");
        std::fs::write(
            &fallback,
            Pixmap::new(12, 24).unwrap().encode_png().unwrap(),
        )
        .unwrap();
        let image = lookup(&roots, "fixture", 32).unwrap().0;
        assert_eq!((image.width(), image.height()), (32, 16));
        assert!(resolve_application(file.to_str().unwrap(), 32).is_some());
        assert!(resolve(file.to_str().unwrap(), 32).is_none());
        symlink(&fallback, app.join("outside.png")).unwrap();
        assert!(lookup(&roots, "outside", 32).is_none());
        std::fs::remove_file(file).unwrap();
        let image = lookup(&roots, "fixture", 32).unwrap().0;
        assert_eq!((image.width(), image.height()), (12, 24));
        std::fs::write(
            &fallback,
            Pixmap::new(513, 1).unwrap().encode_png().unwrap(),
        )
        .unwrap();
        assert!(resolve_application(fallback.to_str().unwrap(), 32).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn misses_expire_and_positive_entries_do_not_pin_images() {
        let mut cache = Cache::default();
        let now = Instant::now();
        cache.put("missing", 32, None, now);
        assert!(matches!(cache.find("missing", 32, now), Some(None)));
        assert!(cache.find("missing", 32, now + RETRY).is_none());
        let icon = Artwork(Arc::new(Pixmap::new(1, 1).unwrap()));
        cache.put("found", 32, Some(&icon), now);
        assert!(matches!(cache.find("found", 32, now), Some(Some(_))));
        drop(icon);
        assert!(cache.find("found", 32, now).is_none());
        for i in 0..CACHE_LIMIT + 3 {
            cache.put(&format!("miss{i}"), 32, None, now);
        }
        assert_eq!(cache.0.len(), CACHE_LIMIT);
    }
}
