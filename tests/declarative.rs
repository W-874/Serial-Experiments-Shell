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
    assert_eq!(cfg.bar.right, [Tray, Notifications, Network, Controls]);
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
