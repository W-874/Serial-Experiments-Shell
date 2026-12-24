//! A small display list shared by offline rendering and Wayland. All dimensions
//! are logical pixels until rasterization. No dimensions depend on icon advance.
mod icon;

thread_local! {
    pub(crate) static SCENES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    pub(crate) static DRAWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
mod text;
use crate::layout::Rect;
use crate::{
    backend::Artwork,
    config::{Color, Theme, WallpaperMode},
};
pub use icon::Icon;
use std::sync::Arc;
use tiny_skia::{FilterQuality, Paint, Pixmap, PixmapPaint, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    Fill,
    Cover(Option<Artwork>, bool),
    Wallpaper(Artwork, WallpaperMode),
    Text(String, u8, Align),
    Icon(Icon, u8),
    Indicator(Icon, u8),
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Primitive {
    rect: Rect,
    color: Color,
    shape: Shape,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Scene {
    pub w: i32,
    pub h: i32,
    pub background: Color,
    ops: Vec<Primitive>,
    pub(crate) private: bool,
    /// Local logical coordinates, including nested headers and viewport scrolling.
    pub(crate) search_field: Option<Rect>,
}

impl std::fmt::Debug for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut view = f.debug_struct("Scene");
        view.field("w", &self.w)
            .field("h", &self.h)
            .field("background", &self.background);
        if self.private {
            view.field("private", &true).finish_non_exhaustive()
        } else {
            view.field("ops", &self.ops).finish()
        }
    }
}
impl Drop for Scene {
    fn drop(&mut self) {
        if self.private {
            use zeroize::Zeroize;
            for op in &mut self.ops {
                if let Shape::Text(text, ..) = &mut op.shape {
                    text.zeroize();
                }
            }
        }
    }
}

impl Scene {
    pub fn new(w: i32, h: i32, background: Color) -> Self {
        SCENES.set(SCENES.get() + 1);
        Self {
            w,
            h,
            background,
            ops: vec![],
            private: false,
            search_field: None,
        }
    }
    pub fn fill(&mut self, rect: Rect, color: Color) {
        if rect.w > 0 && rect.h > 0 {
            self.ops.push(Primitive {
                rect,
                color,
                shape: Shape::Fill,
            });
        }
    }
    pub(crate) fn matches_wallpaper(
        &self,
        size: Rect,
        color: Color,
        image: Option<&Artwork>,
        mode: WallpaperMode,
    ) -> bool {
        self.bounds() == size
            && self.background == color
            && match (image, &self.ops[..]) {
                (None, []) => true,
                (
                    Some(art),
                    [
                        Primitive {
                            shape: Shape::Wallpaper(old, fit),
                            ..
                        },
                    ],
                ) => art == old && *fit == mode,
                _ => false,
            }
    }
    /// Avoid retaining visible authentication prompts in the normal line cache.
    pub fn mark_private(&mut self) {
        self.private = true;
    }
    pub fn backdrop(&mut self, image: Artwork) {
        self.ops.insert(
            0,
            Primitive {
                rect: self.bounds(),
                color: self.background,
                shape: Shape::Wallpaper(image, WallpaperMode::Fill),
            },
        );
    }
    pub(crate) fn wallpaper(&mut self, image: Artwork, mode: WallpaperMode) {
        self.ops.push(Primitive {
            rect: self.bounds(),
            color: self.background,
            shape: Shape::Wallpaper(image, mode),
        });
    }
    pub(crate) fn cover(&mut self, rect: Rect, pixels: Option<Artwork>) {
        self.ops.push(Primitive {
            rect,
            color: self.background,
            shape: Shape::Cover(pixels, false),
        });
    }
    pub(crate) fn app_icon(&mut self, rect: Rect, art: &Artwork, name: &str, color: Color) {
        if crate::icons::symbolic(name) {
            self.ops.push(Primitive {
                rect,
                color,
                shape: Shape::Cover(Some(art.clone()), true),
            });
        } else {
            self.cover(rect, Some(art.clone()));
        }
    }
    pub fn text(
        &mut self,
        rect: Rect,
        label: impl Into<String>,
        size: u8,
        color: Color,
        align: Align,
    ) {
        if rect.w > 0 && rect.h > 0 {
            self.ops.push(Primitive {
                rect,
                color,
                shape: Shape::Text(label.into(), size, align),
            });
        }
    }
    pub(crate) fn indicator(&mut self, rect: Rect, icon: Icon, percent: u8, color: Color) {
        self.ops.push(Primitive {
            rect,
            color,
            shape: Shape::Indicator(icon, percent),
        });
    }
    pub fn icon(&mut self, cx: i32, cy: i32, icon: Icon, size: u8, color: Color) {
        let d = i32::from(size) + 4;
        self.ops.push(Primitive {
            rect: Rect::new(cx - d / 2, cy - d / 2, d, d),
            color,
            shape: Shape::Icon(icon, size),
        });
    }
    pub(crate) fn uses_fallback(&self) -> bool {
        self.ops
            .iter()
            .any(|op| matches!(op.shape, Shape::Cover(None, _)))
    }
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }
    /// Include erased ink as well as new ink. Match the two unchanged ends
    /// so inserting a hover rectangle doesn't damage all subsequent rows.
    pub fn damage(&self, previous: &Self) -> Option<Rect> {
        if self.private != previous.private
            || (self.w, self.h, self.background) != (previous.w, previous.h, previous.background)
        {
            return Some(self.bounds());
        }
        let prefix = self
            .ops
            .iter()
            .zip(&previous.ops)
            .take_while(|(a, b)| a == b)
            .count();
        let (new, old) = (&self.ops[prefix..], &previous.ops[prefix..]);
        let suffix = new
            .iter()
            .rev()
            .zip(old.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let damage = new[..new.len() - suffix]
            .iter()
            .chain(&old[..old.len() - suffix])
            .map(|op| op.rect)
            .reduce(Rect::union)?;
        damage.intersect(self.bounds())
    }

    pub fn append(&mut self, other: &Self, x: i32, y: i32) {
        self.private |= other.private;
        self.fill(Rect::new(x, y, other.w, other.h), other.background);
        self.ops.extend(other.ops.iter().cloned().map(|mut op| {
            op.rect = op.rect.translate(x, y);
            op
        }));
    }
    pub fn translate(&mut self, dx: i32, dy: i32) {
        self.search_field = self.search_field.map(|r| r.translate(dx, dy));
        for op in &mut self.ops {
            op.rect = op.rect.translate(dx, dy);
        }
    }
}

fn draw_wallpaper(image: &mut Pixmap, bounds: Rect, source: &Pixmap, mode: WallpaperMode) {
    let (w, h) = (source.width() as f32, source.height() as f32);
    let (dw, dh) = (bounds.w as f32, bounds.h as f32);
    let scale = match mode {
        WallpaperMode::Solid => return,
        WallpaperMode::Fill => (dw / w).max(dh / h),
        WallpaperMode::Fit => (dw / w).min(dh / h),
        WallpaperMode::Center => 1.,
        WallpaperMode::Tile => {
            let paint = Paint {
                shader: tiny_skia::Pattern::new(
                    source.as_ref(),
                    tiny_skia::SpreadMode::Repeat,
                    FilterQuality::Nearest,
                    1.,
                    Transform::from_translate(bounds.x as f32, bounds.y as f32),
                ),
                anti_alias: false,
                ..Default::default()
            };
            let rect =
                tiny_skia::Rect::from_xywh(0., 0., image.width() as f32, image.height() as f32)
                    .unwrap();
            image.fill_rect(rect, &paint, Transform::identity(), None);
            return;
        }
    };
    let (mut x, mut y) = ((dw - scale * w) * 0.5, (dh - scale * h) * 0.5);
    if mode == WallpaperMode::Center {
        x = x.floor();
        y = y.floor();
    }
    let paint = PixmapPaint {
        quality: if mode == WallpaperMode::Center {
            FilterQuality::Nearest
        } else {
            FilterQuality::Bilinear
        },
        ..Default::default()
    };
    image.draw_pixmap(
        0,
        0,
        source.as_ref(),
        &paint,
        Transform::from_row(
            scale,
            0.,
            0.,
            scale,
            x + bounds.x as f32,
            y + bounds.y as f32,
        ),
        None,
    );
}

fn tint(pixels: &Pixmap, color: Color) -> Pixmap {
    let mut copy = pixels.clone();
    let rgb = color.rgb();
    for [r, g, b, a] in copy.data_mut().as_chunks_mut::<4>().0 {
        let alpha = u16::from(*a);
        [*r, *g, *b] = rgb.map(|c| ((u16::from(c) * alpha + 127) / 255) as u8);
    }
    copy
}

fn sk(c: Color) -> tiny_skia::Color {
    let [r, g, b] = c.rgb();
    tiny_skia::Color::from_rgba8(r, g, b, 255)
}

pub(crate) fn valid_buffer(size: Rect) -> bool {
    size.w > 0 && size.h > 0 && i64::from(size.w) * i64::from(size.h) <= 32 * 1024 * 1024
}

pub fn scale_rect(rect: Rect, scale: f32) -> Rect {
    let px = |v: i32| (v as f32 * scale).round() as i32;
    Rect::new(
        px(rect.x),
        px(rect.y),
        px(rect.x + rect.w) - px(rect.x),
        px(rect.y + rect.h) - px(rect.y),
    )
}

/// Optional local theme fallback, used when there is no MPRIS artwork.
/// Keep the input and decoded dimensions bounded before allocating pixels.
pub fn load_cover(theme: &Theme) -> Result<Option<Pixmap>, String> {
    let Some(path) = &theme.media_cover else {
        return Ok(None);
    };
    let bytes = crate::config::local_bytes(path, 4 * 1024 * 1024)?;
    if bytes.len() < 24
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        || !bytes[16..24]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|v| (1..=2048).contains(&u32::from_be_bytes(*v)))
    {
        return Err(format!(
            "{}: theme.mediaCover expects a PNG up to 2048 × 2048",
            path.display()
        ));
    }
    Pixmap::decode_png(&bytes)
        .map(Some)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Layout and rasterization share one font database on the event thread.
/// Measurements are in logical pixels and never insert private string keys.
#[derive(Clone)]
pub(crate) struct TextMetrics(std::rc::Rc<std::cell::RefCell<text::Fonts>>);
impl TextMetrics {
    pub fn new(theme: &Theme, icons: bool) -> Result<Self, String> {
        Ok(Self(std::rc::Rc::new(std::cell::RefCell::new(
            text::Fonts::new(theme, icons)?,
        ))))
    }
    pub fn width(&self, text: &str, size: u8) -> i32 {
        if text.is_empty() {
            return 0;
        }
        self.0.borrow_mut().measure(text, size)
    }
}

pub struct Renderer {
    pub(crate) text: TextMetrics,
    cover: Option<Arc<Pixmap>>,
}

/// Everything expensive is built and validated before publication. An
/// unchanged font selection retains the original shaper and glyph caches.
pub(crate) struct Refresh {
    fonts: Option<text::Fonts>,
    cover: Option<Arc<Pixmap>>,
    pub fonts_changed: bool,
    pub cover_changed: bool,
}

impl Refresh {
    pub(crate) fn prepare(
        old: &Theme,
        theme: &Theme,
        icons: bool,
        previous: Option<Arc<Pixmap>>,
    ) -> Result<Self, String> {
        let fonts_changed = old.font != theme.font
            || old.cjk_font != theme.cjk_font
            || old.icon_font != theme.icon_font;
        let fonts = fonts_changed
            .then(|| text::Fonts::new(theme, icons))
            .transpose()?;
        let pixels = match load_cover(theme) {
            Ok(p) => p,
            Err(_) => {
                eprintln!("warning: theme.mediaCover unavailable, retaining previous cover");
                return Ok(Self {
                    fonts,
                    cover: previous,
                    fonts_changed,
                    cover_changed: false,
                });
            }
        };
        let cover_changed = previous.as_deref() != pixels.as_ref();
        let cover = if cover_changed {
            pixels.map(Arc::new)
        } else {
            previous
        };
        Ok(Self {
            fonts,
            cover,
            fonts_changed,
            cover_changed,
        })
    }
}

impl Renderer {
    pub fn embedded(bytes: &'static [u8]) -> Option<Self> {
        let fonts = text::Fonts::embedded(bytes)?;
        Some(Self {
            text: TextMetrics(std::rc::Rc::new(std::cell::RefCell::new(fonts))),
            cover: None,
        })
    }
    pub fn new(theme: &Theme, icons: bool) -> Result<Self, String> {
        Ok(Self {
            text: TextMetrics::new(theme, icons)?,
            cover: load_cover(theme)
                .unwrap_or_else(|_| {
                    eprintln!("warning: theme.mediaCover unavailable");
                    None
                })
                .map(Arc::new),
        })
    }
    pub(crate) fn fallback(&self) -> Option<Arc<Pixmap>> {
        self.cover.clone()
    }
    pub(crate) fn apply(&mut self, refresh: Refresh) {
        if let Some(fonts) = refresh.fonts {
            *self.text.0.borrow_mut() = fonts;
        }
        self.cover = refresh.cover;
    }
    pub(crate) fn cache_bytes(&self) -> usize {
        self.text.0.borrow().cache_bytes()
    }
    pub fn glyphs(&self) -> usize {
        self.text.0.borrow().glyphs()
    }
    pub fn draw(&mut self, scene: &Scene, scale: f32) -> Result<Pixmap, String> {
        self.draw_region(scene, scale, scale_rect(scene.bounds(), scale))
    }

    /// Region is in physical buffer coordinates, including at fractional scale.
    pub fn draw_region(
        &mut self,
        scene: &Scene,
        scale: f32,
        region: Rect,
    ) -> Result<Pixmap, String> {
        if !scale.is_finite() || !(0.5..=8.).contains(&scale) {
            return Err("invalid scale".into());
        }
        DRAWS.set(DRAWS.get() + 1);
        let frame = Rect::new(0, 0, region.w, region.h);
        if !valid_buffer(frame) {
            return Err(format!("invalid buffer {}×{}", frame.w, frame.h));
        }
        let mut image =
            Pixmap::new(frame.w as u32, frame.h as u32).ok_or("cannot allocate pixmap")?;
        image.fill(sk(scene.background));
        for op in &scene.ops {
            let r = scale_rect(op.rect, scale).translate(-region.x, -region.y);
            if r.intersect(frame).is_none() {
                continue;
            }
            let mut paint = Paint::default();
            paint.set_color(sk(op.color));
            match &op.shape {
                Shape::Fill => {
                    paint.anti_alias = false;
                    if let Some(rect) =
                        tiny_skia::Rect::from_xywh(r.x as f32, r.y as f32, r.w as f32, r.h as f32)
                    {
                        image.fill_rect(rect, &paint, Transform::identity(), None);
                    }
                }
                Shape::Wallpaper(art, mode) => {
                    draw_wallpaper(&mut image, r, &art.0, *mode);
                }
                Shape::Cover(art, symbolic) => {
                    if let Some(cover) = art.as_ref().map(Artwork::pixels).or(self.cover.as_deref())
                    {
                        // Symbolic exports are alpha masks. Color only the
                        // bounded thumbnail; never modify shared pixels.
                        let tinted;
                        let cover = if *symbolic {
                            tinted = tint(cover, op.color);
                            &tinted
                        } else {
                            cover
                        };
                        let (w, h) = (cover.width() as f32, cover.height() as f32);
                        let factor = (r.w as f32 / w).min(r.h as f32 / h);
                        let x = r.x as f32 + (r.w as f32 - w * factor) * 0.5;
                        let y = r.y as f32 + (r.h as f32 - h * factor) * 0.5;
                        let paint = PixmapPaint {
                            quality: FilterQuality::Bilinear,
                            ..Default::default()
                        };
                        image.draw_pixmap(
                            0,
                            0,
                            cover.as_ref(),
                            &paint,
                            Transform::from_row(factor, 0., 0., factor, x, y),
                            None,
                        );
                    }
                }
                Shape::Text(label, size, align) => self.text.0.borrow_mut().draw(
                    &mut image,
                    r,
                    text::Label::Text(label, *align),
                    *size as f32 * scale,
                    op.color,
                    scene.private,
                ),
                Shape::Indicator(icon, value) => self.text.0.borrow_mut().draw(
                    &mut image,
                    r,
                    text::Label::Indicator(*icon, *value),
                    scale,
                    op.color,
                    false,
                ),
                Shape::Icon(icon, size) => self.text.0.borrow_mut().draw(
                    &mut image,
                    r,
                    text::Label::Icon(*icon),
                    *size as f32 * scale,
                    op.color,
                    scene.private,
                ),
            }
        }
        Ok(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_never_change_the_geometry_or_text_of_offline_scenes() {
        use crate::{config::Config, preview};
        for (w, h) in [(1366, 768), (320, 360)] {
            for &name in preview::SCENES {
                let base = preview::scene(name, Config::default(), w, h, "test").unwrap();
                for preset in Theme::presets() {
                    let config = Config {
                        theme: Theme::from_preset(preset).unwrap(),
                        ..Config::default()
                    };
                    let next = preview::scene(name, config, w, h, "test").unwrap();
                    assert_eq!(base.bounds(), next.bounds());
                    assert_eq!(base.ops.len(), next.ops.len(), "{name} {preset}");
                    for (left, right) in base.ops.iter().zip(&next.ops) {
                        assert_eq!(
                            (left.rect, &left.shape),
                            (right.rect, &right.shape),
                            "{name} {preset}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn private_previews_redact_debug_and_release_shared_thumbnails() {
        let mut scene = Scene::new(8, 8, Color(0));
        scene.private = true;
        scene.text(scene.bounds(), "private-fixture", 10, Color(1), Align::Left);
        let thumb = Artwork::private(Pixmap::new(1, 1).unwrap());
        let pixels = std::sync::Arc::downgrade(&thumb.0);
        scene.cover(scene.bounds(), Some(thumb));
        let mut parent = Scene::new(8, 8, Color(0));
        parent.append(&scene, 0, 0);
        drop(scene);
        assert!(parent.private);
        assert!(!format!("{parent:?}").contains("private-fixture"));
        assert!(pixels.upgrade().is_some());
        drop(parent);
        assert!(pixels.upgrade().is_none());
    }
}
