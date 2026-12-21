use super::*;
use crate::backend::native::radio::fixtures::{objects, value};

const RADIO: &str = "/fixture/adapter";
const PEER: &str = "/fixture/headset";

fn cache(connected: bool, percent: u8) -> Objects {
    objects(
        keep,
        [
            (
                RADIO,
                ADAPTER,
                PropMap::from([("Powered".into(), value(true))]),
            ),
            (
                PEER,
                DEVICE,
                PropMap::from([
                    ("Adapter".into(), value(Path::from(RADIO))),
                    ("Connected".into(), value(connected)),
                    ("Paired".into(), value(true)),
                    ("Alias".into(), value("00-00-00-00-00-00".to_string())),
                    ("Name".into(), value("耳机\nFixture".to_string())),
                    ("Icon".into(), value("audio-headset".to_string())),
                ]),
            ),
            (
                PEER,
                BATTERY,
                PropMap::from([("Percentage".into(), value(percent))]),
            ),
            (
                "/fixture/keyboard",
                DEVICE,
                PropMap::from([
                    ("Adapter".into(), value(Path::from(RADIO))),
                    ("Class".into(), value(0x0540u32)),
                    ("Paired".into(), value(false)),
                    ("Connected".into(), value(false)),
                ]),
            ),
        ],
    )
}

#[test]
fn only_visible_lists_include_unpaired_peers() {
    let cache = cache(true, 101);
    let (ids, data) = snapshot(&cache, &Targets::default(), false);
    assert_eq!(data.devices.len(), 1);
    assert_eq!(data.devices[0].name, "耳机Fixture");
    assert_eq!(data.devices[0].battery, None);
    assert_eq!(data.devices[0].kind, DeviceKind::Headphones);
    let (_, panel) = snapshot(&cache, &ids, true);
    assert_eq!(panel.devices[1].kind, DeviceKind::Keyboard);
    assert_eq!(panel.devices[1].name, "未命名设备");
}

#[test]
fn battery_change_preserves_actions_but_connection_change_rejects_a_stale_toggle() {
    let mut view = View::new();
    let (ids, data) = snapshot(&cache(false, 53), &view.targets, true);
    assert!(view.update(ids, data, Status::Ready, Feedback::Idle));
    let request = Request {
        command: Command::ToggleDevice(0),
        revision: view.revision,
    };
    let settings = Settings {
        panel: true,
        ..Default::default()
    };
    let (ids, data) = snapshot(&cache(false, 50), &view.targets, true);
    assert!(view.update(ids, data, Status::Ready, Feedback::Idle));
    assert_eq!(request.revision, view.revision);
    let connect = Operation::new(&view, settings, request).unwrap();
    let connecting = cache(false, 50);
    assert_eq!(connect.observed(&connecting, false), None);
    let connected = cache(true, 50);
    assert_eq!(connect.observed(&connected, true), None);
    assert_eq!(connect.observed(&connected, false), Some(Feedback::Success));
    let (ids, data) = snapshot(&connected, &view.targets, true);
    assert!(view.update(ids, data, Status::Ready, Feedback::Idle));
    assert!(matches!(
        Operation::new(&view, settings, request),
        Err(Feedback::Stale)
    ));
}

#[test]
fn pairing_requires_an_opt_in_and_read_only_blocks_every_write() {
    let mut view = View::new();
    let (ids, data) = snapshot(&cache(false, 53), &view.targets, true);
    view.update(ids, data, Status::Ready, Feedback::Idle);
    let settings = Settings {
        panel: true,
        ..Default::default()
    };
    let request = |command| Request {
        command,
        revision: view.revision,
    };
    let pair = request(Command::Pair(1));
    assert!(matches!(
        Operation::new(&view, settings, pair),
        Err(Feedback::AgentRequired)
    ));
    let external = Settings {
        external_agents: true,
        ..settings
    };
    assert!(Operation::new(&view, external, pair).is_ok());
    let native = Settings {
        native_agent: true,
        ..settings
    };
    assert!(Operation::new(&view, native, pair).is_ok());
    assert!(matches!(
        Operation::new(
            &view,
            Settings {
                panel: false,
                ..native
            },
            pair
        ),
        Err(Feedback::Stale)
    ));
    let read_only = Settings {
        read_only: true,
        ..external
    };
    for cmd in [
        Command::Bluetooth,
        Command::Pair(1),
        Command::ToggleDevice(0),
        Command::Scan(Module::Bluetooth),
    ] {
        assert!(matches!(
            Operation::new(&view, read_only, request(cmd)),
            Err(Feedback::Denied)
        ));
    }
}
