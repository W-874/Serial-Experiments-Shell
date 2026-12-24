//! Public v2 declarations, legacy import and layout invariants.
use ses::{
    config::{
        Config,
        Module::{self, *},
        command, defaults,
    },
    layout::{Capabilities, Layout},
};
use std::path::Path;

fn parse(text: &str) -> Config {
    Config::parse(text).unwrap()
}

#[test]
fn declarations_do_not_inherit_desktop_services() {
    for text in ["", "# empty", "version=2\n[theme]\npreset='ses'"] {
        let cfg = parse(text);
        assert!(!cfg.bar.enable && Module::ALL.iter().all(|m| !cfg.enabled(*m)));
    }
    for text in [
        "layout.center=['clock']",
        "modules.clock.enable=true",
        "modules.clock.format='%H:%M'",
    ] {
        let cfg = parse(text);
        assert_eq!(cfg.bar.center, [Clock]);
        assert!(Module::ALL.iter().all(|m| cfg.enabled(*m) == (*m == Clock)));
        assert!(cfg.control_center.pinned.is_empty());
    }
    let cfg = parse("layout.left=['launcher']");
    assert_eq!(cfg.bar.left, [Launcher]);
    assert_eq!(cfg.bar.entries().count(), 1);
    let cfg = parse("layout.hidden=['launcher','tray']\nmodules.launcher.enable=true");
    assert!(cfg.enabled(Launcher) && !cfg.enabled(Tray) && !cfg.bar.enable);
}

#[test]
fn explicit_intent_wins_and_sensitive_features_are_announced() {
    let cfg = parse(
        "layout.right=['tray','notifications','bluetooth','network']\nlayout.control-center=['clipboard','power-profiles']\nmodules.bluetooth.enable=false",
    );
    assert_eq!(cfg.bar.right, [Tray, Notifications, Network]);
    assert!(cfg.local(Controls));
    assert_eq!(cfg.control_center.pinned, [Clipboard, PowerProfiles]);
    assert!(!cfg.services.network_agent && !cfg.services.bluetooth_agent);
    for text in [
        "tray ownership",
        "notification service",
        "clipboard contents",
        "explicitly disabled",
    ] {
        assert!(cfg.resolved.warnings.iter().any(|s| s.contains(text)));
    }
    let cfg = parse("modules.clipboard.enable=true\nlayout.control-center=[]");
    assert!(cfg.enabled(Clipboard) && cfg.control_center.pinned.is_empty());
    assert!(cfg.resolved.warnings.is_empty());
    let cfg = parse("modules.tray.enable=false\nlayout.right=['tray']");
    assert!(!cfg.enabled(Tray) && !cfg.bar.enable);
}

#[test]
fn inherit_fields_replace_arrays_and_resolve_each_output() {
    let cfg = parse(
        r#"
layout.left=["launcher","workspaces"]
layout.center=["clock"]
layout.height=34
modules.wallpaper.enable=true
modules.clock.format="%F"
[outputs.A]
layout.left=[]
layout.right=["audio"]
modules.wallpaper.enable=false
[outputs.B]
layout.enable=false
[outputs.C]
enable=false
[outputs.D]
modules.wallpaper.image="/missing.png"
"#,
    );
    assert_eq!(cfg.bar_for("A").height, 34);
    assert!(cfg.bar_for("A").left.is_empty());
    assert_eq!(cfg.bar_for("A").right, [Audio]);
    assert_eq!(cfg.screen("A").clock_format(), "%F");
    assert!(!cfg.on_output("A", Wallpaper));
    assert!(cfg.on_output("B", Wallpaper) && !cfg.bar_for("B").enable);
    assert!(!cfg.on_output("C", Wallpaper) && !cfg.bar_for("C").enable);
    assert!(cfg.screen("D").resolved.local_wall);
    assert!(!cfg.on_output("B", Audio) && cfg.enabled(Audio));
}

#[test]
fn narrow_layouts_do_not_overlap_and_anchors_stay_on_screen() {
    let caps = Capabilities {
        workspaces: 22,
        tray_items: 60,
        clock_width: 100,
        ..Default::default()
    };
    for text in [
        "left=['clock','audio']\ncenter=['workspaces']\nright=['tray','power']",
        "left=['launcher']\ncenter=['window-title']\nright=['network','clock']",
        "left=[]\ncenter=['workspaces','clock']\nright=[]",
        "left=['launcher','window-title','media']\ncenter=['workspaces','clock']\nright=['network','audio','tray','power','control-center']\ncontrol-center=['microphone','clipboard']",
    ] {
        let cfg = parse(&format!("[layout]\n{text}"));
        for w in [512, 800, 960, 1024, 1280, 1366, 1536, 1920] {
            let layout = Layout::measure(&cfg, &caps, "DP-1", w);
            let mut end = 0;
            for slot in &layout.slots {
                let r = slot.rect;
                assert!(r.x >= end && r.w > 0 && r.x + r.w <= w);
                end = r.x + r.w;
                let p = layout.panel_rect(slot.module, w, (360, 300));
                assert!(p.x >= 0 && p.x + p.w <= w);
            }
            assert!(layout.slot(Clock).is_some());
        }
    }
}

