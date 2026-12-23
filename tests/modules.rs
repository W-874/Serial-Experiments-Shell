//! Check the boundaries exposed to callers without a Wayland server.
use ses::{
    backend::{
        Backend, Command, Mock, Slider, State,
        compositor::{Compositor, MockDesktop},
    },
    config::{Config, Module},
    preview,
    ui::{Action, Key, Shell},
};
use std::time::Instant;

const OUTPUT: &str = "eDP-1";

#[test]
fn each_disabled_id_stays_disabled_even_when_pinned_or_on_another_output() {
    let desktop = MockDesktop::default().desktop(OUTPUT);
    for &module in Module::ALL {
        let id = module.id();
        let pinned = if module.collectable() {
            format!("[controlCenter]\npinned=['{id}']\n")
        } else {
            String::new()
        };
        let cfg = Config::parse(&format!(
            "{pinned}[extensions.nearby]\nenable=true\n[modules]\n{id}=false\n\
             [outputs.DP-1]\nright=['control-center']"
        ))
        .unwrap();
        let mut shell = Shell::new(cfg, Mock::default(), preview::time());
        assert!(!shell.available(module), "{id}");
        assert!(!shell.open(OUTPUT, module, false), "{id}");
        for (name, width) in [(OUTPUT, 1366), ("DP-1", 420)] {
            let layout = shell.layout(name, width, &desktop);
            assert!(layout.slot(module).is_none(), "{id}");
            assert!(!layout.collection.automatic.contains(&module), "{id}");
            assert!(!layout.collection.pinned.contains(&module), "{id}");
            assert_eq!(
                layout.slot(Module::Clock).is_some(),
                module != Module::Clock
            );
        }
    }
}

#[test]
fn hub_sections_are_independent_and_need_no_bar() {
    for mask in 0..8 {
        let mut cfg = Config::default();
        cfg.bar.enable = false;
        for (i, module) in [Module::Media, Module::Calendar, Module::Notifications]
            .into_iter()
            .enumerate()
        {
            cfg.modules.insert(module, mask & (1 << i) != 0);
        }
        let mut shell = Shell::new(cfg, Mock::default(), preview::time());
        assert_eq!(shell.open(OUTPUT, Module::Clock, false), mask != 0);
        let layout = shell.layout(OUTPUT, 1366, &MockDesktop::default().desktop(OUTPUT));
        assert!(layout.slots.is_empty());
        assert_eq!(layout.height, 0);
        let view = shell.panel_frame(&layout, 1366, 768, None);
        if mask == 0 {
            assert!(view.is_none());
            continue;
        }
        let frame = view.unwrap();
        assert_eq!(frame.find(&Action::Seek).is_some(), mask & 1 != 0);
        assert_eq!(shell.playing(), mask & 1 != 0);
        assert_eq!(frame.find(&Action::Today).is_some(), mask & 2 != 0);
        assert_eq!(frame.notification_area.is_some(), mask & 4 != 0);
    }
}

// One provider overrides volume commands, forwarding the remaining device
// actions. The actual panel requests and consumes the provider's result.
#[derive(Default)]
struct CappedVolume(Mock);

impl Backend for CappedVolume {
    fn state(&self) -> &State {
        self.0.state()
    }
    fn send(&mut self, command: Command) -> Result<(), &'static str> {
        match command {
            Command::Set(Slider::Volume, level) => {
                self.0.send(Command::Set(Slider::Volume, level.min(65)))
            }
            other => self.0.send(other),
        }
    }
    fn advance(&mut self, seconds: u32) {
        self.0.advance(seconds);
    }
}

#[test]
fn replacing_volume_preserves_unrelated_device_actions_and_all_ui_paths() {
    let cfg = Config::parse("[bar]\nright=['control-center']").unwrap();
    let mut shell = Shell::new(cfg, CappedVolume::default(), preview::time());
    let layout = shell.layout(OUTPUT, 1366, &MockDesktop::default().desktop(OUTPUT));
    assert!(layout.collection.automatic.contains(&Module::Audio));
    let now = Instant::now();
    shell.open(OUTPUT, Module::Audio, false);
    let panel = |s: &Shell| s.panel_frame(&layout, 1366, 768, None).unwrap();
    shell.key(&panel(&shell), Key::Home, now);
    shell.key(&panel(&shell), Key::Right, now);
    assert_eq!(shell.state().audio.volume, 65);

    shell.open(OUTPUT, Module::Controls, false);
    let frame = panel(&shell);
    let volume = frame.find(&Action::Adjust(Slider::Volume)).unwrap();
    assert_eq!(volume.name, "音量 65%");
    shell.activate(OUTPUT, volume.action.clone(), Some(100), now);
    assert_eq!(shell.state().audio.volume, 65);
    let brightness = frame.find(&Action::Adjust(Slider::Brightness)).unwrap();
    shell.activate(OUTPUT, brightness.action.clone(), Some(100), now);
    assert_eq!(shell.state().level(Slider::Brightness), Some(100));
}

#[test]
fn independent_media_calendar_and_microphone_with_no_bar_clock_or_audio_panel() {
    use Module::*;
    let mut cfg = Config::default();
    cfg.bar.enable = false;
    cfg.modules.extend([(Clock, false), (Audio, false)]);
    let mut shell = Shell::new(cfg, Mock::default(), preview::time());
    let layout = shell.layout(OUTPUT, 1366, &MockDesktop::default().desktop(OUTPUT));
    for kind in [Media, Calendar, Mic] {
        assert!(shell.open(OUTPUT, kind, false));
        let frame = shell.panel_frame(&layout, 1366, 768, None).unwrap();
        assert_eq!(frame.scene.w, 360);
        assert_eq!(frame.find(&Action::Seek).is_some(), kind == Media);
        assert_eq!(shell.playing(), kind == Media);
        assert_eq!(frame.find(&Action::Today).is_some(), kind == Calendar);
        assert_eq!(
            frame.find(&Action::Device(Command::Mic)).is_some(),
            kind == Mic
        );
        assert!(frame.find(&Action::Adjust(Slider::Volume)).is_none());
        assert!(frame.notification_area.is_none());
    }
}

#[test]
fn exclusive_names_and_profiles_are_opt_in_even_for_simulation() {
    use Module::*;
    let cfg = Config::default();
    for module in [
        Notifications,
        Tray,
        PowerProfiles,
        Clipboard,
        Osd,
        Wallpaper,
    ] {
        assert!(!cfg.enabled(module), "{module:?}");
    }
    let mut shell = Shell::new(cfg, Mock::default(), preview::time());
    assert!(!shell.open(OUTPUT, Notifications, false));
    assert!(!shell.open(OUTPUT, PowerProfiles, false));
    let cfg = Config::parse(
        "[modules]\nnotifications=true\npower-profiles=true\ntray=true\nclipboard=true",
    )
    .unwrap();
    shell.reload(cfg.clone());
    assert!(shell.open(OUTPUT, Notifications, false));
    assert!(shell.open(OUTPUT, PowerProfiles, false));
    assert!(!shell.available(Tray) && !shell.available(Clipboard));
    let mut limited = cfg.clone();
    limited.services.read_only = true;
    shell.reload(limited);
    assert!(shell.state().read_only());
    assert!(!shell.available(Notifications));
    shell.reload(cfg.clone());
    assert!(shell.available(Notifications));
    let mut forced = Shell::new(cfg, Mock::new(true), preview::time());
    forced.reload(Config::default());
    assert!(forced.state().read_only());
}
