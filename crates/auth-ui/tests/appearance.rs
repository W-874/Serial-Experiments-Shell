//! Offline regression fixtures. No Wayland socket, credential input or auth worker.
use ses::config::Theme;
use ses_auth_ui::{Config, View, background, renderer};
use std::{path::PathBuf, time::Instant};
use tiny_skia::Pixmap;

fn landscape() -> Pixmap {
    let mut p = Pixmap::new(960, 540).unwrap();
    for (i, pixel) in p.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i % 960) as f32 / 960.;
        let y = (i / 960) as f32 / 540.;
        let glow = (1. - ((x - 0.76).powi(2) + (y - 0.49).powi(2)).sqrt() * 1.6).max(0.);
        let mut rgb = [
            (28. + 190. * glow + 35. * y) as u8,
            (50. + 70. * glow + 42. * y) as u8,
            (75. + 65. * y + 25. * glow) as u8,
        ];
        for (index, shade) in [[91, 99, 145], [56, 78, 109], [33, 54, 84], [18, 35, 60]]
            .into_iter()
            .enumerate()
        {
            let k = index as f32;
            let ridge = 0.41
                + k * 0.115
                + 0.14 * (x * 6. + k * 2.).sin()
                + 0.026 * (x * 25. - k * 3.).cos();
            if y > ridge {
                rgb = shade;
            }
        }
        *pixel = [rgb[0], rgb[1], rgb[2], 255];
    }
    p
}
#[test]
fn all_palettes_share_one_idle_and_active_layout() {
    let mut c = Config::default();
    let mut v = View::default();
    v.field.insert("中");
    for name in Theme::presets() {
        c.theme = Theme::from_preset(name).unwrap();
        let idle = View::default().scene(&c, 1024, 768, true, "09:41", "");
        let inactive = v.scene(&c, 1024, 768, false, "09:41", "");
        assert!(inactive.damage(&idle).is_none());
        let active = v.scene(&c, 1024, 768, true, "09:41", "");
        assert!(active.damage(&idle).is_some());
        assert!(!format!("{active:?}").contains('中'));
    }
}

#[test]
#[ignore = "requires pinned fonts and an explicit capture directory"]
fn capture() {
    let dest = PathBuf::from(std::env::var_os("SES_AUTH_SHOTS").expect("SES_AUTH_SHOTS required"));
    std::fs::create_dir_all(&dest).unwrap();
    let path = dest.join("landscape.png");
    landscape().save_png(&path).unwrap();
    let mut cache = background::Cache::default();
    let mut c = Config::default();
    let start = Instant::now();
    let art = cache.get(&path, &c).unwrap();
    let cold = start.elapsed();
    let start = Instant::now();
    for _ in 0..100 {
        std::hint::black_box(cache.get(&path, &c).unwrap());
    }
    println!("cold {cold:?}, mean memory hit {:?}", start.elapsed() / 100);
    let mut r = renderer(&c.theme).unwrap();
    let mut previous = None;
    for (name, w, h, scale, palette, state) in [
        ("idle", 1920, 1080, 1., "ses", 0),
        ("username", 1024, 768, 1., "ses", 1),
        ("lock", 1366, 768, 1., "ses", 2),
        ("greeter", 1366, 768, 1., "ses", 2),
        ("failure", 1280, 800, 1., "ses", 3),
        ("solid", 1024, 768, 1., "ses", 4),
        ("tokyo", 1280, 720, 1.5, "tokyo-night", 2),
        ("catppuccin", 1280, 720, 2., "catppuccin-mocha", 2),
        ("material", 768, 1366, 1., "material-3", 2),
        ("hidpi", 1920, 1080, 2., "ses", 0),
    ] {
        c.theme = Theme::from_preset(palette).unwrap();
        let mut v = View::default();
        match state {
            1 => {
                v.visible = true;
                v.prompt = "Username".into();
                v.status = "niri   ·   F2 Sessions".into();
                v.field.shown = true;
            }
            2 => {
                v.field.insert(&"•".repeat(6));
                v.prompt = "Password".into();
            }
            3 => {
                v.failure("Authentication failed");
                v.prompt = "Password".into();
            }
            _ => {}
        }
        let mut scene = v.scene(&c, w, h, true, "09:41", "");
        if state != 4 {
            scene.backdrop(art.clone());
        }
        let frame = r.draw(&scene, scale).unwrap();
        if name == "lock" {
            previous = Some(frame.clone())
        }
        if name == "greeter" {
            assert!(previous.as_ref().unwrap().data() == frame.data())
        }
        frame.save_png(dest.join(format!("{name}.png"))).unwrap();
    }
}
