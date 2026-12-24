//! UI contract for live observations. No driver, sockets or host services.
//! The recorder exposes exactly what an interaction would send to a provider.
use ses::{
    backend::{
        Backend, Command, Device, DeviceKind, Feedback, Health, Network, Slider, State, Status,
        Track, compositor::Desktop,
    },
    config::{Config, Module},
    preview,
    ui::{Action, Frame, Key, Page, Shell},
};
use std::{cell::RefCell, rc::Rc, time::Instant};

const SCREEN: &str = "test";
type Log = Rc<RefCell<Vec<Command>>>;

struct Recorder(State, Log);
impl Backend for Recorder {
    fn state(&self) -> &State {
        &self.0
    }
    fn send(&mut self, cmd: Command) -> Result<(), &'static str> {
        self.1.borrow_mut().push(cmd);
        Ok(())
    }
    fn advance(&mut self, _: u32) {}
}

fn open(s: State, module: Module) -> (Shell, Log) {
    let log = Log::default();
    let mut shell = Shell::new(Config::default(), Recorder(s, log.clone()), preview::time());
    assert!(shell.open(SCREEN, module, false));
    (shell, log)
}

fn frame(shell: &Shell, width: i32) -> Frame {
    let layout = shell.layout(SCREEN, width, &Desktop::default());
    shell.panel_frame(&layout, width, 768, None).unwrap()
}

fn status(status: Status) -> State {
    let mut s = State::unobserved(false);
    s.health.fill(Health {
        status,
        revision: 17,
        feedback: Feedback::Idle,
    });
    s
}

fn observed() -> State {
    let mut s = status(Status::Ready);
    let label = "长名称 · 音響試験 🎧 Mixed".repeat(8);
    s.audio.volume = 51;
    s.audio.outputs = vec![label.clone(), "Line out".into()];
    s.audio.output = Some(0);
    s.audio.mic_on = true;
    s.audio.inputs = vec!["USB".into()];
    s.audio.input = Some(0);
    s.audio.apps = vec![(label.clone(), 47)];
    s.backlight.current = 81;
    s.backlight.maximum = 100;
    s.backlight.writable = true;
    s.battery.percent = Some(87);
    s.wifi.wifi_on = true;
    s.wifi.wifi_available = true;
    s.wifi.networks = vec![Network {
        name: label.clone(),
        signal: 65,
        saved: true,
        secured: true,
        auto_connect: false,
    }];
    s.bluetooth.bluetooth_on = true;
    s.bluetooth.devices = vec![Device {
        name: label.clone(),
        kind: DeviceKind::Headphones,
        battery: Some(73),
        paired: true,
        trusted: false,
        connected: true,
    }];
    s.media.track = Some(Track {
        name: label.clone(),
        artist: label,
        duration: 200,
        position: 30,
        playing: true,
    });
    s.media.anchor = Some(Instant::now());
    s.media.rate_milli = 1000;
    s.media.players = 2;
    s.media.can_next = true;
    s.media.can_toggle = true;
    s.media.can_seek = true;
    s
}

#[test]
fn unknown_data_produces_no_levels_or_destructive_targets() {
    for value in [
        Status::Unsupported,
        Status::Unavailable,
        Status::Disabled,
        Status::Loading,
        Status::Error,
    ] {
        let s = status(value);
        assert!(!s.is_mock() && !s.has_output() && !s.has_input());
        assert_eq!(s.level(Slider::Volume), None);
        assert_eq!(s.level(Slider::Brightness), None);
        assert!(s.battery.percent.is_none() && s.media.track.is_none() && s.network().is_none());
        for module in [
            Module::Network,
            Module::Bluetooth,
            Module::Audio,
            Module::Battery,
            Module::Brightness,
        ] {
            // Permanent absence hides the battery entry. A panel opened
            // while discovery was still loading must also degrade safely.
            let shell = if module == Module::Battery && value == Status::Unsupported {
                let mut shell = Shell::new(
                    Config::default(),
                    Recorder(s.clone(), Log::default()),
                    preview::time(),
                );
                assert!(!shell.open(SCREEN, module, false));
                shell.panel = open(status(Status::Loading), module).0.panel;
                shell
            } else {
                open(s.clone(), module).0
            };
            let f = frame(&shell, 1366);
            assert!(f.targets.is_empty());
            let text = format!("{:?}", f.scene);
            assert!(text.contains(value.label()));
            assert!(!text.contains("0%"));
        }
    }
}

