use chrono::Datelike;
use ses::backend::{
    Command, Mock, SessionAction, Slider,
    compositor::{Compositor, MockDesktop},
};
use ses::config::{Config, Module, Module::*};
use ses::layout::Rect;
use ses::preview;
use ses::ui::{Action, Frame, Key, Page, Shell};
use ses_components::{Item, TIMEOUT};
use std::time::{Duration, Instant};

const SCREEN: &str = "eDP-1";
fn open(name: &str) -> Shell {
    let (mut shell, root) = preview::sample(name, Config::default()).unwrap();
    assert!(shell.open(SCREEN, root.unwrap(), false));
    shell
}
fn frame_at(shell: &Shell, w: i32, h: i32) -> Frame {
    let desktop = MockDesktop::default().desktop(SCREEN);
    let layout = shell.layout(SCREEN, w, &desktop);
    shell.panel_frame(&layout, w, h, None).unwrap()
}
fn frame(shell: &Shell) -> Frame {
    frame_at(shell, 1366, 768)
}
fn keys(shell: &mut Shell, keys: &[Key], now: Instant) {
    for key in keys {
        shell.key(&frame(shell), key.clone(), now);
    }
}
fn page(shell: &Shell) -> &Page {
    &shell.panel.as_ref().unwrap().location.page
}
fn click(shell: &mut Shell, x: f64, y: f64, now: Instant) {
    let f = frame(shell);
    let t = f.hit(x, y).unwrap();
    shell.activate(SCREEN, t.action.clone(), t.value(x), now);
}

