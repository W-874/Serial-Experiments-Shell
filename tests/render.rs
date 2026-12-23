//! Regression baselines are outputs of SES, never assets/04-*.png.
//! The handoff comparison is a separate geometry/visual review.
use ses::backend::{
    Command, Mock,
    compositor::{Compositor, MockDesktop},
};
use ses::config::{Color, Config, Module, Theme};
use ses::layout::Rect;
use ses::preview;
use ses::render::{Align, Icon, Renderer, Scene, scale_rect};
use ses::ui::{Action, Key, Shell};
use std::path::Path;
use std::time::Instant;
use tiny_skia::Pixmap;

fn renderer() -> Renderer {
    Renderer::new(&Theme::default(), true).unwrap()
}

fn assert_pixels(actual: &Pixmap, expected: &Pixmap, name: &str) {
    assert_eq!(actual.width(), expected.width(), "{name} width");
    assert_eq!(actual.height(), expected.height(), "{name} height");
    if let Some(index) = actual
        .pixels()
        .iter()
        .zip(expected.pixels())
        .position(|(a, b)| a != b)
    {
        let w = actual.width() as usize;
        let count = actual
            .pixels()
            .iter()
            .zip(expected.pixels())
            .filter(|(a, b)| a != b)
            .count();
        panic!(
            "{name}: {count} different pixels, first at ({}, {}) {:?} vs {:?}",
            index % w,
            index / w,
            actual.pixels()[index],
            expected.pixels()[index]
        );
    }
}

fn locked_fonts() -> bool {
    let present = ["SES_FONT", "SES_ICON_FONT", "SES_CJK_FONT"]
        .iter()
        .all(|key| std::env::var_os(key).is_some_and(|path| Path::new(&path).is_file()));
    if !present {
        assert!(
            std::env::var_os("SES_VERIFY_GOLDENS").is_none(),
            "missing locked fonts"
        );
        eprintln!("Run via bash scripts/with-test-fonts.sh for exact pixel comparison.");
    }
    present
}

#[test]
fn pinned_panels_and_fallbacks_match_the_reviewed_pixels() {
    if !locked_fonts() {
        return;
    }
    for icons in [true, false] {
        let mut r = Renderer::new(&Theme::default(), icons).unwrap();
        for &name in preview::SCENES {
            let special = matches!(name, "hub" | "network" | "nearby");
            if !icons && !special {
                continue;
            }
            let scene = preview::scene(name, Config::default(), 1366, 768, "eDP-1").unwrap();
            for scale in [1., 1.25, 2.] {
                if scale != 1. && (!special || !icons) {
                    continue;
                }
                let file = if !icons {
                    format!("variants/{name}-labels.png")
                } else if scale == 1. {
                    format!("panels/{name}.png")
                } else {
                    format!("variants/{name}-{scale}x.png")
                };
                let expected =
                    Pixmap::load_png(Path::new("tests/fixtures/screenshots").join(&file)).unwrap();
                assert_pixels(&r.draw(&scene, scale).unwrap(), &expected, &file);
            }
        }
    }
}

#[test]
fn selection_and_clock_are_solid_and_flush_at_the_reference_size() {
    let mut r = renderer();
    let t = Theme::default();
    let cfg = Config::default();
    let network = preview::scene("network", cfg.clone(), 1366, 768, "test").unwrap();
    let hub = preview::scene("hub", cfg, 1366, 768, "test").unwrap();
    let expected = |color: Color| {
        let [r, g, b] = color.rgb();
        [r, g, b, 255]
    };
    for scale in [1., 1.25, 2.] {
        let at = |img: &Pixmap, x: i32, y: i32| {
            let xx = (x as f32 * scale).round() as usize;
            let yy = (y as f32 * scale).round() as usize;
            img.data().as_chunks::<4>().0[xx + yy * img.width() as usize]
        };
        let n = r.draw(&network, scale).unwrap();
        let h = r.draw(&hub, scale).unwrap();
        for img in [&n, &h] {
            for &(x, y) in &[(37, 0), (68, 0), (37, 25), (68, 25)] {
                assert_eq!(at(img, x, y), expected(t.accent));
            }
        }
        for &(x, y) in &[(651, 0), (714, 0), (651, 25), (714, 25)] {
            assert_eq!(at(&h, x, y), expected(t.accent));
            assert_eq!(at(&n, x, y), expected(t.background));
        }
        assert_eq!(at(&h, 323, 26), expected(t.background));
        assert_ne!(at(&h, 322, 26), expected(t.background));
        assert_eq!(at(&n, 1056, 0), expected(t.accent));
        assert_eq!(at(&n, 1056, 25), expected(t.accent));
        assert_eq!(at(&n, 1056, 26), expected(t.background));
        assert_eq!(at(&n, 1006, 249), expected(t.background));
        assert_ne!(at(&n, 1005, 249), expected(t.background));
        assert_ne!(at(&n, 1006, 250), expected(t.background));
    }
}