#[test]
fn native_panels_preserve_unique_targets_and_bounds_with_long_labels() {
    for module in [
        Module::Clock,
        Module::Network,
        Module::Bluetooth,
        Module::Audio,
        Module::Battery,
        Module::Brightness,
        Module::Controls,
        Module::Power,
    ] {
        let (shell, log) = open(observed(), module);
        for width in [320, 360, 480, 683, 720, 1366] {
            let f = frame(&shell, width);
            assert!(f.scene.w <= width && f.scene.h <= 742 && f.scene.h > 0);
            for (i, target) in f.targets.iter().enumerate() {
                assert!(!target.name.is_empty());
                assert_eq!(
                    target.rect.intersect(f.scene.bounds()),
                    Some(target.rect),
                    "{module:?} {target:?}"
                );
                for other in &f.targets[..i] {
                    assert_ne!(target.action, other.action);
                    assert!(
                        target.rect.intersect(other.rect).is_none(),
                        "{module:?} {target:?} {other:?}"
                    );
                }
            }
        }
        assert!(log.borrow().is_empty());
    }
}

#[test]
fn read_only_removes_all_hardware_writes_and_does_not_install_mock_notifications() {
    let mut s = observed();
    s.read_only = true;
    s.media.can_next = false;
    s.media.can_toggle = false;
    s.media.can_seek = false;
    for m in [
        Module::Clock,
        Module::Network,
        Module::Bluetooth,
        Module::Audio,
        Module::Battery,
        Module::Brightness,
        Module::Controls,
        Module::Power,
    ] {
        let (shell, _) = open(s.clone(), m);
        assert!(!shell.available(Module::Notifications));
        assert!(!shell.available(Module::Night));
        let f = frame(&shell, 1366);
        assert!(f.targets.iter().all(|t| match t.action {
            Action::Device(cmd) => cmd == Command::CyclePlayer,
            Action::ConfirmDevice(..) | Action::Seek | Action::Adjust(_) | Action::Scan(_) => false,
            _ => true,
        }));
    }
}

#[test]
fn network_requires_the_matching_confirmation_page_output_and_revision() {
    let (mut shell, log) = open(observed(), Module::Network);
    let now = Instant::now();
    let action = Action::ConfirmDevice(Command::Connect(0), 17);
    shell.activate(SCREEN, action.clone(), None, now);
    assert!(log.borrow().is_empty());
    shell.activate(SCREEN, Action::Wifi(0), None, now);
    assert!(frame(&shell, 1366).find(&action).is_some());
    shell.activate("other", action.clone(), None, now);
    for invalid in [
        Action::ConfirmDevice(Command::Connect(0), 16),
        Action::ConfirmDevice(Command::Connect(1), 17),
        Action::ConfirmDevice(Command::Wifi, 17),
    ] {
        shell.activate(SCREEN, invalid, None, now);
    }
    assert!(log.borrow().is_empty());
    shell.activate(SCREEN, action.clone(), None, now);
    shell.activate(SCREEN, action, None, now);
    assert_eq!(log.borrow().as_slice(), &[Command::Connect(0)]);
    assert_eq!(
        shell.panel.unwrap().location.page,
        Page::Main(Module::Network)
    );
}

#[test]
fn radio_power_keyboard_confirmation_is_explicit_and_escape_is_inert() {
    for (m, cmd) in [
        (Module::Bluetooth, Command::Bluetooth),
        (Module::Network, Command::Wifi),
    ] {
        let (mut shell, log) = open(observed(), m);
        let now = Instant::now();
        for keys in [
            vec![Key::Home, Key::Enter, Key::Escape],
            vec![Key::Home, Key::Enter],
        ] {
            for key in keys {
                shell.key(&frame(&shell, 1366), key, now);
            }
            assert!(log.borrow().is_empty());
        }
        let f = frame(&shell, 1366);
        assert!(f.find(&Action::ConfirmDevice(cmd, 17)).is_some());
        // The header is a safe Back target. The last item is Confirm.
        assert_eq!(f.targets[0].action, Action::Back);
        assert_eq!(
            f.targets.last().unwrap().action,
            Action::ConfirmDevice(cmd, 17)
        );
        for key in [Key::End, Key::Enter] {
            shell.key(&frame(&shell, 1366), key, now);
        }
        assert_eq!(log.borrow().as_slice(), &[cmd]);
    }
}

