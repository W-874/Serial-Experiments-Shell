use super::*;
use crate::backend::native::radio::fixtures::{objects, value};

const WIFI: &str = "/test/wifi";
const CURRENT: &str = "/test/ap1";
const ACTIVE_PATH: &str = "/test/active";

fn ap(signal: u8, protected: bool, ssid: &[u8]) -> PropMap {
    PropMap::from([
        ("Flags".into(), value(u32::from(protected))),
        ("WpaFlags".into(), value(0u32)),
        (
            "RsnFlags".into(),
            value(if protected { 0x100u32 } else { 0 }),
        ),
        ("Ssid".into(), value(ssid.to_vec())),
        ("Strength".into(), value(signal)),
    ])
}

fn snapshot(active_state: u32, wifi_state: u32) -> Objects {
    let visible: Vec<Path> = [
        CURRENT,
        "/test/ap2",
        "/test/ap3",
        "/test/hidden",
        "/test/other",
    ]
    .map(Path::from)
    .into();
    objects(
        keep,
        [
            (
                MANAGER,
                NM,
                PropMap::from([
                    ("State".into(), value(70u32)),
                    ("WirelessEnabled".into(), value(true)),
                ]),
            ),
            (
                WIFI,
                WIRELESS,
                PropMap::from([
                    ("ActiveAccessPoint".into(), value(Path::from(CURRENT))),
                    ("AccessPoints".into(), value(visible)),
                    ("LastScan".into(), value(72i64)),
                ]),
            ),
            (
                WIFI,
                DEVICE,
                PropMap::from([
                    ("State".into(), value(wifi_state)),
                    ("StateReason".into(), value((wifi_state, 7u32))),
                    (
                        "AvailableConnections".into(),
                        value(vec![Path::from("/test/profile")]),
                    ),
                    ("HwAddress".into(), value("must not be retained".to_owned())),
                ]),
            ),
            (
                "/test/wired",
                DEVICE,
                PropMap::from([
                    ("State".into(), value(100u32)),
                    ("DeviceType".into(), value(1u32)),
                ]),
            ),
            (
                "/test/vpn",
                ACTIVE,
                PropMap::from([("State".into(), value(2u32)), ("Vpn".into(), value(true))]),
            ),
            (
                ACTIVE_PATH,
                ACTIVE,
                PropMap::from([("State".into(), value(active_state))]),
            ),
            (CURRENT, AP, ap(19, true, b"Radio\xff")),
            ("/test/ap2", AP, ap(96, true, b"Radio\xff")),
            ("/test/ap3", AP, ap(72, false, b"Radio\xff")),
            ("/test/other", AP, ap(52, true, b"Radio\xfe")),
            ("/test/hidden", AP, ap(40, true, &[0; 8])),
        ],
    )
}

#[test]
fn bar_projection_has_no_profile_reads_or_unconnected_rows() {
    let cache = snapshot(2, 100);
    let (mut ids, mut data) = overview(&cache).unwrap();
    assert!(data.online && data.wired && data.vpn && data.wifi_on);
    assert!(available(&cache, &ids, false).is_empty());
    assert_eq!(available(&cache, &ids, true), [Path::from("/test/profile")]);
    assert!(
        cache
            .property::<String>(&WIFI.into(), DEVICE, "HwAddress")
            .is_none()
    );
    rows(&cache, &mut ids, &mut data, &Profiles::default(), false);
    assert_eq!(data.connected, Some(0));
    assert_eq!(data.networks.len(), 1);
    assert_eq!(data.networks[0].signal, 19);
}

#[test]
fn raw_ssids_and_security_are_distinct_and_current_ap_wins_over_strength() {
    let cache = snapshot(2, 100);
    let (mut ids, mut data) = overview(&cache).unwrap();
    rows(&cache, &mut ids, &mut data, &Profiles::default(), true);
    assert_eq!(data.networks.len(), 3);
    assert_eq!(ids.rows[0].ap, CURRENT);
    assert_eq!(data.networks[0].signal, 19);
    assert_eq!(data.networks.iter().filter(|n| n.secured).count(), 2);
    // Two different byte sequences decode to the same user-facing string.
    assert!(data.networks.iter().all(|n| n.name == "Radio�"));
    let cache = snapshot(1, 50);
    let (mut ids, mut data) = overview(&cache).unwrap();
    rows(&cache, &mut ids, &mut data, &Profiles::default(), true);
    assert!(data.connecting && data.connected.is_none());
    assert!(data.networks.iter().any(|n| n.signal == 96));
}

#[test]
fn wait_for_the_specific_active_connection_and_a_new_scan_timestamp() {
    let mut op = Operation {
        device: WIFI.into(),
        revision: 1,
        due: Instant::now(),
        goal: Goal::Activate {
            target: Target {
                ap: CURRENT.into(),
                ssid: b"Radio\xff".to_vec(),
                auth: Auth::Protected(0x100),
                profile: Some("/test/profile".into()),
                ambiguous: false,
                edit: None,
            },
            uuid: None,
            previous: vec![],
            active: Some(ACTIVE_PATH.into()),
            seen: false,
        },
    };
    for (state, wifi, expected) in [
        (1, 50, None),
        (2, 100, Some(Feedback::Success)),
        (4, 30, Some(Feedback::AgentRequired)),
    ] {
        let cache = snapshot(state, wifi);
        assert_eq!(op.observed(&cache, &overview(&cache).unwrap().0), expected);
    }
    let cache = snapshot(2, 100);
    let (ids, _) = overview(&cache).unwrap();
    op.goal = Goal::Scan(72);
    assert_eq!(op.observed(&cache, &ids), None);
    op.goal = Goal::Scan(71);
    assert_eq!(op.observed(&cache, &ids), Some(Feedback::Success));
}