fn ink_bounds(image: &Pixmap, rect: Rect, threshold: u8) -> Rect {
    let mut ink: Option<Rect> = None;
    for y in rect.y..rect.y + rect.h {
        for x in rect.x..rect.x + rect.w {
            let pixel = image.pixel(x as u32, y as u32).unwrap();
            if pixel.red().max(pixel.green()).max(pixel.blue()) > threshold {
                let point = Rect::new(x, y, 1, 1);
                ink = Some(ink.map_or(point, |before| before.union(point)));
            }
        }
    }
    ink.expect("expected visible foreground pixels")
}

#[test]
fn bar_percentages_center_the_ink_at_all_widths_and_scales() {
    if !locked_fonts() {
        return;
    }
    let desktop = MockDesktop::default().desktop("test");
    let theme = Theme::default();
    for icons in [true, false] {
        let mut renderer = Renderer::new(&theme, icons).unwrap();
        for (n, width) in [
            (0, 50),
            (1, 50),
            (9, 50),
            (10, 58),
            (55, 58),
            (99, 58),
            (100, 66),
        ] {
            let mut device = Mock::default();
            device.0.battery.percent = Some(n);
            device.0.backlight.current = n.into();
            device.0.audio.volume = n;
            device.0.wifi.networks[0].signal = n;
            let shell = Shell::new(Config::default(), device, preview::time());
            let layout = shell.layout("test", 1366, &desktop);
            let bar = shell.bar("test", 1366, &desktop, &layout, None);
            for scale in [1., 1.25, 1.5, 2.] {
                let image = renderer.draw(&bar.scene, scale).unwrap();
                for module in [
                    Module::Network,
                    Module::Audio,
                    Module::Brightness,
                    Module::Battery,
                ] {
                    let slot = layout.slot(module).unwrap();
                    assert_eq!(slot.w, width, "{module:?} {n}%");
                    let rect = scale_rect(slot, scale);
                    let ink = ink_bounds(&image, rect, 16);
                    let left = ink.x - rect.x;
                    let right = rect.w - left - ink.w;
                    let label =
                        format!("{module:?} {n}% @ {scale} icons={icons} {ink:?} in {rect:?}");
                    assert!(
                        left >= 2 && right >= 2 && (left - right).abs() <= 2,
                        "{label}"
                    );
                    assert!((rect.cy() - ink.cy()).abs() <= 1, "{label}");
                }
            }
        }
    }
}

#[test]
fn icon_only_status_targets_match_bluetooth_and_keep_their_actions() {
    use Module::*;
    let cfg = Config::parse(
        "[bar]\niconOnly=['network','audio','brightness','battery']\n\
         [outputs.DP-1]\niconOnly=[]\n[outputs.DP-2]\niconOnly=['battery']",
    )
    .unwrap();
    let desktop = MockDesktop::default().desktop("test");
    let mut missing = Mock::default();
    missing.0.wifi.connected = None;
    missing.0.audio.output = None;
    missing.0.backlight.maximum = 0;
    missing.0.battery.percent = None;
    for (device, output, expected) in [
        (Mock::default(), "test", [35, 35, 35, 35]),
        (Mock::default(), "DP-1", [58, 58, 58, 66]),
        (Mock::default(), "DP-2", [58, 58, 58, 35]),
        (missing, "DP-1", [35, 35, 35, 35]),
    ] {
        let shell = Shell::new(cfg.clone(), device, preview::time());
        let layout = shell.layout(output, 1366, &desktop);
        let frame = shell.bar(output, 1366, &desktop, &layout, None);
        let bluetooth = layout.slot(Bluetooth).unwrap();
        assert_eq!(bluetooth.w, 35);
        let mut x = bluetooth.x + bluetooth.w;
        for (module, width) in [Network, Audio, Brightness, Battery]
            .into_iter()
            .zip(expected)
        {
            let action = Action::Entry(module);
            let target = frame.find(&action).unwrap();
            assert_eq!(target.rect, Rect::new(x, 0, width, bluetooth.h));
            assert!(!target.name.is_empty());
            assert_eq!(frame.hit(x as f64, 0.).unwrap().action, action);
            x += width;
            assert_eq!(frame.hit(x as f64 - 0.01, 25.).unwrap().action, action);
            assert_ne!(frame.hit(x as f64, 12.).unwrap().action, action);
        }
        assert_eq!(x, 1366 - 70);
    }
}

