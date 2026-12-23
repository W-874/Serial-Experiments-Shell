//! Local icon resolution for worker threads. Desktop-entry paths and
//! StatusNotifier icon exports have separate trust boundaries.
mod svg;
mod theme;
use crate::{backend::Artwork, image};
use rustix::fs::{self, CWD, Mode, OFlags, ResolveFlags};
use std::{
    collections::VecDeque,
    env,
    fs::File,
    io::Read,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};

const MAX_BYTES: u64 = 1024 * 1024;
// Some desktop bundles ship a single 1024+ px source even in smaller
// nominal directories. Runtime exports have a separate, tighter bound.
const MAX_SIDE: u32 = 2048;
const RUNTIME_SIDE: u32 = 1024;
const MAX_SIZE: u32 = 128;
const CACHE_LIMIT: usize = 128;
pub(crate) const RETRY: Duration = Duration::from_secs(15);
const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

pub(crate) fn symbolic(name: &str) -> bool {
    Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(theme_name)
        .is_some_and(|s| s.ends_with("-symbolic"))
}

pub(crate) fn theme_name(name: &str) -> Option<&str> {
    let stem = name
        .strip_suffix(".png")
        .or_else(|| name.strip_suffix(".svg"))
        .unwrap_or(name);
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
    pixels: Option<Weak<crate::backend::Pixels>>,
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
    let found = theme::lookup(name, size);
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
        || !matches!(path.extension()?.to_str()?, "png" | "jpg" | "jpeg" | "svg")
    {
        return None;
    }
    let file = fs::openat2(CWD, path, READ, Mode::empty(), ResolveFlags::NO_SYMLINKS)
        .ok()
        .or_else(|| store_file(path))?;
    decode(file, size)
}

/// Some SNI clients (notably tray-icon) export a PNG under the user's
/// runtime directory. Never treat an arbitrary D-Bus string as a path.
fn runtime_export<'a>(name: &'a str, runtime: &Path) -> Option<&'a str> {
    let path = Path::new(name);
    if !runtime.is_absolute() || name.len() > 4096 || path.parent()? != runtime.join("tray-icon") {
        return None;
    }
    let leaf = path.file_name()?.to_str()?;
    if !leaf.ends_with(".png") || !leaf.starts_with("tray-icon-") {
        return None;
    }
    theme_name(leaf)?;
    Some(name)
}

fn exported(name: &str, cache: &Path) -> bool {
    let path = Path::new(name);
    let Some(rest) = path.strip_prefix(cache).ok().and_then(Path::to_str) else {
        return false;
    };
    let mut parts = rest.split('/');
    matches!((parts.next(),parts.next(),parts.next(),parts.next()),(Some(app),Some("tray-icon"),Some(file),None)
        if theme_name(app).is_some() && theme_name(file).is_some() && file.ends_with(".png"))
}

fn icon_root(path: &Path) -> Option<(PathBuf, PathBuf)> {
    if !path.is_absolute()
        || path
            .components()
            .any(|p| p == std::path::Component::ParentDir)
    {
        return None;
    }
    roots()
        .into_iter()
        .find_map(|root| Some((root.clone(), path.strip_prefix(&root).ok()?.into())))
}

pub(crate) fn tray_name(name: &str) -> Option<&str> {
    if let Some(key) = theme_name(name) {
        return Some(key);
    }
    if name.len() > 4096 || !Path::new(name).is_absolute() || name.chars().any(char::is_control) {
        return None;
    }
    let cache = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
    if cache.is_some_and(|p| exported(name, &p))
        || (matches!(Path::new(name).extension()?.to_str()?, "png" | "svg")
            && icon_root(Path::new(name)).is_some())
    {
        return Some(name);
    }
    runtime_export(name, Path::new(&env::var_os("XDG_RUNTIME_DIR")?))
}

