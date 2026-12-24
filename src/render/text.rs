//! One font database, one glyph mask cache and a bounded set of shaped labels
//! for the entire process. Colors are deliberately absent from all cache keys.
use super::{Align, Icon};
use crate::cache::Cache;
use crate::config::{Color, Theme};
use crate::layout::{INDICATOR_GAP, INDICATOR_ICON, Rect};
use cosmic_text::{
    Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Metrics, PhysicalGlyph, Shaping,
    SwashCache, SwashContent, SwashImage, Wrap, fontdb,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use unicode_segmentation::UnicodeSegmentation;

pub enum Label<'a> {
    Text(&'a str, Align),
    Icon(Icon),
    Indicator(Icon, u8),
}

#[derive(Hash, Eq, PartialEq)]
enum Key {
    Text(String, u32, i32),
    Icon(Icon, u32),
    Indicator(Icon, u8, u32, i32),
}

struct Line {
    glyphs: Vec<PhysicalGlyph>,
    width: i32,
    baseline: i32,
}

struct Masks {
    scaler: SwashCache,
    images: Cache<CacheKey, Option<SwashImage>>,
}
impl Masks {
    fn get_image(
        &mut self,
        system: &mut FontSystem,
        key: CacheKey,
    ) -> std::borrow::Cow<'_, Option<SwashImage>> {
        use std::borrow::Cow;
        if self.images.peek(&key).is_some() {
            return Cow::Borrowed(self.images.get(&key));
        }
        let image = self.scaler.get_image_uncached(system, key);
        let bytes = image.as_ref().map_or(0, |i| i.data.capacity());
        match self.images.insert(key, image, bytes) {
            Ok(img) => Cow::Borrowed(img),
            Err(img) => Cow::Owned(img),
        }
    }
}

pub struct Fonts {
    system: FontSystem,
    masks: Masks,
    lines: Cache<Key, Line>,
    family: String,
    symbols: Option<String>,
}

// One resolver must not occupy the reload worker indefinitely. Wait for
// just this child; no process-wide reaper or periodic idle wakeups.
fn resolver_finished(child: &mut Child) -> bool {
    use rustix::{
        event::{PollFd, PollFlags, Timespec, poll},
        process::{Pid, PidfdFlags, pidfd_open},
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    let fd = pidfd_open(Pid::from_child(child), PidfdFlags::empty()).ok();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Err(_) => return false,
            Ok(None) => {}
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        if let Some(fd) = &fd {
            let timeout = Timespec::try_from(left).unwrap();
            if let Err(err) = poll(&mut [PollFd::new(fd, PollFlags::IN)], Some(&timeout))
                && err != rustix::io::Errno::INTR
            {
                return false;
            }
        } else {
            // Kernels or sandboxes without pidfds. Only while matching.
            std::thread::sleep(left.min(Duration::from_millis(20)));
        }
    }
}

fn resolve(family: &str, default: &str, env: &str) -> Option<PathBuf> {
    if Path::new(family).is_absolute() {
        return Path::new(family).is_file().then(|| family.into());
    }
    if family == default
        && let Some(path) = std::env::var_os(env)
    {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    // Ask the user's Fontconfig for one installed face, not the entire
    // collection. The package has no font assets or hard-coded store paths.
    use rustix::fs::{OFlags, fcntl_setfl};
    let mut child = Command::new("fc-match")
        .args(["--format=%{file}", "--", family])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let complete = resolver_finished(&mut child);
    if !complete {
        let _ = child.kill();
    }
    if !child.wait().ok()?.success() || !complete {
        return None;
    }
    // A path fits in a pipe. A broken wrapper may leave the pipe open or
    // return excess output, neither of which should block the next reload.
    let pipe = child.stdout.take()?;
    fcntl_setfl(&pipe, OFlags::NONBLOCK).ok()?;
    let mut bytes = Vec::new();
    pipe.take(4097).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 4096 {
        return None;
    }
    let path = PathBuf::from(String::from_utf8(bytes).ok()?);
    path.is_file().then_some(path)
}

fn load(
    db: &mut fontdb::Database,
    family: &str,
    default: &str,
    env: &str,
    exact: bool,
) -> Option<String> {
    let path = resolve(family, default, env)?;
    let explicit = Path::new(family).is_absolute();
    let requested = if explicit { default } else { family };
    let ids = db.load_font_source(fontdb::Source::File(path));
    let matched = ids.iter().copied().find(|&id| {
        db.face(id).is_some_and(|f| {
            f.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(requested))
        })
    });
    let selected = matched.or_else(|| (explicit || !exact).then(|| ids.first().copied()).flatten());
    // TTC collections can contain many region variants. Keep only the selected face.
    for id in ids {
        if Some(id) != selected {
            db.remove_face(id);
        }
    }
    Some(db.face(selected?)?.families.first()?.0.clone())
}

