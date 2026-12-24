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
fn version_is_offline_and_tracks_the_workspace() {
    for flag in ["--version", "-V"] {
        let out = ses().arg(flag).output().unwrap();
        assert!(out.status.success());
        assert_eq!(
            out.stdout,
            concat!("ses ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
        assert!(out.stderr.is_empty());
        assert!(
            !ses()
                .args([flag, "extra"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let help = String::from_utf8(ses().arg("--help").output().unwrap().stdout).unwrap();
    assert!(help.contains("--version"));
    assert!(help.contains("ses help development"));
}

#[test]
fn daily_help_and_startup_errors_keep_development_tools_opt_in() {
    for command in [
        &[][..],
        &["--help"],
        &["-h"],
        &["help"],
        &["daemon", "--help"],
        &["help", "daemon"],
    ] {
        let out = ses().args(command).output().unwrap();
        assert!(out.status.success());
        let help = String::from_utf8(out.stdout).unwrap();
        assert!(help.contains("ses daemon") && help.contains("--read-only"));
        for hidden in [
            "--mock",
            "--fixed-time",
            "--no-icons",
            "nearby",
            "ses render",
            "SCENE",
            "native",
            "fixture",
        ] {
            assert!(
                !help.to_lowercase().contains(hidden),
                "{command:?} {hidden}"
            );
        }
    }
    let startup = ses().arg("daemon").output().unwrap();
    assert!(!startup.status.success());
    let error = String::from_utf8(startup.stderr).unwrap();
    assert!(error.contains("Wayland connection failed") && !error.contains("render"));
    let dev = ses().args(["help", "development"]).output().unwrap();
    assert!(dev.status.success());
    assert_eq!(
        dev.stdout,
        ses().args(["render", "--help"]).output().unwrap().stdout
    );
    let help = String::from_utf8(dev.stdout).unwrap();
    for flag in ["--mock", "--fixed-time", "--no-icons"] {
        assert!(help.contains(flag));
    }
    for scene in ses::preview::SCENES {
        assert!(help.contains(scene));
    }
    assert!(
        help.lines()
            .any(|line| line.contains("ses render") && line.contains("--output NAME"))
    );
}

#[test]
fn examples_and_invalid_commands() {
    for file in [
        "example.toml",
        "examples/compact.toml",
        "examples/full.toml",
        "examples/daily.toml",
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
fn invalid_config_reports_location_without_the_value_or_inline_comment() {
    let root = std::env::temp_dir().join(format!("ses-invalid-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("config.toml");
    let check = || {
        ses()
            .args(["check-config", "--config"])
            .arg(&file)
            .output()
            .unwrap()
    };
    for (section, key) in [
        ("services", "password"),
        ("bar", "height"),
        ("compositor", "adapter"),
        ("theme", "accent"),
        ("theme.palette", "acent"),
    ] {
        std::fs::write(
            &file,
            format!("[{section}]\n{key}='SYNTHETIC_VALUE' # PRIVATE_COMMENT\n"),
        )
        .unwrap();
        let out = check();
        let error = String::from_utf8(out.stderr).unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(error.contains("line 2") && error.contains(key), "{error}");
        assert!(!error.contains("SYNTHETIC_VALUE") && !error.contains("PRIVATE_COMMENT"));
    }
    std::fs::write(&file, vec![b' '; 1024 * 1024 + 1]).unwrap();
    let out = check();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("1048576"));
    std::fs::remove_dir_all(root).unwrap();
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
    let baseline =
        tiny_skia::Pixmap::load_png("tests/fixtures/screenshots/panels/hub.png").unwrap();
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

#[test]
fn xdg_selects_one_config_and_only_validates_enabled_assets() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("ses-xdg-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let user = root.join("home/ses/config.toml");
    let system = root.join("system/ses/config.toml");
    for file in [&user, &system] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    let check = || {
        ses()
            .env("XDG_CONFIG_HOME", root.join("home"))
            .env(
                "XDG_CONFIG_DIRS",
                format!(
                    "relative:{}:{}",
                    root.join("absent").display(),
                    root.join("system").display()
                ),
            )
            .arg("check-config")
            .output()
            .unwrap()
    };
    let expected = |path: &Path| {
        let result = check();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            format!("OK {}", path.display())
        );
    };
    assert!(String::from_utf8_lossy(&check().stdout).contains("Using built-in defaults"));
    fs::write(&system, "[osd]\noutput='all'\nposition='bottom-right'\n").unwrap();
    expected(&system);
    std::os::unix::fs::symlink(root.join("dangling"), &user).unwrap();
    assert!(!check().status.success());
    fs::remove_file(&user).unwrap();
    fs::write(&user, "[osd]\ntimeoutMs=2").unwrap();
    assert!(!check().status.success());
    let config = "[modules]\nwallpaper=true\n[wallpaper]\nmode='fit'\nimage='photo.png'";
    fs::write(&user, config.replace("true", "false")).unwrap();
    expected(&user);
    fs::write(&user, config).unwrap();
    expected(&user);
    assert!(String::from_utf8_lossy(&check().stderr).contains("warning: wallpaper.image"));
    let image = user.with_file_name("photo.png");
    fs::write(&image, b"broken").unwrap();
    expected(&user);
    assert!(String::from_utf8_lossy(&check().stderr).contains("warning: wallpaper.image"));
    tiny_skia::Pixmap::new(8, 4)
        .unwrap()
        .save_png(&image)
        .unwrap();
    expected(&user);
    fs::write(&system, "bad config").unwrap();
    expected(&user);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn help_lists_the_public_panel_topic_and_key_sets_without_a_session() {
    let out = ses().arg("--help").output().unwrap();
    assert!(out.status.success());
    let help = String::from_utf8(out.stdout).unwrap();
    let names = |label: &str| {
        help.lines()
            .find_map(|line| line.strip_prefix(label))
            .unwrap()
            .trim()
            .split(", ")
            .collect::<std::collections::BTreeSet<_>>()
    };
    let panels = names("PANEL ");
    for name in [
        "launcher",
        "clipboard",
        "hub",
        "session",
        "power",
        "clock",
        "tray",
        "media",
    ] {
        assert!(panels.contains(name));
    }
    for panel in panels {
        assert!(ses::config::Module::from_panel(panel).is_some());
    }
    let topics = names("TOPIC ");
    assert!(topics.contains("session") && topics.contains("power-profiles"));
    assert!(
        !topics.contains("clipboard") && !topics.contains("launcher") && !topics.contains("power")
    );
    let keys = names("KEY ");
    assert!(keys.contains("mic-mute") && keys.contains("play-pause"));
    assert!(!keys.contains("reboot"));
    for key in keys {
        ses::backend::Shortcut::parse(key).unwrap();
    }
}

#[test]
fn reject_ambiguous_options_before_opening_a_file_or_socket() {
    for command in ["daemon", "render", "check-config"] {
        let result = ses()
            .args([command, "--config", "a", "--config", "b"])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(
            String::from_utf8(result.stderr)
                .unwrap()
                .contains("duplicate argument: --config")
        );
    }
    for args in [
        &["config", "show", "--config", "a", "--config", "b"][..],
        &["open", "audio", "--output", "a", "--output", "b"],
        &[
            "config", "defaults", "--preset", "clock", "--preset", "daily",
        ],
        &["wallpaper", "get", "--output", "a", "--output", "b"],
        &["open", "missing-panel"],
    ] {
        let out = ses().args(args).output().unwrap();
        assert!(!out.status.success() && out.stdout.is_empty(), "{args:?}");
        assert!(!String::from_utf8(out.stderr).unwrap().contains("SES IPC:"));
    }
    for command in ["wallpaper", "config", "launcher"] {
        let out = ses().args([command, "--help"]).output().unwrap();
        assert!(out.status.success() && !out.stdout.is_empty() && out.stderr.is_empty());
    }
}
