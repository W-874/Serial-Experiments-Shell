//! A private, process-local cache. No user image is written to disk.
use super::*;
use ses::backend::Artwork;
use std::{
    collections::VecDeque,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

#[derive(PartialEq)]
struct Key(PathBuf, u64, u64, i64, i64, u8, u8, u32);
#[derive(Default)]
pub struct Cache(VecDeque<(Key, Artwork)>);
impl Cache {
    pub fn get(&mut self, path: &Path, c: &Config) -> Option<Artwork> {
        let m = path.metadata().ok()?;
        let b = &c.resolved.authentication.wallpaper;
        let key = Key(
            path.into(),
            m.dev(),
            m.ino(),
            m.ctime(),
            m.ctime_nsec(),
            b.blur,
            b.dim,
            c.theme.background.0,
        );
        if let Some((_, art)) = self.0.iter().find(|(k, _)| *k == key) {
            return Some(art.clone());
        }
        let pixels = ses::wallpaper::decode(path)?;
        let art = prepare(&pixels, c)?;
        self.0.push_front((key, art.clone()));
        self.0.truncate(4);
        Some(art)
    }
}
pub fn prepare(p: &Pixmap, c: &Config) -> Option<Artwork> {
    let b = &c.resolved.authentication.wallpaper;
    let scale = (768. / p.width().max(p.height()) as f32).min(1.);
    let w = ((p.width() as f32 * scale).round() as usize).max(1);
    let h = ((p.height() as f32 * scale).round() as usize).max(1);
    let mut out = Pixmap::new(w as u32, h as u32)?;
    let [r, g, blue] = c.theme.background.rgb();
    out.fill(tiny_skia::Color::from_rgba8(r, g, blue, 255));
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    out.draw_pixmap(
        0,
        0,
        p.as_ref(),
        &paint,
        Transform::from_scale(w as f32 / p.width() as f32, h as f32 / p.height() as f32),
        None,
    );
    // Three uniform kernels of width 2r+1 give variance r(r+1).
    let sigma = b.blur as f32 * scale;
    let radius = ((sigma * sigma + 0.25).sqrt() - 0.5).round() as usize;
    if radius > 0 {
        let mut tmp = vec![0; w * h * 4];
        for _ in 0..3 {
            pass(out.data(), &mut tmp, w, h, radius);
            pass(&tmp, out.data_mut(), h, w, radius);
        }
    }
    for pixel in out.data_mut().as_chunks_mut::<4>().0 {
        for v in &mut pixel[..3] {
            *v = (u16::from(*v) * u16::from(100 - b.dim) / 100) as u8
        }
    }
    Some(Artwork::new(out))
}
// Sliding sum and a transpose per pass. Replicate the nearest border pixel.
fn pass(input: &[u8], out: &mut [u8], w: usize, h: usize, r: usize) {
    for y in 0..h {
        let at = |x: usize, k| u32::from(input[(y * w + x.min(w - 1)) * 4 + k]);
        for k in 0..4 {
            let mut sum = (r as u32 + 1) * at(0, k) + (1..=r).map(|x| at(x, k)).sum::<u32>();
            for x in 0..w {
                out[(x * h + y) * 4 + k] = ((sum + r as u32) / (2 * r + 1) as u32) as u8;
                sum = sum - at(x.saturating_sub(r), k) + at(x + 1 + r, k);
            }
        }
    }
}
#[test]
fn cache_rejects_missing_or_changed_images() {
    let mut cache = Cache::default();
    let p = std::env::temp_dir().join(format!("ses-blur-{}", std::process::id()));
    std::fs::create_dir(&p).unwrap();
    let path = p.join("sample");
    let mut c = Config::default();
    assert!(cache.get(&path, &c).is_none());
    Pixmap::new(16, 12).unwrap().save_png(&path).unwrap();
    assert!(cache.get(&path, &c).is_some());
    cache.get(&path, &c).unwrap();
    assert_eq!(cache.0.len(), 1);
    c.resolved.authentication.wallpaper.blur += 1;
    cache.get(&path, &c).unwrap();
    assert_eq!(cache.0.len(), 2);
    std::fs::write(&path, b"corrupt").unwrap();
    assert!(cache.get(&path, &c).is_none());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(p).unwrap();
}