#[test]
fn moving_status_entries_repaint_both_old_and_new_bounds() {
    let desk = MockDesktop::default().desktop("test");
    let mut r = renderer();
    let mut previous = None;
    for n in [Some(9), Some(10), Some(99), Some(100), None, Some(0)] {
        let mut mock = Mock::default();
        mock.0.battery.percent = n;
        let mut shell = Shell::new(Config::default(), mock, preview::time());
        shell.open("test", Module::Battery, false);
        let layout = shell.layout("test", 1366, &desk);
        let scene = shell.bar("test", 1366, &desk, &layout, None).scene;
        if let Some(old) = previous {
            compare_update(&mut r, &old, &scene);
        }
        previous = Some(scene);
    }
}

fn compare_update(renderer: &mut Renderer, old: &Scene, new: &Scene) {
    assert!(old.damage(old).is_none());
    for scale in [1., 1.25, 1.5, 2.] {
        let mut full = renderer.draw(old, scale).unwrap();
        let damage = scale_rect(new.damage(old).unwrap(), scale);
        let patch = renderer.draw_region(new, scale, damage).unwrap();
        let stride = full.width() as usize * 4;
        for (i, row) in patch.data().chunks_exact(damage.w as usize * 4).enumerate() {
            let start = (damage.y as usize + i) * stride + damage.x as usize * 4;
            full.data_mut()[start..start + row.len()].copy_from_slice(row);
        }
        assert_pixels(
            &full,
            &renderer.draw(new, scale).unwrap(),
            &format!("{damage:?} @{scale}"),
        );
    }
}

#[test]
fn partial_rendering_and_buffer_reuse_match_full_frames() {
    let mut r = renderer();
    let mut shell = Shell::new(Config::default(), Mock::default(), preview::time());
    let desk = MockDesktop::default().desktop("eDP-1");
    let layout = shell.layout("eDP-1", 1366, &desk);
    let base = shell.bar("eDP-1", 1366, &desk, &layout, None).scene;
    shell.open("eDP-1", Module::Clock, false);
    let active = shell.bar("eDP-1", 1366, &desk, &layout, None).scene;
    assert_eq!(active.damage(&base), Some(Rect::new(651, 0, 64, 26)));
    compare_update(&mut r, &base, &active);
    compare_update(&mut r, &active, &base);
    let panel = |s: &Shell| s.panel_frame(&layout, 1366, 768, None).unwrap();
    let first = panel(&shell);
    shell.progress(1);
    let second = panel(&shell).scene;
    let damage = second.damage(&first.scene).unwrap();
    assert!(damage.w * damage.h < 720 * 300 / 20);
    compare_update(&mut r, &first.scene, &second);
    shell.command(Command::PlayPause);
    shell.command(Command::Clear);
    let third = panel(&shell).scene;
    compare_update(&mut r, &second, &third);
    compare_update(&mut r, &first.scene, &third);
    shell.open("eDP-1", Module::Network, false);
    let first = panel(&shell);
    shell.key(&first, Key::End, Instant::now());
    let selected = panel(&shell);
    compare_update(&mut r, &first.scene, &selected.scene);
    shell.key(&selected, Key::Up, Instant::now());
    compare_update(&mut r, &selected.scene, &panel(&shell).scene);
}

#[test]
fn color_changes_reuse_masks_and_missing_icon_font_preserves_targets() {
    let mut r = renderer();
    let mut scene = Scene::new(300, 40, Color(0));
    let box1 = Rect::new(36, 0, 150, 40);
    scene.text(
        box1,
        "串行实验 · Cafe\u{301} Studio",
        14,
        Color(0xe5e5e5),
        Align::Left,
    );
    scene.icon(16, 20, Icon::Wifi, 16, Color(0x7dcfff));
    let plain = r.draw(&scene, 1.25).unwrap();
    let n = r.glyphs();
    assert!(n > 5);
    let mut recolored = Scene::new(300, 40, Color(0));
    recolored.text(
        box1,
        "串行实验 · Cafe\u{301} Studio",
        14,
        Color(0x7dcfff),
        Align::Left,
    );
    recolored.icon(16, 20, Icon::Wifi, 16, Color(0xe5e5e5));
    assert!(plain != r.draw(&recolored, 1.25).unwrap());
    assert_eq!(r.glyphs(), n);
    let mut missing = Renderer::new(
        &Theme {
            icon_font: "SES Missing Font 72".into(),
            ..Theme::default()
        },
        true,
    )
    .unwrap();
    let mut fallback = Renderer::new(&Theme::default(), false).unwrap();
    assert_pixels(
        &missing.draw(&scene, 1.).unwrap(),
        &fallback.draw(&scene, 1.).unwrap(),
        "font fallback",
    );
    let s = preview::scene("nearby", Config::default(), 1366, 768, "eDP-1").unwrap();
    assert_pixels(
        &missing.draw(&s, 1.).unwrap(),
        &fallback.draw(&s, 1.).unwrap(),
        "nearby fallback",
    );
}