#[test]
fn unknown_media_position_does_not_start_a_timer_and_capabilities_gate_buttons() {
    let mut s = observed();
    s.media.anchor = None;
    let (shell, _) = open(s, Module::Clock);
    assert!(!shell.playing());
    let f = frame(&shell, 1366);
    assert!(f.find(&Action::Device(Command::Skip(-1))).is_none());
    assert!(f.find(&Action::Device(Command::Skip(1))).is_some());
    assert!(f.find(&Action::Device(Command::CyclePlayer)).is_some());
    let (mut shell, _) = open(observed(), Module::Clock);
    assert!(shell.playing());
    shell.close();
    assert!(!shell.playing());
}

#[test]
fn ambiguous_wifi_never_offers_or_accepts_a_connect_action() {
    let mut s = observed();
    s.wifi.network_details.unavailable.push(0);
    let (mut shell, log) = open(s, Module::Network);
    let now = Instant::now();
    shell.activate(SCREEN, Action::Wifi(0), None, now);
    for cmd in [Command::Connect(0), Command::ConnectNew(0)] {
        let action = Action::ConfirmDevice(cmd, 17);
        assert!(frame(&shell, 1366).find(&action).is_none());
        shell.activate(SCREEN, action, None, now);
    }
    assert!(log.borrow().is_empty());
}

#[test]
fn disconnect_requires_confirmed_current_wifi_revision_and_origin() {
    let mut s = observed();
    s.wifi.connected = Some(0);
    s.wifi.network_details.can_disconnect = true;
    let (mut shell, log) = open(s, Module::Network);
    let now = Instant::now();
    let confirm = Action::ConfirmDevice(Command::Disconnect, 17);
    shell.activate(SCREEN, Action::Wifi(0), None, now);
    shell.activate(SCREEN, confirm.clone(), None, now);
    let open = Action::Page(Page::Disconnect(0, 17));
    assert!(frame(&shell, 1366).find(&open).is_some());
    shell.activate(SCREEN, open, None, now);
    assert!(frame(&shell, 1366).find(&confirm).is_some());
    shell.activate(
        SCREEN,
        Action::ConfirmDevice(Command::Disconnect, 16),
        None,
        now,
    );
    shell.activate("other", confirm.clone(), None, now);
    assert!(log.borrow().is_empty());
    shell.activate(SCREEN, confirm.clone(), None, now);
    shell.activate(SCREEN, confirm, None, now);
    assert_eq!(log.borrow().as_slice(), &[Command::Disconnect]);
    assert_eq!(
        shell.panel.unwrap().location.page,
        Page::Main(Module::Network)
    );
}

#[test]
fn mock_and_native_observations_share_pixels_and_actions() {
    use ses::backend::{Mock, Provider, Source};
    let mut cfg = Config::default();
    cfg.modules.insert(Module::PowerProfiles, true);
    cfg.modules.insert(Module::Notifications, true);
    let mut mock = Mock::default();
    // Exclude demonstration-only compositor messages on both transports.
    for m in [Module::Display, Module::Keyboard] {
        cfg.modules.insert(m, false);
    }
    // A different transport, with exactly the same observed facts.
    mock.0.media.stepped = false;
    let mut observations = mock.0.clone();
    observations.source = Source::Native;
    let mut simulated = Shell::new(cfg.clone(), mock, preview::time());
    let mut observed = Shell::new(cfg, Recorder(observations, Log::default()), preview::time());
    for module in [
        Module::Audio,
        Module::Mic,
        Module::Battery,
        Module::PowerProfiles,
        Module::Network,
        Module::Bluetooth,
        Module::Brightness,
        Module::Clock,
        Module::Notifications,
        Module::Controls,
        Module::Power,
    ] {
        assert!(simulated.open(SCREEN, module, false));
        assert!(observed.open(SCREEN, module, false));
        for w in [320, 720, 1366] {
            let a = frame(&simulated, w);
            let b = frame(&observed, w);
            assert_eq!(a.scene, b.scene, "{module:?}");
            assert_eq!(a.targets.len(), b.targets.len());
            for (x, y) in a.targets.iter().zip(&b.targets) {
                assert_eq!(
                    (&x.action, x.rect, x.track, &x.name),
                    (&y.action, y.rect, y.track, &y.name)
                );
            }
        }
    }
    assert_eq!(
        observed.state().health(Provider::Audio),
        simulated.state().health(Provider::Audio)
    );
}