impl Fonts {
    pub fn new(theme: &Theme, icons: bool) -> Result<Self, String> {
        let mut db = fontdb::Database::new();
        let family = load(&mut db, &theme.font, "JetBrains Mono", "SES_FONT", false)
            .or_else(|| {
                load(
                    &mut db,
                    "JetBrains Mono",
                    "JetBrains Mono",
                    "SES_FONT",
                    false,
                )
            })
            .ok_or("missing text font; declare an installed theme.font or an absolute font path")?;
        db.set_monospace_family(&family);
        if load(
            &mut db,
            &theme.cjk_font,
            "Noto Sans CJK SC",
            "SES_CJK_FONT",
            true,
        )
        .is_none()
        {
            let _ = load(
                &mut db,
                "Noto Sans CJK SC",
                "Noto Sans CJK SC",
                "SES_CJK_FONT",
                true,
            )
            .or_else(|| load(&mut db, "Source Han Sans SC", "", "", true));
        }
        let symbols = if icons {
            load(
                &mut db,
                &theme.icon_font,
                "JetBrainsMono Nerd Font",
                "SES_ICON_FONT",
                true,
            )
            .or_else(|| {
                load(
                    &mut db,
                    "JetBrainsMono Nerd Font",
                    "JetBrainsMono Nerd Font",
                    "SES_ICON_FONT",
                    true,
                )
            })
        } else {
            None
        };
        Ok(Self::from_database(db, family, symbols))
    }

    pub(super) fn embedded(bytes: &'static [u8]) -> Option<Self> {
        let mut db = fontdb::Database::new();
        db.load_font_data(bytes.to_vec());
        let family = db.faces().next()?.families.first()?.0.clone();
        db.set_monospace_family(&family);
        Some(Self::from_database(db, family, None))
    }

    fn from_database(db: fontdb::Database, family: String, symbols: Option<String>) -> Self {
        let system = FontSystem::new_with_locale_and_db("zh-CN".into(), db);
        Self {
            system,
            masks: Masks {
                scaler: SwashCache::new(),
                images: Cache::new(2048, 4 * 1024 * 1024),
            },
            lines: Cache::new(512, 1024 * 1024),
            family,
            symbols,
        }
    }
    // Payload only. Excludes font files, shaper internals and hash buckets.
    pub fn cache_bytes(&self) -> usize {
        self.lines.bytes() + self.masks.images.bytes()
    }
    pub fn glyphs(&self) -> usize {
        self.masks.images.len()
    }

    pub(super) fn measure(&mut self, text: &str, size: u8) -> i32 {
        self.shape(text, f32::from(size), false).width
    }