#[test]
fn full_percentages_fit_all_four_status_entries() {
    if !locked_fonts() {
        return;
    }
    let mut mock = Mock::default();
    mock.0.audio.volume = 100;
    mock.0.backlight.current = 100;
    mock.0.wifi.networks[0].signal = 100;
    let s = Shell::new(Config::default(), mock, preview::time());
    let desk = MockDesktop::default().desktop("eDP-1");
    let layout = s.layout("eDP-1", 1366, &desk);
    let bar = s.bar("eDP-1", 1366, &desk, &layout, None).scene;
    // Compare every pixel of the label against a separate, unclipped run.
    // Its position depends on the width of the adjacent icon at this scale.
    fn crop(image: &Pixmap, rect: Rect) -> Pixmap {
        image
            .clone_rect(
                tiny_skia::IntRect::from_xywh(rect.x, rect.y, rect.w as u32, rect.h as u32)
                    .unwrap(),
            )
            .unwrap()
    }
    let mut reference = Scene::new(80, 32, bar.background);
    reference.text(
        Rect::new(4, 0, 72, 32),
        "100%",
        12,
        s.cfg.theme.foreground,
        Align::Left,
    );
    for icons in [true, false] {
        let mut r = Renderer::new(&s.cfg.theme, icons).unwrap();
        for scale in [1., 1.1, 1.25, 1.5, 1.75, 2.] {
            let full = r.draw(&reference, scale).unwrap();
            let bounds = ink_bounds(&full, scale_rect(Rect::new(0, 0, 80, 32), scale), 0);
            let expected = crop(&full, bounds);
            let image = r.draw(&bar, scale).unwrap();
            for module in [
                Module::Audio,
                Module::Brightness,
                Module::Network,
                Module::Battery,
            ] {
                let slot = layout.slot(module).unwrap();
                assert_eq!(slot.w, 66);
                let rect = scale_rect(slot, scale);
                let ink = ink_bounds(&image, rect, 0);
                let start = ink.x + ink.w - bounds.w;
                assert!(start > ink.x && ink.x + ink.w < rect.x + rect.w);
                // Require a clear column between the label and the icon.
                let label = ink_bounds(
                    &image,
                    Rect::new(start - 1, rect.y, bounds.w + 1, rect.h),
                    0,
                );
                assert_eq!(label.x, start);
                assert_pixels(
                    &crop(&image, label),
                    &expected,
                    &format!("{module:?} @{scale} icons={icons}"),
                );
            }
        }
    }
}

#[test]
fn muted_slider_and_keyboard_focus_do_not_change_the_underlying_level() {
    let mut s = Shell::new(Config::default(), Mock::default(), preview::time());
    s.open("eDP-1", Module::Audio, false);
    let layout = s.layout("eDP-1", 1366, &MockDesktop::default().desktop("eDP-1"));
    let mut r = renderer();
    let frame = s.panel_frame(&layout, 1366, 768, None).unwrap();
    let img = r.draw(&frame.scene, 1.).unwrap();
    let track = frame
        .find(&Action::Adjust(ses::backend::Slider::Volume))
        .unwrap()
        .track
        .unwrap();
    for i in 0..30 {
        let expected = if i < 19 {
            s.cfg.theme.accent
        } else {
            s.cfg.theme.track
        };
        let px = img.pixel((track.x + i * 8) as u32, track.y as u32).unwrap();
        assert_eq!([px.red(), px.green(), px.blue()], expected.rgb());
    }
    s.key(&frame, Key::Next, Instant::now());
    s.key(&frame, Key::Enter, Instant::now());
    assert!(s.state().audio.muted);
    assert_eq!(s.state().audio.volume, 64);
    assert!(r.draw(&frame.scene, 0.).is_err());
    assert!(r.draw(&frame.scene, f32::NAN).is_err());
}