pub(crate) fn resolve_tray(name: &str, size: u32) -> Option<Artwork> {
    let path = Path::new(name);
    if !path.is_absolute() {
        return resolve(name, size);
    }
    tray_name(name)?;
    if let Some((root, rel)) = icon_root(path) {
        let dir = fs::open(&root, OFlags::DIRECTORY | READ, Mode::empty()).ok()?;
        return decode(candidate(&dir, &root, &rel)?, size);
    }
    runtime_png(path, size)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TraySources {
    pub theme: String,
    pub id: String,
    pub normal: String,
    pub overlay: Option<Artwork>,
    pub overlay_name: String,
}

impl TraySources {
    fn lookup(&self, name: &str) -> Option<Artwork> {
        let key = theme_name(name);
        if let Some(key) = key
            && let Some((root, rel)) = icon_root(Path::new(&self.theme))
            && let Ok(dir) = fs::open(&root, OFlags::DIRECTORY | READ, Mode::empty())
        {
            for suffix in ["png", "svg"] {
                if let Some(image) = candidate(&dir, &root, &rel.join(format!("{key}.{suffix}")))
                    .and_then(|f| decode(f, 32))
                {
                    return Some(image);
                }
            }
        }
        resolve_tray(name, 32)
    }
    fn desktop(&self) -> Option<Artwork> {
        let id = theme_name(&self.id)?.trim_end_matches(".desktop");
        for base in crate::data_dirs() {
            let dir = base.join("applications");
            let Ok(fd) = fs::open(&dir, OFlags::DIRECTORY | READ, Mode::empty()) else {
                continue;
            };
            let Some(file) = candidate(&fd, &dir, Path::new(&format!("{id}.desktop"))) else {
                continue;
            };
            let bytes = read(File::from(file))?;
            let mut entry = false;
            for line in std::str::from_utf8(&bytes).ok()?.lines() {
                if line.starts_with('[') {
                    entry = line == "[Desktop Entry]"
                }
                if entry && let Some(icon) = line.strip_prefix("Icon=") {
                    return resolve_tray(icon.trim(), 32);
                }
            }
            break;
        }
        None
    }
    pub fn resolve(&self, name: &str, pixmap: Option<Artwork>) -> Option<Artwork> {
        let base = self
            .lookup(name)
            .or(pixmap)
            .or_else(|| self.lookup(&self.normal))
            .or_else(|| self.desktop())?;
        let Some(overlay) = self
            .lookup(&self.overlay_name)
            .or_else(|| self.overlay.clone())
        else {
            return Some(base);
        };
        let mut image = base.pixels().clone();
        let overlay = overlay.pixels();
        let transform = tiny_skia::Transform::from_scale(
            image.width() as f32 / overlay.width() as f32,
            image.height() as f32 / overlay.height() as f32,
        );
        image.draw_pixmap(
            0,
            0,
            overlay.as_ref(),
            &tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bilinear,
                ..Default::default()
            },
            transform,
            None,
        );
        Some(Artwork::new(image))
    }
}

fn runtime_png(path: &Path, size: u32) -> Option<Artwork> {
    if !(1..=MAX_SIZE).contains(&size) {
        return None;
    }
    let file = fs::openat2(CWD, path, READ, Mode::empty(), ResolveFlags::NO_SYMLINKS).ok()?;
    let file = File::from(file);
    let meta = file.metadata().ok()?;
    if meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o022 != 0
        || meta.nlink() != 1
    {
        return None;
    }
    let data = read(file)?;
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    raster(&data, size, RUNTIME_SIDE)
}