    fn shape(&mut self, s: &str, px: f32, icon: bool) -> Line {
        let family = if icon {
            self.symbols.as_ref().unwrap_or(&self.family)
        } else {
            &self.family
        };
        let mut buf = Buffer::new_empty(Metrics::new(px, px * 1.5));
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .cache_key_flags(CacheKeyFlags::DISABLE_HINTING);
        buf.set_wrap(Wrap::None);
        buf.set_text(s, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.system, false);
        let mut out = Line {
            glyphs: Vec::new(),
            width: 0,
            baseline: (px * 0.36).round() as i32,
        };
        if let Some(run) = buf.layout_runs().next() {
            out.width = run.line_w.round() as i32;
            out.glyphs = run
                .glyphs
                .iter()
                .map(|g| g.physical((0., 0.), 1.))
                .collect();
        }
        out
    }

    fn fit(&mut self, s: &str, px: f32, limit: i32) -> Line {
        let full = self.shape(s, px, false);
        if full.width <= limit {
            return full;
        }
        let mut best = self.shape("…", px, false);
        let stops = s.grapheme_indices(true).map(|(i, _)| i).collect::<Vec<_>>();
        let (mut lo, mut hi) = (0, stops.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            // The candidate may contain a clipboard preview or search query.
            let candidate = zeroize::Zeroizing::new(format!("{}…", &s[..stops[mid]]));
            let part = self.shape(&candidate, px, false);
            if part.width <= limit {
                best = part;
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        best
    }

    fn icon_line(&mut self, icon: Icon, px: f32) -> Line {
        let (ch, short) = icon.symbol();
        if self.symbols.is_some() {
            let s = ch.to_string();
            let mut line = self.shape(&s, px, true);
            // Infer the physical em from the ink extent, then align to the
            // resulting mask. A proportional glyph never moves the hit target.
            for pass in 0..2 {
                let Some(g) = line.glyphs.first_mut() else {
                    break;
                };
                if g.cache_key.glyph_id == 0 {
                    break;
                }
                let image = self.masks.get_image(&mut self.system, g.cache_key);
                let Some(mask) = image.as_ref() else {
                    break;
                };
                let p = mask.placement;
                let dim = p.width.max(p.height) as f32;
                if dim <= 0. {
                    break;
                }
                if pass == 0 && (dim - px).abs() >= 1. {
                    line = self.shape(&s, px * (px / dim).clamp(0.45, 2.4), true);
                    continue;
                }
                g.x = -p.left;
                g.y = 0;
                line.width = p.width as i32;
                line.baseline = p.top - p.height as i32 / 2;
                return line;
            }
        }
        self.shape(short, (px * 0.68).clamp(7., 32.), false)
    }

    // Measure the actual ink, including the short-label fallback. Align both
    // parts to the same vertical center and center the pair within its hit area.
    fn center_ink(&mut self, line: &mut Line) {
        let bounds = line
            .glyphs
            .iter()
            .filter_map(|g| {
                let p = self
                    .masks
                    .get_image(&mut self.system, g.cache_key)
                    .as_ref()
                    .as_ref()?
                    .placement;
                (p.width > 0 && p.height > 0)
                    .then(|| Rect::new(g.x + p.left, g.y - p.top, p.width as i32, p.height as i32))
            })
            .reduce(Rect::union);
        if let Some(bounds) = bounds {
            for g in &mut line.glyphs {
                g.x -= bounds.x;
                g.y -= bounds.cy();
            }
            line.baseline = 0;
            line.width = bounds.w;
        }
    }

    fn indicator(&mut self, icon: Icon, value: u8, scale: f32, limit: i32) -> Line {
        let mut line = self.icon_line(icon, INDICATOR_ICON as f32 * scale);
        self.center_ink(&mut line);
        let offset = line.width + (INDICATOR_GAP as f32 * scale).round() as i32;
        let mut text = self.fit(&format!("{value}%"), 12. * scale, limit - offset);
        self.center_ink(&mut text);
        for g in &mut text.glyphs {
            g.x += offset;
        }
        line.width = offset + text.width;
        line.glyphs.extend(text.glyphs);
        line
    }

    pub fn draw(
        &mut self,
        image: &mut Pixmap,
        rect: Rect,
        label: Label<'_>,
        px: f32,
        color: Color,
        private: bool,
    ) {
        // Clipboard previews and private search queries must not outlive
        // their display list as string keys in the shared glyph-line cache.
        let temporary;
        let (line, align) = if private && let Label::Text(text, align) = label {
            temporary = self.fit(text, px, rect.w);
            (&temporary, align)
        } else {
            let (key, align) = match label {
                Label::Text(s, a) => (Key::Text(s.to_owned(), px.to_bits(), rect.w), a),
                Label::Icon(i) => (Key::Icon(i, px.to_bits()), Align::Center),
                Label::Indicator(i, n) => {
                    (Key::Indicator(i, n, px.to_bits(), rect.w), Align::Center)
                }
            };
            let line = if self.lines.peek(&key).is_some() {
                self.lines.get(&key)
            } else {
                let line = match label {
                    Label::Text(s, _) => self.fit(s, px, rect.w),
                    Label::Icon(icon) => self.icon_line(icon, px),
                    Label::Indicator(i, n) => self.indicator(i, n, px, rect.w),
                };
                let bytes = line.glyphs.capacity() * size_of::<PhysicalGlyph>()
                    + match &key {
                        Key::Text(s, ..) => s.capacity(),
                        _ => 0,
                    };
                match self.lines.insert(key, line, bytes) {
                    Ok(line) => line,
                    Err(line) => {
                        temporary = line;
                        &temporary
                    }
                }
            };
            (line, align)
        };
        let x = match align {
            Align::Left => rect.x,
            Align::Right => rect.x + rect.w - line.width,
            Align::Center => rect.cx() - line.width / 2,
        };
        let y = rect.cy() + line.baseline;
        let stride = image.width() as usize * 4;
        let Some(clip) =
            rect.intersect(Rect::new(0, 0, image.width() as i32, image.height() as i32))
        else {
            return;
        };
        let pixels = image.data_mut();
        let rgb = color.rgb();
        for g in &line.glyphs {
            let image = self.masks.get_image(&mut self.system, g.cache_key);
            let Some(mask) = image.as_ref() else {
                continue;
            };
            let p = mask.placement;
            let r = Rect::new(
                x + g.x + p.left,
                y + g.y - p.top,
                p.width as i32,
                p.height as i32,
            );
            let Some(area) = r.intersect(clip) else {
                continue;
            };
            for row in area.y..area.y + area.h {
                let offset = row as usize * stride + area.x as usize * 4;
                let first = ((row - r.y) * r.w + area.x - r.x) as usize;
                for (i, dst) in pixels[offset..offset + area.w as usize * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .enumerate()
                {
                    let idx = first + i;
                    let alpha = match mask.content {
                        SwashContent::Mask => mask.data[idx],
                        SwashContent::Color => mask.data[idx * 4 + 3],
                        SwashContent::SubpixelMask => continue,
                    } as u32;
                    if alpha == 0 {
                        continue;
                    }
                    for j in 0..3 {
                        dst[j] =
                            ((u32::from(rgb[j]) * alpha + u32::from(dst[j]) * (255 - alpha) + 127)
                                / 255) as u8;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_uses_the_pinned_patched_jetbrains_face() {
        if std::env::var_os("SES_ICON_FONT").is_none() {
            assert!(std::env::var_os("SES_VERIFY_GOLDENS").is_none());
            return;
        }
        let mut fonts = Fonts::new(&Theme::default(), true).unwrap();
        assert_eq!(fonts.symbols.as_deref(), Some("JetBrainsMono Nerd Font"));
        for icon in [
            Icon::Launcher,
            Icon::Bluetooth,
            Icon::BluetoothOff,
            Icon::Ethernet,
            Icon::Network,
            Icon::Offline,
            Icon::Wifi,
            Icon::WifiOff,
            Icon::Volume,
            Icon::Mute,
            Icon::Sun,
            Icon::Battery,
            Icon::Controls,
            Icon::Power,
            Icon::Left,
            Icon::Right,
            Icon::Check,
            Icon::Refresh,
            Icon::Lock,
            Icon::Headphones,
            Icon::Phone,
            Icon::Keyboard,
            Icon::Monitor,
            Icon::Mic,
            Icon::MicOff,
            Icon::Moon,
            Icon::Logout,
            Icon::Restart,
            Icon::Bolt,
            Icon::Prev,
            Icon::Next,
            Icon::Album,
            Icon::Play,
            Icon::Pause,
            Icon::Bell,
            Icon::BellOff,
            Icon::Delete,
            Icon::Terminal,
            Icon::Tray,
            Icon::Share,
            Icon::Close,
            Icon::Info,
            Icon::On,
            Icon::Off,
            Icon::Workspace,
            Icon::Active,
        ] {
            for size in [16., 20., 32., 40.] {
                let line = fonts.icon_line(icon, size);
                assert_eq!(line.glyphs.len(), 1, "{icon:?}");
                let key = line.glyphs[0].cache_key;
                assert_ne!(key.glyph_id, 0, "{icon:?}");
                let family = &fonts.system.db().face(key.font_id).unwrap().families[0].0;
                assert_eq!(family, "JetBrainsMono Nerd Font", "{icon:?}");
                let image = fonts.masks.get_image(&mut fonts.system, key);
                let mask = image.as_ref().as_ref().unwrap();
                let d = mask.placement.width.max(mask.placement.height) as f32;
                assert!((d - size).abs() <= 2., "{icon:?} {d} vs {size}");
            }
        }
    }

    #[test]
    fn clipped_private_labels_never_enter_the_text_cache() {
        if std::env::var_os("SES_FONT").is_none() {
            assert!(std::env::var_os("SES_VERIFY_GOLDENS").is_none());
            return;
        }
        let mut fonts = Fonts::new(&Theme::default(), false).unwrap();
        let mut image = Pixmap::new(48, 24).unwrap();
        for private in [false, true] {
            let text = if private {
                "合成剪贴板 NARROW"
            } else {
                "public"
            };
            fonts.draw(
                &mut image,
                Rect::new(0, 0, 48, 24),
                Label::Text(text, Align::Left),
                14.,
                Color(0xffffff),
                private,
            );
            assert_eq!(fonts.lines.len(), 1);
            assert!(
                matches!(fonts.lines.keys().next(), Some(Key::Text(key, ..)) if key == "public")
            );
        }
    }

    #[test]
    fn ellipsis_stops_at_a_grapheme_and_cjk_falls_back() {
        if std::env::var_os("SES_CJK_FONT").is_none() {
            assert!(std::env::var_os("SES_VERIFY_GOLDENS").is_none());
            return;
        }
        let mut f = Fonts::new(&Theme::default(), false).unwrap();
        for text in ["混排 A", "e\u{301}", "👩‍💻", "标点，。"] {
            let width = f.measure(text, 15) as f32;
            for scale in [1., 1.25, 1.5, 2.] {
                let physical = f.shape(text, 15. * scale, false).width as f32;
                assert!((physical - width * scale).abs() <= 2.);
            }
        }
        assert_eq!(f.lines.len(), 0);
        let mixed = f.shape("a中b", 14., false);
        assert_eq!(mixed.glyphs.len(), 3);
        assert_ne!(mixed.glyphs[1].cache_key.glyph_id, 0);
        assert_ne!(
            mixed.glyphs[0].cache_key.font_id,
            mixed.glyphs[1].cache_key.font_id
        );
        let target = f.shape("Ae\u{301}…", 14., false);
        let clipped = f.fit("Ae\u{301}家庭网络", 14., target.width);
        let glyphs = |s: &Line| s.glyphs.iter().map(|g| g.cache_key).collect::<Vec<_>>();
        assert_eq!(glyphs(&target), glyphs(&clipped));
    }
}
