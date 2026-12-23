//! Bounded local image decoders. Callers also impose a compressed-byte limit
//! and a source policy before decoding untrusted or user-specified input.
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use zeroize::Zeroize;
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
};

pub(crate) fn decode(bytes: &[u8], max_side: u32, max_pixels: u64) -> Option<Pixmap> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
        let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
        if !(1..=max_side).contains(&w)
            || !(1..=max_side).contains(&h)
            || u64::from(w) * u64::from(h) > max_pixels
        {
            return None;
        }
        Pixmap::decode_png(bytes).ok()
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        jpeg(bytes, max_side, max_pixels)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
        let (w, h) = decoder.dimensions();
        if decoder.is_animated() || w.max(h) > max_side || u64::from(w) * u64::from(h) > max_pixels
        {
            return None;
        }
        decoder.set_memory_limit(128 * 1024 * 1024);
        let mut data = vec![0; decoder.output_buffer_size()?];
        decoder.read_image(&mut data).ok()?;
        let mut pixels = Pixmap::new(w, h)?;
        let stride = if decoder.has_alpha() { 4 } else { 3 };
        for (pixel, rgb) in pixels
            .pixels_mut()
            .iter_mut()
            .zip(data.chunks_exact(stride))
        {
            *pixel = tiny_skia::ColorU8::from_rgba(
                rgb[0],
                rgb[1],
                rgb[2],
                rgb.get(3).copied().unwrap_or(255),
            )
            .premultiply();
        }
        Some(pixels)
    } else {
        None
    }
}

pub(crate) fn thumbnail(pixels: Pixmap, side: u32) -> Option<Pixmap> {
    if pixels.width().max(pixels.height()) <= side {
        return Some(pixels);
    }
    downscale(&pixels, side)
}

/// The clipboard temporarily decodes a much larger image than its preview.
/// Erase that intermediate even when creating the smaller pixmap fails.
pub(crate) fn private_thumbnail(mut pixels: Pixmap, side: u32) -> Option<Pixmap> {
    if pixels.width().max(pixels.height()) <= side {
        return Some(pixels);
    }
    let small = downscale(&pixels, side);
    pixels.data_mut().zeroize();
    small
}

fn downscale(pixels: &Pixmap, side: u32) -> Option<Pixmap> {
    if side == 0 {
        return None;
    }
    let longest = pixels.width().max(pixels.height());
    let scale = side as f32 / longest as f32;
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

fn jpeg(bytes: &[u8], max_side: u32, max_pixels: u64) -> Option<Pixmap> {
    let options = DecoderOptions::default()
        .set_max_width(max_side as usize)
        .set_max_height(max_side as usize)
        .jpeg_set_max_scans(64)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().ok()?;
    let (w, h) = decoder.output_dimensions()?;
    if w > max_side as usize || h > max_side as usize || (w as u64) * (h as u64) > max_pixels {
        return None;
    }
    let size = IntSize::from_wh(w as u32, h as u32)?;
    Pixmap::from_vec(decoder.decode().ok()?, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_thumbnail_preserves_the_same_pixels_and_geometry() {
        let mut image = Pixmap::new(256, 192).unwrap();
        image.fill(tiny_skia::Color::from_rgba8(23, 142, 154, 255));
        for side in [0, 64, 300] {
            let expected = thumbnail(image.clone(), side);
            let actual = private_thumbnail(image.clone(), side);
            assert_eq!(
                expected.as_ref().map(Pixmap::data),
                actual.as_ref().map(Pixmap::data)
            );
            assert_eq!(
                expected.as_ref().map(Pixmap::width),
                actual.as_ref().map(Pixmap::width)
            );
            assert_eq!(
                expected.as_ref().map(Pixmap::height),
                actual.as_ref().map(Pixmap::height)
            );
        }
    }

    #[test]
    fn dimensions_are_checked_before_pixel_allocation() {
        let png = Pixmap::new(32, 64).unwrap().encode_png().unwrap();
        assert!(decode(&png, 64, 2048).is_some());
        assert!(decode(&png, 64, 2047).is_none());
        assert!(decode(&png, 63, 2048).is_none());
        assert!(decode(&png[..20], 64, 2048).is_none());
        assert!(decode(b"untrusted", 64, 2048).is_none());
    }
}
