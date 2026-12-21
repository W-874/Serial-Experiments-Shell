//! These paths deliberately run without any desktop session.
use std::{path::Path, process::Command};

fn ses() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ses"));
    for name in [
        "WAYLAND_DISPLAY",
        "WAYLAND_SOCKET",
        "XDG_RUNTIME_DIR",
        "NIRI_SOCKET",
        "DISPLAY",
    ] {
        c.env_remove(name);
    }
    c
}

#[test]
fn examples_and_invalid_commands() {
    for file in [
        "example.toml",
        "examples/compact.toml",
        "examples/full.toml",
        "examples/standalone.toml",
        "examples/media.toml",
        "examples/read-only.toml",
        "examples/nearby.toml",
        "examples/multi-output.toml",
    ] {
        let out = ses()
            .args(["check-config", "--config", file])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    for (args, detail) in [
        (&["open", "nonexistent"][..], "invalid-panel"),
        (&["toggle"][..], "invalid-panel"),
        (&["daemon", "--mock"][..], "Wayland connection failed"),
        (&["daemon", "--read-only"][..], "Wayland connection failed"),
        (&["quit"][..], "XDG_RUNTIME_DIR"),
        (&["reload", "--out", "wrong"][..], "unexpected argument"),
        (&["render", "hub", "--scale", "bad"][..], "invalid scale"),
        (&["stats"][..], "XDG_RUNTIME_DIR"),
    ] {
        let out = ses().args(args).output().unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(detail), "{args:?} {err}");
    }
}

#[test]
fn deterministic_offline_rendering() {
    let dir = std::env::temp_dir().join(format!("ses-cli-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let render = |path: &Path| {
        let out = ses()
            .args([
                "render",
                "nearby",
                "--width",
                "480",
                "--height",
                "320",
                "--scale",
                "1.25",
                "--no-icons",
                "--out",
            ])
            .arg(path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let image = tiny_skia::Pixmap::load_png(path).unwrap();
        assert_eq!((image.width(), image.height()), (600, 400));
        std::fs::remove_file(path).unwrap();
        image
    };
    assert!(render(&dir.join("first.png")) == render(&dir.join("second.png")));
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn explicit_system_files_need_no_fontconfig_program_or_bundled_artwork() {
    let mut theme = String::from("[theme]\n");
    for (field, env) in [
        ("font", "SES_FONT"),
        ("iconFont", "SES_ICON_FONT"),
        ("cjkFont", "SES_CJK_FONT"),
    ] {
        let Ok(path) = std::env::var(env) else {
            assert!(std::env::var_os("SES_VERIFY_GOLDENS").is_none());
            return;
        };
        theme.push_str(&format!(
            "{field} = {}\n",
            serde_json::to_string(&path).unwrap()
        ));
    }
    let dir = std::env::temp_dir().join(format!("ses-paths-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let config = dir.join("config.toml");
    let output = dir.join("hub.png");
    let render = |settings: &str| {
        std::fs::write(&config, settings).unwrap();
        let status = ses()
            .env_remove("SES_FONT")
            .env_remove("SES_ICON_FONT")
            .env_remove("SES_CJK_FONT")
            .env("PATH", &dir)
            .current_dir(&dir)
            .args(["render", "hub", "--config"])
            .arg(&config)
            .arg("--out")
            .arg(&output)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        tiny_skia::Pixmap::load_png(&output).unwrap()
    };
    let baseline = tiny_skia::Pixmap::load_png("docs/screenshots/panels/hub.png").unwrap();
    assert!(render(&theme) == baseline);
    let mut cover = tiny_skia::Pixmap::new(10, 5).unwrap();
    cover.fill(tiny_skia::Color::from_rgba8(65, 128, 214, 255));
    cover.save_png(dir.join("cover.png")).unwrap();
    let with_cover = render(&format!("{theme}mediaCover = 'cover.png'"));
    let color = |x, y| {
        let p = with_cover.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue()]
    };
    assert_eq!(color(377, 81), [65, 128, 214]);
    assert_eq!(color(377, 54), [0; 3]); // 2:1 aspect ratio is preserved
    assert!(render(&theme) == baseline);
    std::fs::remove_dir_all(&dir).unwrap();
}
