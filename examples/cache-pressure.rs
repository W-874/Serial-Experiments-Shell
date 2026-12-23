//! Pin fonts with scripts/with-test-fonts.sh. Synthetic labels only.
use ses::{
    config::{Color, Theme},
    layout::Rect,
    render::{Align, Renderer, Scene},
};
use std::time::Instant;

fn main() {
    let mut renderer = Renderer::new(&Theme::default(), true).unwrap();
    let mut minimum = usize::MAX;
    let mut peak = 0;
    let mut checksum = 0u64;
    let start = Instant::now();
    for i in 0..3000 {
        let mut scene = Scene::new(240, 48, Color(0));
        let ch = char::from_u32(0x4e00 + i).unwrap();
        for (y, text) in [
            (0, "正在播放 · Music".to_string()),
            (24, format!("曲目 {ch} {i}")),
        ] {
            scene.text(
                Rect::new(0, y, 240, 24),
                text,
                14,
                Color(0xffffff),
                Align::Left,
            );
        }
        let pixels = renderer.draw(&scene, 1.25).unwrap();
        checksum += pixels.data().iter().map(|&n| u64::from(n)).sum::<u64>();
        peak = peak.max(renderer.glyphs());
        if i >= 2048 {
            minimum = minimum.min(renderer.glyphs());
        }
    }
    println!(
        "{} us, {minimum}..{peak} masks, checksum {checksum}",
        start.elapsed().as_micros()
    );
}
