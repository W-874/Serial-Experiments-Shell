//! Static export must not reach fontconfig, desktop IPC, private data or assets.
use ses::config::{Config, Theme};
use std::{fs, process::Command};

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ses"));
    cmd.env_clear().arg("theme");
    cmd
}

fn run(args: &[&str]) -> String {
    let out = command().args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    String::from_utf8(out.stdout).unwrap()
}

fn fail(args: &[&str]) {
    let out = command().args(args).output().unwrap();
    assert!(!out.status.success(), "{args:?}");
    assert!(out.stdout.is_empty(), "{args:?} emitted partial output");
    assert!(!out.stderr.is_empty());
}

#[test]
fn exports_are_repeatable_offline_and_match_the_renderers_roles() {
    let names = run(&["list"]);
    assert_eq!(
        names.lines().collect::<Vec<_>>(),
        Theme::presets().collect::<Vec<_>>()
    );
    assert_eq!(
        run(&["export"]),
        run(&["export", "--preset", "ses", "--format", "json"])
    );
    for name in names.lines() {
        let json = run(&["export", "--preset", name]);
        assert_eq!(json, run(&["export", "--format", "json", "--preset", name]));
        let doc: serde_json::Value = serde_json::from_str(&json).unwrap();
        let theme = Theme::from_preset(name).unwrap();
        assert_eq!(
            doc,
            serde_json::json!({"v":1, "preset":name, "colors":theme.colors()})
        );
        let css = run(&["export", "--format", "css", "--preset", name]);
        assert!(css.starts_with(":root {\n") && css.ends_with("}\n"));
        assert_eq!(css.lines().count(), theme.colors().len() + 2);
        assert!(css.contains(&format!("--ses-on-accent: {};", theme.on_accent)));
        let toml = run(&["show", "--preset", name]);
        let cfg = Config::parse(&toml).unwrap();
        assert_eq!(cfg.theme, theme);
        assert!(cfg.resolved.declarative && cfg.resolved.warnings.is_empty());
        assert!(!toml.contains("radius"));
        assert_eq!(run(&["check", "--preset", name]), format!("OK {name}\n"));
    }
    let licenses = run(&["licenses"]);
    for required in [
        "Copyright (c) 2021 Catppuccin",
        "Google LLC",
        "folke/tokyonight.nvim",
        "Apache License",
    ] {
        assert!(licenses.contains(required));
    }
}