#[test]
fn reports_original_fields_and_never_echoes_values() {
    for (input, hint) in [
        ("modules.wallpapper.enable=true", "wallpaper"),
        ("modules.notification.enable=true", "notifications"),
        ("layout.right=['notifcation']", "notifications"),
        ("modules.wallpaper.mode='PRIVATE'", "fill"),
        ("modules.wallpaper.color='PRIVATE'", "#RRGGBB"),
        ("modules.audio.volumeLimit=101", "volumeLimit"),
        ("modules.tray.maxItems='PRIVATE'", "invalid type"),
        ("layout.center=['clock','clock']", "duplicate"),
    ] {
        let error = Config::parse(&format!("# prelude\n\n{input}")).unwrap_err();
        assert!(
            error.contains(hint) && error.contains("line 3,") && !error.contains("PRIVATE"),
            "{error}"
        );
        assert_eq!(error.matches("line ").count(), 1);
    }
    assert!(Config::parse("modules.tray=true\nlayout.right=['tray']").is_err());
}

#[test]
fn released_examples_are_read_only_inputs_and_preserve_ownership() {
    for name in [
        "fixtures/legacy/example.toml",
        "fixtures/legacy/compact.toml",
        "tests/fixtures/defaults-v1.toml",
        "example.toml",
        "examples/full.toml",
        "examples/daily.toml",
        "examples/standalone.toml",
        "examples/multi-output.toml",
    ] {
        let original = std::fs::read_to_string(name).unwrap();
        let old = parse(&original);
        let migration =
            command(["migrate", "--config", name].map(String::from).into_iter()).unwrap();
        let new = parse(&migration);
        assert!(new.resolved.declarative);
        for m in [Clipboard, Notifications, Tray] {
            assert_eq!(old.enabled(m), new.enabled(m), "{name} {m:?}");
        }
        assert_eq!(old.services, new.services);
        assert_eq!(std::fs::read_to_string(name).unwrap(), original);
        assert!(Config::read(Path::new(name), false, true).is_ok());
    }
    let standard = parse(&defaults().unwrap());
    let built_in = Config::default();
    for &m in Module::ALL {
        if !matches!(m, Display | Keyboard) {
            assert_eq!(standard.local(m), built_in.local(m), "{m:?}");
        }
    }
}

#[test]
fn old_exclusions_override_implicit_but_not_explicit_pins() {
    for version in ["", "version=1\n"] {
        let doc = format!("{version}[controlCenter]\nexclude=['microphone']");
        let cfg = parse(&doc);
        assert!(!cfg.control_center.pinned.contains(&Mic));
        assert!(cfg.control_center.pinned.contains(&Lock));
        assert!(Config::parse(&format!("{doc}\npinned=['microphone']")).is_err());
    }
}

#[test]
fn show_preserves_output_only_modules() {
    let path = "examples/declarative/multi-monitor.toml";
    let show = command(["show", "--config", path].map(String::from).into_iter()).unwrap();
    let cfg = parse(&show);
    assert!(cfg.on_output("DP-1", Tray));
    assert!(!cfg.on_output("HDMI-A-1", Tray));
    assert!(!cfg.on_output("DP-2", Clock));
    assert_eq!(cfg.bar_for("DP-1").right, [Tray, Audio, Network]);
}

#[test]
fn explicit_regions_never_repopulate_from_enabled_modules() {
    let base = "version=2\nmodules.launcher.enable=true\nmodules.clock.enable=true\nmodules.audio.enable=true\nmodules.clipboard.enable=true\n";
    let auto = parse(base);
    assert_eq!(auto.bar.left, [Launcher]);
    assert_eq!(auto.bar.center, [Clock]);
    assert_eq!(auto.bar.right, [Audio, Controls]);
    assert_eq!(auto.control_center.pinned, [Clipboard]);
    assert!(auto.control_center.auto_collect);

    let blank = parse(&format!(
        "{base}layout.left=[]\nlayout.center=[]\nlayout.right=[]"
    ));
    assert!(!blank.bar.enable);
    assert!(blank.bar.entries().next().is_none());
    assert!(blank.local(Audio) && blank.local(Controls));
    assert_eq!(blank.control_center.pinned, [Clipboard]);

    let exact = parse(&format!(
        "{base}layout.right=['network']\nlayout.control-center=[]"
    ));
    assert_eq!(exact.bar.right, [Network]);
    assert!(exact.control_center.pinned.is_empty());
    assert!(!exact.control_center.auto_collect);
    assert!(exact.local(Audio) && exact.local(Clipboard));
}

#[test]
fn an_output_can_move_an_inherited_item_without_repeating_every_region() {
    let cfg = parse(
        "layout.right=['network','audio']\noutputs.A.layout.left=['audio']\noutputs.B.layout.right=[]",
    );
    assert_eq!(cfg.bar_for("A").left, [Audio]);
    assert_eq!(cfg.bar_for("A").right, [Network]);
    assert!(cfg.bar_for("B").right.is_empty());
    assert_eq!(cfg.bar_for("C").right, [Network, Audio]);
    assert!(
        Config::parse("outputs.A.layout.left=['audio']\noutputs.A.layout.center=['audio']")
            .is_err()
    );
}