#[test]
fn every_primary_target_has_a_unique_action_a_name_and_a_non_overlapping_hit_box() {
    for name in preview::SCENES {
        let (mut shell, Some(root)) = preview::sample(name, Config::default()).unwrap() else {
            continue;
        };
        assert!(shell.open(SCREEN, root, false));
        for w in [320, 480, 720, 1366, 2560] {
            let frame = frame_at(&shell, w, 768);
            for (i, target) in frame.targets.iter().enumerate() {
                assert!(!target.name.trim().is_empty());
                assert!(target.rect.w > 0 && target.rect.h > 0);
                assert_eq!(
                    target.rect.intersect(frame.scene.bounds()),
                    Some(target.rect),
                    "{name} {target:?}"
                );
                assert_eq!(
                    frame
                        .hit(target.rect.cx() as f64, target.rect.cy() as f64)
                        .unwrap()
                        .action,
                    target.action
                );
                for other in &frame.targets[..i] {
                    assert_ne!(target.action, other.action, "{name}");
                    assert_eq!(
                        target.rect.intersect(other.rect),
                        None,
                        "{name} {target:?} {other:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn direct_switch_keeps_one_panel_and_keyboard_focus_is_local() {
    let mut s = open("hub");
    let now = Instant::now();
    keys(&mut s, &[Key::Down], now);
    assert!(s.panel.as_ref().unwrap().focused().is_some());
    for (screen, m) in [
        (SCREEN, Network),
        (SCREEN, Bluetooth),
        ("HDMI-A-1", Bluetooth),
    ] {
        s.activate(screen, Action::Entry(m), None, now);
        let p = s.panel.as_ref().unwrap();
        assert_eq!(p.root, m);
        assert_eq!(p.output, screen);
        assert_eq!(p.focused(), None);
    }
    s.activate("HDMI-A-1", Action::Entry(Bluetooth), None, now);
    assert!(s.panel.is_none());
    assert!(s.open(SCREEN, Network, false));
    click(&mut s, 336., 16., now);
    assert!(s.deadline().is_some());
    keys(&mut s, &[Key::Escape], now);
    assert!(s.panel.is_none() && s.deadline().is_none());
}

#[test]
fn media_timer_has_one_owner_and_does_not_run_after_close() {
    let mut s = open("hub");
    let position = |s: &Shell| s.state().media.track.as_ref().unwrap().position;
    assert!(s.playing());
    s.progress(2);
    assert_eq!(position(&s), 94);
    s.command(Command::PlayPause);
    assert!(!s.playing());
    s.progress(3);
    assert_eq!(position(&s), 94);
    s.command(Command::PlayPause);
    s.progress(104);
    assert_eq!(position(&s), 1);
    assert_eq!(s.state().media.track.as_ref().unwrap().name, "Twilight");
    s.open(SCREEN, Audio, false);
    assert!(!s.playing());
    s.close();
    s.progress(2);
    assert_eq!(position(&s), 1);
    let s = open("no-media");
    assert!(frame(&s).find(&Action::Seek).is_none());
    assert_eq!(frame(&s).find(&Action::ShowNotice(0)).unwrap().rect.y, 51);
    let s = open("no-notifications");
    assert!(frame(&s).find(&Action::Today).is_some());
}

#[test]
fn calendar_wraps_year_and_notifications_scroll_independently() {
    let now = Instant::now();
    let mut mock = Mock::default();
    mock.0.notices.items = vec![mock.0.notices.items[0].clone(); 8];
    for (i, n) in mock.0.notices.items.iter_mut().enumerate() {
        n.generation = i;
        n.id = i as u32 + 1;
    }
    let mut s = Shell::new(
        Config::parse("[modules]\nnotifications=true").unwrap(),
        mock,
        preview::time(),
    );
    s.open(SCREEN, Clock, false);
    keys(&mut s, &[Key::Right], now);
    assert_eq!(s.panel.as_ref().unwrap().month.year(), 2027);
    click(&mut s, 430., 24., now);
    assert_eq!(s.panel.as_ref().unwrap().month.month(), 12);
    let f = frame_at(&s, 320, 360);
    assert_eq!(f.scene.bounds(), Rect::new(0, 0, 320, 334));
    assert_eq!(f.max_scroll, 266);
    s.scroll(&f, 3, Some((50., 180.)));
    let p = s.panel.as_ref().unwrap();
    assert_eq!(p.notification_offset, 3);
    assert_eq!(p.location.scroll, 0);
    s.scroll(&f, 2, Some((50., 30.)));
    assert_eq!(s.panel.as_ref().unwrap().location.scroll, 84);
    s.key(&frame_at(&s, 320, 360), Key::End, now);
    let f = frame_at(&s, 320, 360);
    let active = f
        .find(s.panel.as_ref().unwrap().focused().unwrap())
        .unwrap();
    assert_eq!(active.rect.intersect(f.scene.bounds()), Some(active.rect));
    for _ in 0..7 {
        s.key(&frame_at(&s, 320, 360), Key::PageDown, now);
    }
    let p = s.panel.as_ref().unwrap();
    assert_eq!(p.location.scroll, f.max_scroll);
    assert_eq!(p.notification_offset, 3);
    // A focused row keeps its visual position while paging within notices.
    s.key(&frame_at(&s, 320, 360), Key::Home, now);
    for _ in 0..6 {
        s.key(&frame_at(&s, 320, 360), Key::Next, now);
    }
    for index in 4..=6 {
        s.key(&frame_at(&s, 320, 360), Key::PageDown, now);
        let p = s.panel.as_ref().unwrap();
        assert_eq!(p.focused(), Some(&Action::ShowNotice(index)));
        assert_eq!(p.notification_offset, index);
    }
    let offset = s.panel.as_ref().unwrap().location.scroll;
    s.key(&frame_at(&s, 320, 360), Key::PageDown, now);
    assert_eq!(s.panel.as_ref().unwrap().location.scroll, offset + 42);
    s.command(Command::Clear);
    assert_eq!(s.panel.as_ref().unwrap().notification_offset, 0);
}

#[test]
fn focus_is_not_a_connection_and_credentials_do_not_survive_a_panel() {
    let mut s = open("network");
    let now = Instant::now();
    keys(&mut s, &[Key::Next, Key::Next, Key::Next, Key::Next], now);
    assert_eq!(s.panel.as_ref().unwrap().focused(), Some(&Action::Wifi(1)));
    assert_eq!(s.state().wifi.connected, Some(0));
    keys(&mut s, &[Key::Enter], now);
    assert_eq!(page(&s), &Page::Network(1));
    assert!(s.approval().is_none());
    keys(&mut s, &[Key::Escape], now);
    assert_eq!(s.panel.as_ref().unwrap().focused(), Some(&Action::Wifi(1)));
    keys(&mut s, &[Key::Enter, Key::End, Key::Enter], now);
    let stale = s.approval().unwrap().token;
    s.edit_approval(stale, Some("testonly"));
    s.close();
    assert!(s.approval().is_none());
    s.open(SCREEN, Network, false);
    click(&mut s, 90., 110., now);
    keys(&mut s, &[Key::End, Key::Enter], now);
    let token = s.approval().unwrap().token;
    assert_ne!(stale, token);
    s.edit_approval(stale, Some("testonly"));
    assert!(s.approval().unwrap().detail.is_empty());
    keys(&mut s, &[Key::Enter], now);
    assert!(s.approval().unwrap().invalid);
    assert_eq!(s.state().wifi.connected, Some(0));
    s.edit_approval(token, Some("testonly"));
    assert_eq!(*s.approval().unwrap().detail, "••••••••");
    keys(&mut s, &[Key::Enter], now);
    assert!(s.approval().is_none());
    assert_eq!(s.state().wifi.connected, Some(1));
    click(&mut s, 90., 110., now);
    keys(&mut s, &[Key::End, Key::Enter], now);
    assert!(matches!(page(&s), Page::Disconnect(1, _)));
    keys(&mut s, &[Key::Escape], now);
    assert_eq!(s.state().wifi.connected, Some(1));
    keys(&mut s, &[Key::End, Key::Enter, Key::End, Key::Enter], now);
    assert_eq!(s.state().wifi.connected, None);
    assert_eq!(page(&s), &Page::Main(Network));
    click(&mut s, 90., 110., now);
    assert_eq!(s.state().wifi.connected, None);
    keys(&mut s, &[Key::End, Key::Enter], now);
    assert_eq!(s.state().wifi.connected, Some(1));
}

#[test]
fn scanning_allows_selection_and_pair_only_does_not_connect_or_trust() {
    let mut s = open("bluetooth");
    let now = Instant::now();
    s.command(Command::Scan(Bluetooth));
    click(&mut s, 130., 110., now);
    assert_eq!(page(&s), &Page::Device(1));
    s.command(Command::PairAndConnect(1));
    assert!(!s.state().bluetooth.devices[1].paired);
    click(&mut s, 130., 112., now);
    let d = &s.state().bluetooth.devices[1];
    assert!(d.paired && !d.connected && !d.trusted);
    s.command(Command::SetDeviceConnected(1, true));
    assert!(!s.state().bluetooth.devices[1].connected);
    click(&mut s, 130., 110., now);
    keys(&mut s, &[Key::End, Key::Enter], now);
    let d = &s.state().bluetooth.devices[1];
    assert!(d.paired && d.connected && !d.trusted);
}

#[test]
fn paired_devices_and_audio_share_only_confirmed_mock_state() {
    let mut s = open("bluetooth");
    let now = Instant::now();
    let confirm = [Key::End, Key::Enter];
    click(&mut s, 130., 110., now);
    assert_eq!(page(&s), &Page::Device(1));
    assert!(!s.state().bluetooth.devices[1].paired);
    keys(&mut s, &confirm, now);
    assert!(s.state().bluetooth.devices[1].connected);
    click(&mut s, 130., 110., now);
    assert!(
        !frame(&s)
            .targets
            .iter()
            .any(|t| matches!(t.action, Action::Page(Page::Remove(..))))
    );
    click(&mut s, 130., 112., now);
    assert!(matches!(page(&s), Page::Trust(1, _)));
    assert!(!s.state().bluetooth.devices[1].trusted);
    keys(&mut s, &confirm, now);
    assert!(s.state().bluetooth.devices[1].trusted);
    click(&mut s, 130., 110., now);
    keys(&mut s, &confirm, now);
    assert!(!s.state().bluetooth.devices[1].connected);
    click(&mut s, 130., 110., now);
    click(&mut s, 130., 112., now);
    assert!(matches!(page(&s), Page::Remove(Bluetooth, 1, _)));
    assert!(s.state().bluetooth.devices[1].paired);
    keys(&mut s, &confirm, now);
    assert!(!s.state().bluetooth.devices[1].paired);
    s.command(Command::Bluetooth);
    assert!(
        s.state().bluetooth.bluetooth_on,
        "unconfirmed writes are inert"
    );
    s.activate(SCREEN, Action::Page(Page::RadioPower(Bluetooth)), None, now);
    keys(&mut s, &confirm, now);
    assert!(!s.state().bluetooth.bluetooth_on);
    assert_eq!(s.state().audio.output, Some(0));
    assert_eq!(s.state().audio.outputs, ["内置扬声器"]);
    s.open(SCREEN, Audio, false);
    assert!(
        frame(&s)
            .find(&Action::Device(Command::SelectOutput(1)))
            .is_none()
    );
    keys(&mut s, &[Key::Home, Key::Right, Key::Right, Key::Left], now);
    assert_eq!(s.state().audio.volume, 66);
    let f = frame(&s);
    let track = f
        .find(&Action::Adjust(Slider::Volume))
        .unwrap()
        .track
        .unwrap();
    assert_eq!(track, Rect::new(54, 24, 238, 10));
    click(&mut s, track.cx() as f64, 29., now);
    assert_eq!(s.state().audio.volume, 50);
    s.adjust(Slider::App(1), -90);
    assert_eq!(s.state().audio.apps[1].1, 0);
    assert_eq!(s.state().audio.apps[0].1, 64);
    s.adjust(Slider::Brightness, 50);
    assert_eq!(s.state().level(Slider::Brightness), Some(100));
}

#[test]
fn disabled_actions_do_not_leak_via_collection_or_nested_controls() {
    let mut s = open("collected");
    let now = Instant::now();
    keys(&mut s, &[Key::Home, Key::Enter], now);
    assert_eq!(page(&s), &Page::Main(Bluetooth));
    click(&mut s, 20., 20., now);
    assert_eq!(page(&s), &Page::Main(Controls));
    assert_eq!(
        s.panel.as_ref().unwrap().focused(),
        Some(&Action::Page(Page::Main(Bluetooth)))
    );
    let mut cfg = s.cfg.clone();
    for m in [Bluetooth, Brightness, Lock, Night] {
        cfg.modules.insert(m, false);
    }
    cfg.control_center.pinned.extend([Bluetooth, Brightness]);
    s.reload(cfg);
    assert!(!s.open(SCREEN, Bluetooth, false));
    s.open(SCREEN, Controls, false);
    let f = frame(&s);
    assert_eq!(f.targets.len(), 3);
    s.open(SCREEN, Power, false);
    assert_eq!(frame(&s).targets.len(), 4);
    assert!(!open("hub").cfg.enabled(Module::Nearby));
    let (mut no_battery, _) = preview::sample("no-battery", Config::default()).unwrap();
    assert!(!no_battery.open(SCREEN, Battery, false));
}

#[test]
fn destructive_mock_operations_need_a_separate_confirmation() {
    let mut s = open("power");
    let now = Instant::now();
    for (x, a) in [
        (180., SessionAction::Logout),
        (252., SessionAction::Reboot),
        (324., SessionAction::Shutdown),
    ] {
        click(&mut s, x, 30., now);
        assert_eq!(page(&s), &Page::Confirm(a));
        keys(&mut s, &[Key::Escape], now);
        assert_eq!(page(&s), &Page::Main(Power));
    }
    keys(&mut s, &[Key::End, Key::Enter, Key::End, Key::Enter], now);
    assert!(matches!(page(&s), Page::Message(text) if text.contains("未执行")));
    keys(&mut s, &[Key::Escape], now);
    assert!(s.panel.is_none());
}

#[test]
fn nearby_exact_action_cancel_timeout_retry_and_focus_restore() {
    let mut s = open("nearby");
    let now = Instant::now();
    keys(&mut s, &[Key::Next, Key::Next], now);
    let row = s.panel.as_ref().unwrap().focused().unwrap().clone();
    keys(&mut s, &[Key::Enter], now);
    assert_eq!(
        serde_json::to_string(s.nearby.as_ref().unwrap().pending().unwrap()).unwrap(),
        include_str!("../fixtures/action.json").trim()
    );
    keys(&mut s, &[Key::Escape], now);
    assert_eq!(s.panel.as_ref().unwrap().focused(), Some(&row));
    assert!(s.deadline().is_none());
    keys(&mut s, &[Key::Enter], now);
    assert!(s.expire(now + TIMEOUT));
    assert_eq!(s.panel.as_ref().unwrap().focused(), Some(&row));
    keys(&mut s, &[Key::Enter, Key::End, Key::Enter], now + TIMEOUT);
    let f = frame(&s);
    assert_eq!(
        s.panel.as_ref().unwrap().focused(),
        Some(&f.targets[1].action)
    );
    assert_ne!(row, f.targets[1].action);
    s.activate(SCREEN, row, None, now);
    assert!(s.deadline().is_none());
    let ext = s.nearby.as_mut().unwrap();
    let _ = ext.receive(ext.generation(), b"bad");
    let bad = frame(&s);
    assert_eq!(bad.targets.len(), 1);
    assert_eq!(bad.targets[0].action, Action::Retry);
    keys(&mut s, &[Key::Next, Key::Enter], now);
    assert!(s.nearby.as_ref().unwrap().live());
    let stale = frame(&s).targets[1].action.clone();
    s.close();
    s.activate(SCREEN, stale, None, now);
    assert!(s.deadline().is_none());
}

#[test]
fn offline_visibility_is_shared_and_limited_to_ten_minutes() {
    let mut s = open("nearby");
    let now = Instant::now();
    let visible = |s: &Shell| {
        matches!(
            s.nearby.as_ref().unwrap().snapshot().unwrap().items[0],
            Item::Toggle { value: true, .. }
        )
    };
    keys(&mut s, &[Key::Home, Key::Enter], now);
    s.close();
    assert!(visible(&s));
    assert_eq!(s.deadline(), Some(now + Duration::from_secs(600)));
    s.open("DP-1", Nearby, false);
    assert!(visible(&s));
    s.expire(now + Duration::from_secs(600));
    assert!(!visible(&s));
    assert!(s.deadline().is_none());
}

#[test]
fn disabled_output_shortcuts_stay_unavailable_in_related_panels() {
    let cfg = Config::parse("version=2\nlayout.right=['audio','bluetooth','power','lock']\noutputs.eDP-1.modules.audio.enable=false\noutputs.eDP-1.modules.lock.enable=false").unwrap();
    let mut s = Shell::new(cfg, Mock::default(), preview::time());
    let now = Instant::now();
    for output in [SCREEN, "DP-2"] {
        assert!(s.open(output, Bluetooth, false));
        s.activate(output, Action::Page(Page::Device(0)), None, now);
        let audio = Action::Page(Page::Main(Audio));
        assert_eq!(frame(&s).find(&audio).is_some(), output != SCREEN);
        s.activate(output, audio, None, now);
        assert_eq!(page(&s) == &Page::Main(Audio), output != SCREEN);
        assert!(s.open(output, Power, false));
        let lock = Action::Page(Page::Confirm(SessionAction::Lock));
        assert_eq!(frame(&s).find(&lock).is_some(), output != SCREEN);
        s.activate(output, lock, None, now);
        assert_eq!(page(&s) == &Page::Main(Power), output == SCREEN);
    }
}