fn roots() -> Vec<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let mut roots = Vec::new();
    if let Some(home) = home {
        roots.push(home.join(".icons"));
    }
    for base in crate::data_dirs() {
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

#[cfg(test)]
fn lookup(roots: &[PathBuf], name: &str, size: u32) -> Option<Artwork> {
    theme::Catalog::new(roots, "hicolor").lookup(name, size)
}

fn read(file: File) -> Option<Vec<u8>> {
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !(24..=MAX_BYTES).contains(&meta.len()) {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    Some(bytes)
}

fn decode(fd: OwnedFd, size: u32) -> Option<Artwork> {
    let bytes = read(File::from(fd))?;
    if bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xff\xd8") {
        raster(&bytes, size, MAX_SIDE)
    } else {
        Some(Artwork::new(svg::rasterize(&bytes, size)?))
    }
}

fn raster(bytes: &[u8], size: u32, limit: u32) -> Option<Artwork> {
    let pixels = image::decode(bytes, limit, u64::from(limit).pow(2))?;
    Some(Artwork::new(image::thumbnail(pixels, size)?))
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
            Pixmap::new(MAX_SIDE + 1, 1).unwrap().encode_png().unwrap(),
        )
        .unwrap();
        assert!(resolve_application(fallback.to_str().unwrap(), 32).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn status_notifier_exports_only_allow_private_png_files_below_tray_icon() {
        let root = env::temp_dir().join(format!("ses-runtime-icon-{}", std::process::id()));
        let dir = root.join("tray-icon");
        std::fs::create_dir_all(&dir).unwrap();
        let export = dir.join("tray-icon-client-5.png");
        let name = export.to_str().unwrap();
        assert_eq!(runtime_export(name, &root), Some(name));
        for invalid in [
            "other/tray-icon-client.png",
            "tray-icon/private.png",
            "tray-icon/tray-icon-a.svg",
            "tray-icon/../tray-icon-client.png",
            "tray-icon/nested/tray-icon-client.png",
        ] {
            assert!(runtime_export(root.join(invalid).to_str().unwrap(), &root).is_none());
        }
        let png = Pixmap::new(256, 256).unwrap().encode_png().unwrap();
        std::fs::write(&export, &png).unwrap();
        assert!(runtime_png(&export, 32).is_some());
        std::fs::hard_link(&export, dir.join("another")).unwrap();
        assert!(runtime_png(&export, 32).is_none());
        std::fs::remove_file(&export).unwrap();
        symlink(dir.join("another"), &export).unwrap();
        assert!(runtime_png(&export, 32).is_none());
        std::fs::remove_file(&export).unwrap();
        std::fs::write(&export, Pixmap::new(1025, 1).unwrap().encode_png().unwrap()).unwrap();
        assert!(runtime_png(&export, 32).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn themed_svg_inheritance_cycles_scale_and_unindexed_png_fallback() {
        let root = env::temp_dir().join(format!("ses-svg-icon-{}", std::process::id()));
        let parent = root.join("Parent");
        let child = root.join("Child");
        for dir in [&parent, &child] {
            std::fs::create_dir_all(dir.join("small/status")).unwrap();
            std::fs::create_dir_all(dir.join("large/status")).unwrap();
            let inherits = if *dir == child { "Parent" } else { "Child" };
            std::fs::write(dir.join("index.theme"),format!(
                "[Icon Theme]\nInherits={inherits},hicolor\nDirectories=small/status,../outside\nScaledDirectories=large/status\n[small/status]\nSize=16\nType=Fixed\n[large/status]\nSize=16\nScale=2\nType=Fixed\n")).unwrap();
        }
        let app = parent.join("large/status/fixture.svg");
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><rect width="64" height="32" fill="#204060"/></svg>"##;
        std::fs::write(&app, svg).unwrap();
        std::fs::write(
            parent.join("small/status/fixture.png"),
            Pixmap::new(16, 16).unwrap().encode_png().unwrap(),
        )
        .unwrap();
        let fallback = root.join("hicolor/24x24/apps");
        std::fs::create_dir_all(&fallback).unwrap();
        std::fs::write(
            fallback.join("other.png"),
            Pixmap::new(24, 24).unwrap().encode_png().unwrap(),
        )
        .unwrap();
        let catalog = theme::Catalog::new(std::slice::from_ref(&root), "Child");
        assert_eq!(theme_name("fixture.svg"), Some("fixture"));
        let large = catalog.lookup("fixture", 32).unwrap().0;
        assert_eq!((large.width(), large.height()), (32, 16));
        assert_eq!(catalog.lookup("fixture", 16).unwrap().0.height(), 16);
        assert_eq!(catalog.lookup("other", 32).unwrap().0.width(), 24);
        assert!(resolve_application(app.to_str().unwrap(), 32).is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "reads local desktop entries and icons, reports only totals"]
    fn local_icon_coverage() {
        let index = crate::launcher::Index::load(&crate::launcher::Settings {
            history: false,
            terminal: Vec::new(),
        });
        let names: Vec<_> = index
            .entries
            .iter()
            .filter_map(|entry| entry.icon.as_deref())
            .collect();
        let found = names
            .iter()
            .filter(|name| resolve_application(name, 40).is_some())
            .count();
        eprintln!(
            "Launcher entries {}, with Icon {}, resolved {}",
            index.entries.len(),
            names.len(),
            found
        );
    }

    #[test]
    fn misses_expire_and_positive_entries_do_not_pin_images() {
        let mut cache = Cache::default();
        let now = Instant::now();
        cache.put("missing", 32, None, now);
        assert!(matches!(cache.find("missing", 32, now), Some(None)));
        assert!(cache.find("missing", 32, now + RETRY).is_none());
        let icon = Artwork::new(Pixmap::new(1, 1).unwrap());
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