#[test]
fn reject_session_settings_on_any_output_even_when_off_or_inherited() {
    for (module, field, value) in [
        ("clipboard", "privacy", "true"),
        ("clipboard", "historyLimit", "20"),
        ("clipboard", "maxBytes", "65536"),
        ("clipboard", "filterSensitive", "false"),
        ("clipboard", "shortNumberFilter", "'off'"),
        ("notifications", "historyLimit", "60"),
        ("notifications", "timeoutMs", "1000"),
        ("notifications", "quiet", "true"),
        ("launcher", "history", "false"),
        ("network", "agent", "true"),
        ("bluetooth", "agent", "true"),
        ("audio", "volumeLimit", "42"),
        ("osd", "timeoutMs", "1200"),
    ] {
        let key = format!("modules.{module}.{field}");
        let source = format!(
            "version=2\n{key}={value}\noutputs.DP-1.enable=false\noutputs.DP-1.{key}={value}"
        );
        let message = Config::parse(&source).unwrap_err();
        assert!(
            message.starts_with("line 4,")
                && message.contains("outputs.DP-1")
                && message.contains(&key)
                && message.contains("session-wide")
                && message.contains("outside outputs"),
            "{message}"
        );
    }
    for module in ["notifications", "tray", "clipboard"] {
        let input =
            format!("modules.{module}.enable=false\noutputs.A.modules.{module}.enable=true");
        assert!(Config::parse(&input).unwrap_err().contains("session-wide"));
    }
    let cfg = parse(
        "modules.clipboard.privacy=true\noutputs.A.layout.right=['clipboard']\noutputs.A.modules.notifications.popups=false\noutputs.A.modules.notifications.maxVisible=1\noutputs.A.modules.launcher.terminal=['foot']\noutputs.A.modules.tray.maxItems=3",
    );
    let a = cfg.screen("A");
    assert!(a.clipboard.privacy && a.local(Clipboard));
    assert!(!a.notifications.popups);
    assert_eq!(a.notifications.max_visible, 1);
    assert_eq!(a.launcher.terminal, ["foot"]);
    assert_eq!(a.tray.max_items, 3);
}

#[test]
fn version_selection_preserves_legacy_defaults_without_guessing_mixed_syntax() {
    let implicit = parse("theme.preset='ses'");
    assert!(implicit.local(Audio) && !implicit.resolved.declarative);
    assert!(
        implicit
            .resolved
            .warnings
            .iter()
            .any(|w| w.contains("version = 1"))
    );
    let legacy = parse("version=1");
    assert!(legacy.local(Audio) && !legacy.resolved.declarative);
    for text in [
        "",
        "version=2",
        "version=2\ntheme.preset='ses'",
        "theme.preset='ses'\nlayout.center=['clock']",
    ] {
        let cfg = parse(text);
        assert!(cfg.resolved.declarative && !cfg.local(Audio));
    }
    for text in [
        "version=3",
        "version=1\nlayout.right=[]",
        "version=2\nbar.height=28",
        "modules.audio=true\nlayout.left=['audio']",
    ] {
        assert!(Config::parse(text).is_err(), "{text}");
    }
}

#[test]
fn migrate_preserves_legacy_wallpaper_and_osd_targets() {
    let root = std::env::temp_dir().join(format!("ses-config-migrate-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("old.toml");
    let old = "modules.wallpaper=true\nmodules.osd=true\nosd.output='A'\noutputs.A.wallpaper.enable=false\noutputs.B.osd.enable=true";
    std::fs::write(&path, old).unwrap();
    let run = |args: &[&str]| {
        command(
            args.iter()
                .copied()
                .chain(["--config", path.to_str().unwrap()])
                .map(String::from),
        )
        .unwrap()
    };
    let upgraded = parse(&run(&["migrate"]));
    assert!(!upgraded.on_output("A", Wallpaper));
    assert!(upgraded.on_output("B", Wallpaper));
    assert_eq!(upgraded.wallpaper.mode, ses::config::WallpaperMode::Solid);
    assert_eq!(upgraded.screen("B").osd.output, "A");
    let a = parse(&run(&["show", "--output", "A"]));
    assert!(!a.local(Wallpaper));
    assert!(!a.local(Display) && !a.local(Keyboard));
    std::fs::write(&path, "layout.center=['clock']").unwrap();
    let clock = parse(&run(&["show"]));
    assert!(clock.clock_calendar() && !clock.local(Calendar));
    std::fs::write(
        &path,
        "layout.center=['clock']\nmodules.calendar.enable=false",
    )
    .unwrap();
    assert!(!parse(&run(&["show"])).clock_calendar());
    std::fs::write(&path, "layout.right=[]").unwrap();
    assert!(run(&["migrate"]).starts_with("version = 2\n"));
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