#[test]
fn explicit_config_reads_no_assets_and_templates_only_interpolate_colors() {
    let dir = std::env::temp_dir().join(format!("ses-theme-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let cfg = dir.join("config.toml");
    let tpl = dir.join("template");
    let marker = dir.join("not-an-executable-hook");
    let cfg_str = cfg.to_str().unwrap();
    let tpl_str = tpl.to_str().unwrap();
    let source = r##"
        [theme]
        preset = "tokyo-night"
        font = "/missing/private-font"
        mediaCover = "/missing/private-art"
        [theme.palette]
        accent = "#AABBCD"
        border = "#234567"
        [modules]
        wallpaper = true
        [wallpaper]
        mode = "fill"
        image = "/missing/private-wallpaper"
    "##;
    fs::write(&cfg, source).unwrap();
    let json = run(&["export", "--config", cfg_str]);
    assert!(!json.contains("private"));
    assert!(json.contains("#aabbcd") && json.contains("#234567"));
    assert_eq!(run(&["check", "--config", cfg_str]), "OK tokyo-night\n");
    let template = "主色={{ accent }}\n边框={{border.hex}}ff\n文字={{onAccent}}";
    fs::write(&tpl, template).unwrap();
    let args = ["export", "--config", cfg_str, "--template", tpl_str];
    assert_eq!(run(&args), "主色=#aabbcd\n边框=234567ff\n文字=#1a1b26");
    assert_eq!(fs::read_to_string(&tpl).unwrap(), template);
    assert_eq!(fs::read_to_string(&cfg).unwrap(), source);
    let literal = format!("$(touch {})", marker.display());
    fs::write(&tpl, &literal).unwrap();
    assert_eq!(run(&args), literal);
    for bad in [
        "{{font}}",
        "{{accent",
        "{{}}",
        "{{accent.rgb}}",
        "{{env.HOME}}",
        "{{exec whoami}}",
        "{{ {{accent}} }}",
    ] {
        fs::write(&tpl, bad).unwrap();
        fail(&args);
    }
    fs::write(&tpl, vec![0xff]).unwrap();
    fail(&args);
    fs::write(&tpl, vec![b'x'; 65_537]).unwrap();
    fail(&args);
    assert!(!marker.exists());
    fs::write(
        &cfg,
        "version=2\n[theme]\naccent='#000000'\n[theme.palette]\naccent='#FFFFFF'",
    )
    .unwrap();
    for action in ["check", "export"] {
        let output = command()
            .args([action, "--config", cfg_str])
            .output()
            .unwrap();
        assert!(output.status.success());
        let warnings = String::from_utf8(output.stderr).unwrap();
        assert!(
            warnings.contains("contrast")
                && warnings.contains("theme.accent overrides theme.palette.accent")
        );
        if action == "export" {
            let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(json["colors"]["accent"], "#000000");
        } else {
            assert_eq!(output.stdout, b"OK ses\n");
        }
    }
    for bad in [
        "[theme]\naccent='#xyzxyz'",
        "[theme]\npreset='typo'",
        "[theem]\npreset='ses'",
    ] {
        fs::write(&cfg, bad).unwrap();
        fail(&["check", "--config", cfg_str]);
        fail(&["export", "--config", cfg_str]);
    }
    fs::write(&cfg, "[theme]\naccent = 'PRIVATE_INVALID_EXAMPLE'").unwrap();
    let error = command()
        .args(["export", "--config", cfg_str])
        .output()
        .unwrap();
    assert!(!error.status.success());
    assert!(error.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&error.stderr).contains("PRIVATE_INVALID_EXAMPLE"));
    fs::remove_file(&tpl).unwrap();
    fs::remove_file(&cfg).unwrap();
    fs::remove_dir(&dir).unwrap();
}

#[test]
fn arguments_and_conflicts_fail_before_emitting_data() {
    for bad in [
        &["install"][..],
        &["list", "--preset", "ses"],
        &["show", "--preset"],
        &["export", "--format", "command"],
        &["export", "--format", "template"],
        &[
            "export",
            "--preset",
            "ses",
            "--config",
            "examples/daily.toml",
        ],
        &[
            "export",
            "--format",
            "json",
            "--template",
            "examples/daily.toml",
        ],
        &["export", "--preset", "ses", "--preset", "tokyo-night"],
        &["export", "--out", "/dev/null"],
        &["export", "--template", "."],
        &["check", "--config", "."],
        &["check", "--format", "json"],
    ] {
        fail(bad);
    }
}

#[test]
fn shipped_application_fragments_cover_both_color_encodings() {
    for name in Theme::presets() {
        let theme = Theme::from_preset(name).unwrap();
        for file in [
            "alacritty.toml",
            "foot.ini",
            "kitty.conf",
            "fuzzel.ini",
            "gtk.css",
            "niri.kdl",
        ] {
            let path = format!("examples/themes/{file}.tmpl");
            let output = ses::theme::command(
                ["export", "--preset", name, "--template", &path]
                    .into_iter()
                    .map(String::from),
            )
            .unwrap();
            assert!(!output.contains("{{"), "{file} {name}");
            let accent = theme.accent.to_string();
            match file {
                "alacritty.toml" => {
                    let parsed: serde_json::Value = toml::from_str(&output).unwrap();
                    assert_eq!(parsed["colors"]["cursor"]["cursor"], accent);
                    assert_eq!(
                        parsed["colors"]["selection"]["text"],
                        theme.on_accent.to_string()
                    );
                }
                "foot.ini" => {
                    assert!(output.contains(&format!("selection-background={}\n", &accent[1..])))
                }
                "fuzzel.ini" => {
                    assert!(output.contains(&format!("selection={}ff\n", &accent[1..])))
                }
                "kitty.conf" => assert!(output.contains(&format!("cursor {accent}\n"))),
                "gtk.css" => assert!(output.contains(&format!("background-color: {accent};"))),
                "niri.kdl" => assert!(output.contains(&format!("active-color \"{accent}\""))),
                _ => unreachable!(),
            }
        }
    }
}
