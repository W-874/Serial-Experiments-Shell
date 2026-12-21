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