#[test]
fn synthetic_failures_use_the_same_unavailable_view_without_actionable_rows() {
    use ses::backend::{Mock, Provider};
    for (status, feedback) in [
        (Status::Loading, Feedback::Idle),
        (Status::Unavailable, Feedback::Idle),
        (Status::Error, Feedback::Denied),
        (Status::Error, Feedback::Failed),
        (Status::Unsupported, Feedback::Idle),
    ] {
        let mut mock = Mock::default();
        mock.report(Provider::Network, status, feedback);
        assert!(mock.state().network().is_none());
        assert!(mock.send(Command::Disconnect).is_err());
        let label = mock.state().health(Provider::Network).label();
        let (s, _) = open(mock.0, Module::Network);
        let view = frame(&s, 1366);
        assert!(view.targets.is_empty());
        let scene = format!("{:?}", view.scene);
        assert!(scene.contains(label));
        assert!(!scene.contains("serial port"));
    }
}

#[test]
fn missing_readings_are_distinct_from_zero_in_the_bar_and_panels() {
    let mut state = status(Status::Ready);
    for (read_only, expected) in [(false, "native"), (true, "readOnly")] {
        state.read_only = read_only;
        assert_eq!(
            Recorder(state.clone(), Log::default()).diagnostics()["mode"],
            expected
        );
    }
    let mut shell = open(status(Status::Ready), Module::Controls).0;
    shell.cfg.bar.right = vec![Module::Controls];
    let controls = frame(&shell, 1366);
    let text = format!("{:?}", controls.scene);
    assert!(
        text.contains("无法读取电量") && text.contains("暂无读数"),
        "{text}"
    );
    assert!(!text.contains("0%"));
    assert!(
        !controls
            .targets
            .iter()
            .any(|t| matches!(t.action, Action::Adjust(_)))
    );
    shell.cfg.bar.right = vec![
        Module::Battery,
        Module::Brightness,
        Module::Audio,
        Module::Mic,
    ];
    let desktop = Desktop::default();
    let layout = shell.layout(SCREEN, 1366, &desktop);
    for entry in [
        Module::Title,
        Module::Workspaces,
        Module::Night,
        Module::Nearby,
    ] {
        assert!(layout.slot(entry).is_none());
    }
    let bar = shell.bar(SCREEN, 1366, &desktop, &layout, None);
    assert!(!bar.targets.iter().any(|t| t.name.contains('%')));
    assert!(layout.slot(Module::Mic).is_none());
    // An actual input without a default still needs a route picker.
    let mut unrouted = status(Status::Ready);
    unrouted.audio.inputs.push("Mic 1".into());
    let mut picker = open(unrouted, Module::Controls).0;
    picker.cfg.bar.right = vec![Module::Mic];
    let layout = picker.layout(SCREEN, 1366, &desktop);
    let bar = picker.bar(SCREEN, 1366, &desktop, &layout, None);
    let target = bar.find(&Action::Entry(Module::Mic)).unwrap();
    assert_eq!(target.name, "没有默认音频输入");
    picker.activate(SCREEN, target.action.clone(), None, Instant::now());
    assert!(
        frame(&picker, 1366)
            .find(&Action::Device(Command::SelectInput(0)))
            .is_some()
    );
    for m in [
        Module::Brightness,
        Module::Battery,
        Module::Audio,
        Module::Mic,
        Module::Media,
        Module::Clock,
        Module::Controls,
        Module::Bluetooth,
        Module::Network,
        Module::Power,
    ] {
        assert!(shell.open(SCREEN, m, false));
        let panel = frame(&shell, 1366);
        let content = format!(
            "{:?} {:?}",
            panel.scene,
            panel
                .targets
                .iter()
                .map(|target| &target.name)
                .collect::<Vec<_>>()
        );
        for term in [
            "0%", "Mock", "Demo", "Backend", "Fixture", "Native", "模拟", "测试", "示例", "Desktop",
        ] {
            assert!(!content.contains(term), "{m:?}: {content}");
        }
    }
    let mut zero = status(Status::Ready);
    zero.battery.percent = Some(0);
    zero.backlight.maximum = 100;
    for module in [Module::Brightness, Module::Battery] {
        let shell = open(zero.clone(), module).0;
        assert!(format!("{:?}", frame(&shell, 1366).scene).contains("0%"));
    }
}

#[test]
fn media_tooltips_do_not_invent_a_position_or_duration() {
    let mut state = observed();
    state.media.anchor = None;
    let track = state.media.track.as_mut().unwrap();
    track.position = 0;
    track.duration = 0;
    state.media.can_seek = false;
    let shell = open(state.clone(), Module::Media).0;
    let view = frame(&shell, 1366);
    assert!(!view.targets.iter().any(|t| t.name.contains("00:00")));
    state.media.track.as_mut().unwrap().duration = 120;
    state.media.can_seek = true;
    let shell = open(state, Module::Media).0;
    let view = frame(&shell, 1366);
    assert!(
        view.find(&Action::Seek)
            .unwrap()
            .name
            .contains("--:-- / 02:00")
    );
}

