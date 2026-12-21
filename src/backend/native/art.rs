//! Local files only. Decode one cover at a time outside both event loops.
//! Superseded work cannot replace the newer selection or keep a panel alive.
use super::{Artwork, Inbox};
use rustix::fs::{self, CWD, Mode, OFlags, ResolveFlags};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use tokio::sync::watch;
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
};

pub(super) type Job = (u64, PathBuf);
const LIMIT: u64 = 4 * 1024 * 1024;
const SIDE: u32 = 2048;
const THUMBNAIL: u32 = 256;

pub(super) async fn run(mut requests: watch::Receiver<Option<Job>>, inbox: Arc<Inbox>) {
    while requests.changed().await.is_ok() {
        let Some((token, path)) = requests.borrow_and_update().clone() else {
            continue;
        };
        let result = tokio::task::spawn_blocking(move || read(&path)).await;
        if let Ok(Some(pixels)) = result
            && requests
                .borrow()
                .as_ref()
                .is_some_and(|(id, _)| *id == token)
        {
            inbox.lock().artwork = Some((token, Artwork(Arc::new(pixels))));
            inbox.ping.ping();
        }
    }
}

fn read(path: &Path) -> Option<Pixmap> {
    if !path.is_absolute() {
        return None;
    }
    let fd = fs::openat2(
        CWD,
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .ok()?;
    let mut file = File::from(fd);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !(24..=LIMIT).contains(&meta.len()) {
        return None;
    }
    let mut header = [0; 24];
    file.read_exact(&mut header).ok()?;
    let png = header.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
    if png {
        if !header[16..24]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|v| (1..=SIDE).contains(&u32::from_be_bytes(*v)))
        {
            return None;
        }
    } else if !header.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    bytes.extend_from_slice(&header);
    file.take(LIMIT + 1 - 24).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let pixels = if png {
        Pixmap::decode_png(&bytes).ok()?
    } else {
        jpeg(&bytes)?
    };
    let longest = pixels.width().max(pixels.height());
    if longest <= THUMBNAIL {
        return Some(pixels);
    }
    let scale = THUMBNAIL as f32 / longest as f32;
    let width = (pixels.width() as f32 * scale).round().max(1.) as u32;
    let height = (pixels.height() as f32 * scale).round().max(1.) as u32;
    let mut small = Pixmap::new(width, height)?;
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    small.draw_pixmap(
        0,
        0,
        pixels.as_ref(),
        &paint,
        Transform::from_scale(scale, scale),
        None,
    );
    Some(small)
}

fn jpeg(bytes: &[u8]) -> Option<Pixmap> {
    let options = DecoderOptions::default()
        .set_max_width(SIDE as usize)
        .set_max_height(SIDE as usize)
        .jpeg_set_max_scans(64)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().ok()?;
    let (w, h) = decoder.output_dimensions()?;
    if w > SIDE as usize || h > SIDE as usize {
        return None;
    }
    let size = IntSize::from_wh(w as u32, h as u32)?;
    Pixmap::from_vec(decoder.decode().ok()?, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_art_is_bounded_and_never_follows_a_symlink() {
        let image = Pixmap::new(512, 128).unwrap().encode_png().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ses-art-{}-{}",
            std::process::id(),
            super::super::revision()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("cover");
        std::fs::write(&path, image).unwrap();
        let loaded = read(&path).unwrap();
        assert_eq!((loaded.width(), loaded.height()), (256, 64));
        let link = root.join("other");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(read(&link).is_none());
        File::create(&path).unwrap().set_len(LIMIT + 1).unwrap();
        assert!(read(&path).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