#[test]
fn only_absent_hardware_disappears_from_both_bar_and_controls() {
    use Module::*;
    use ses::backend::Provider;
    let cfg = Config::parse(
        "version=2\nlayout.right=['battery','brightness','bluetooth','power-profiles','microphone','control-center']\nlayout.control-center=['battery','brightness','bluetooth','power-profiles','microphone','media']"
    ).unwrap();
    let now = preview::time();
    let render = |state| {
        let shell = Shell::new(cfg.clone(), Recorder(state, Log::default()), now);
        shell.layout(SCREEN, 1024, &Desktop::default())
    };
    let mut s = observed();
    s.bluetooth.bluetooth_on = false;
    s.bluetooth.devices.clear();
    s.media = Default::default();
    s.health[Provider::Battery as usize].status = Status::Unsupported;
    s.health[Provider::Backlight as usize].status = Status::Unsupported;
    let layout = render(s.clone());
    for m in [Battery, Brightness] {
        assert!(layout.slot(m).is_none());
        assert!(!layout.collection.pinned.contains(&m));
    }
    assert!(layout.slot(Bluetooth).is_some());
    assert_eq!(
        layout.collection.pinned,
        [Bluetooth, PowerProfiles, Mic, Media]
    );

    s.health[Provider::Bluetooth as usize].status = Status::Unsupported;
    s.health[Provider::Profiles as usize].status = Status::Unavailable;
    s.health[Provider::Profiles as usize].feedback = Feedback::NoOwner;
    s.audio.inputs.clear();
    let layout = render(s.clone());
    assert_eq!(layout.collection.pinned, [Media]);
    for m in [Mic, Bluetooth, PowerProfiles] {
        assert!(layout.slot(m).is_none());
    }

    // Temporary service and permission errors are not hardware removal.
    s.health[Provider::Battery as usize].status = Status::Unavailable;
    s.health[Provider::Backlight as usize].status = Status::Error;
    s.health[Provider::Backlight as usize].feedback = Feedback::Denied;
    s.health[Provider::Bluetooth as usize].status = Status::Ready;
    let layout = render(s);
    assert_eq!(
        layout.collection.pinned,
        [Battery, Brightness, Bluetooth, Media]
    );
    for m in [Battery, Brightness, Bluetooth] {
        assert!(layout.slot(m).is_some());
    }
}

#[test]
fn profile_picker_returns_to_controls_without_a_battery() {
    use Module::*;
    use ses::backend::{PowerMode, Provider};
    let cfg = Config::parse("version=2\nlayout.control-center=['power-profiles']").unwrap();
    let mut s = observed();
    s.health[Provider::Battery as usize].status = Status::Unsupported;
    s.profiles.modes = vec![PowerMode::Balanced];
    let mut shell = Shell::new(cfg, Recorder(s, Log::default()), preview::time());
    assert!(shell.open(SCREEN, Controls, false));
    let action = Action::Page(Page::Main(PowerProfiles));
    assert!(frame(&shell, 1024).find(&action).is_some());
    shell.activate(SCREEN, action, None, Instant::now());
    let profiles = frame(&shell, 1024);
    assert!(profiles.find(&Action::Back).is_some());
    assert!(
        profiles
            .find(&Action::ConfirmDevice(
                Command::Profile(PowerMode::Balanced),
                17
            ))
            .is_some()
    );
    shell.activate(SCREEN, Action::Back, None, Instant::now());
    assert_eq!(shell.panel.unwrap().location.page, Page::Main(Controls));
}

#[test]
fn backlight_is_named_consistently_on_external_outputs_without_claiming_ddc() {
    let mut state = observed();
    state.backlight.device = "selected-backlight".into();
    state.backlight.writable = false;
    let mut shell = open(state, Module::Brightness).0;
    for name in ["eDP-1", "HDMI-A-1"] {
        let desktop = Desktop::default();
        let layout = shell.layout(name, 1024, &desktop);
        let bar = shell.bar(name, 1024, &desktop, &layout, None);
        let hint = &bar.find(&Action::Entry(Module::Brightness)).unwrap().name;
        assert!(hint.contains("selected-backlight") && !hint.contains(name));
        assert!(shell.open(name, Module::Brightness, false));
        let panel = frame(&shell, 1024);
        let text = format!("{:?}", panel.scene);
        assert!(text.contains("selected-backlight") && text.contains("亮度控制服务不可用"));
        assert!(panel.find(&Action::Adjust(Slider::Brightness)).is_none());
    }
}
