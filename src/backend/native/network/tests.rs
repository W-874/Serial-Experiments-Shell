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
    let (mut ids, mut data) = overview(&cache, false).unwrap();
    assert!(data.online && data.wired && data.vpn && data.wifi_on);
    assert!(available(&cache, &ids, false).is_empty());
    assert_eq!(available(&cache, &ids, true), [Path::from("/test/profile")]);
    assert!(
        cache
            .property::<String>(&WIFI.into(), DEVICE, "HwAddress")
            .is_none()
    );
    rows(
        &cache,
        &mut ids,
        &mut data,
        &Profiles::default(),
        false,
        &[],
    );
    assert_eq!(data.connected, Some(0));
    assert_eq!(data.networks.len(), 1);
    assert_eq!(data.networks[0].signal, 19);
}

#[test]
fn raw_ssids_and_security_are_distinct_and_current_ap_wins_over_strength() {
    let cache = snapshot(2, 100);
    let (mut ids, mut data) = overview(&cache, false).unwrap();
    rows(&cache, &mut ids, &mut data, &Profiles::default(), true, &[]);
    assert_eq!(data.networks.len(), 3);
    assert_eq!(ids.rows[0].ap, CURRENT);
    assert_eq!(data.networks[0].signal, 19);
    assert_eq!(data.networks.iter().filter(|n| n.secured).count(), 2);
    // Two different byte sequences decode to the same user-facing string.
    assert!(data.networks.iter().all(|n| n.name == "Radio�"));
    let cache = snapshot(1, 50);
    let (mut ids, mut data) = overview(&cache, false).unwrap();
    rows(&cache, &mut ids, &mut data, &Profiles::default(), true, &[]);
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
        assert_eq!(
            op.observed(&cache, &overview(&cache, false).unwrap().0),
            expected
        );
    }
    let cache = snapshot(2, 100);
    let (ids, _) = overview(&cache, false).unwrap();
    op.goal = Goal::Scan(72);
    assert_eq!(op.observed(&cache, &ids), None);
    op.goal = Goal::Scan(71);
    assert_eq!(op.observed(&cache, &ids), Some(Feedback::Success));
}

#[test]
fn primary_route_beats_an_enabled_radio_and_ignores_tunnels() {
    use crate::backend::{Connectivity, LinkType};
    const USB: &str = "/test/usb";
    const ETH: &str = "/test/ethernet";
    const VPN: &str = "/test/tunnel";
    const IP: &str = "/org/freedesktop/NetworkManager/IP4Config/23";
    for (primary, powered, carrier, expected) in [
        (ETH, false, true, LinkType::Ethernet),
        (ETH, true, true, LinkType::Ethernet),
        (ACTIVE_PATH, true, true, LinkType::Wifi),
        (VPN, true, true, LinkType::Ethernet),
        (VPN, true, false, LinkType::Wifi),
        (VPN, false, false, LinkType::Other),
    ] {
        let cache = objects(
            keep,
            [
                (
                    MANAGER,
                    NM,
                    PropMap::from([
                        ("State".into(), value(60u32)),
                        ("Connectivity".into(), value(2u32)),
                        ("PrimaryConnection".into(), value(Path::from(primary))),
                        (
                            "ActiveConnections".into(),
                            value(vec![
                                Path::from(ETH),
                                Path::from(ACTIVE_PATH),
                                Path::from(VPN),
                            ]),
                        ),
                        ("WirelessEnabled".into(), value(powered)),
                    ]),
                ),
                (
                    "/test/mainboard",
                    DEVICE,
                    PropMap::from([
                        ("DeviceType".into(), value(1u32)),
                        ("State".into(), value(30u32)),
                    ]),
                ),
                (
                    "/test/tun",
                    DEVICE,
                    PropMap::from([
                        ("DeviceType".into(), value(16u32)),
                        ("State".into(), value(100u32)),
                        ("ActiveConnection".into(), value(Path::from(VPN))),
                    ]),
                ),
                (
                    VPN,
                    ACTIVE,
                    PropMap::from([
                        ("State".into(), value(2u32)),
                        ("Type".into(), value("tun".to_owned())),
                        ("Default".into(), value(true)),
                    ]),
                ),
                (
                    USB,
                    DEVICE,
                    PropMap::from([
                        ("DeviceType".into(), value(1u32)),
                        ("State".into(), value(100u32)),
                        ("Interface".into(), value("enx23".to_owned())),
                        ("ActiveConnection".into(), value(Path::from(ETH))),
                    ]),
                ),
                (
                    USB,
                    uplink::WIRED,
                    PropMap::from([
                        ("Speed".into(), value(1000u32)),
                        ("Carrier".into(), value(carrier)),
                    ]),
                ),
                (
                    ETH,
                    ACTIVE,
                    PropMap::from([
                        ("State".into(), value(2u32)),
                        ("Type".into(), value("802-3-ethernet".to_owned())),
                        ("Id".into(), value("Office".to_owned())),
                        ("Default".into(), value(true)),
                        ("Ip4Config".into(), value(Path::from(IP))),
                    ]),
                ),
                (
                    WIFI,
                    DEVICE,
                    PropMap::from([
                        ("DeviceType".into(), value(2u32)),
                        ("State".into(), value(100u32)),
                        ("ActiveConnection".into(), value(Path::from(ACTIVE_PATH))),
                    ]),
                ),
                (
                    WIFI,
                    WIRELESS,
                    PropMap::from([
                        ("Bitrate".into(), value(867000u32)),
                        ("ActiveAccessPoint".into(), value(Path::from(CURRENT))),
                    ]),
                ),
                (
                    ACTIVE_PATH,
                    ACTIVE,
                    PropMap::from([
                        ("State".into(), value(2u32)),
                        ("Type".into(), value(profiles::WIFI.to_owned())),
                    ]),
                ),
            ],
        );
        let (targets, panel) = overview(&cache, true).unwrap();
        let (_, bar) = overview(&cache, false).unwrap();
        assert_eq!(bar.primary, expected);
        assert_eq!(panel.primary, expected);
        assert!(bar.link.is_none() && ip::Source::current(&cache, &targets, false).is_none());
        assert_eq!(panel.connectivity, Connectivity::Portal);
        assert!(!panel.online);
        assert_eq!(panel.wired, carrier);
        if expected == LinkType::Ethernet {
            let info = panel.link.unwrap();
            assert_eq!(info.name, "Office");
            assert_eq!(info.interface, "enx23");
            assert_eq!(info.mbps, Some(1000));
            let event = dbus::Message::new_signal(IP, PROPS, "PropertiesChanged")
                .unwrap()
                .append1("org.freedesktop.NetworkManager.IP4Config");
            assert!(
                ip::Source::current(&cache, &targets, true)
                    .unwrap()
                    .changed(&event)
            );
        } else if expected == LinkType::Wifi {
            assert_eq!(panel.link.unwrap().mbps, Some(867));
        }
    }
}

#[test]
fn unknown_is_not_disconnected_and_a_local_link_is_not_internet_access() {
    use crate::backend::{Connectivity, LinkType};
    for (state, expected) in [
        (0u32, LinkType::Unknown),
        (20, LinkType::Offline),
        (50, LinkType::Other),
    ] {
        let cache = objects(
            keep,
            [
                (MANAGER, NM, PropMap::from([("State".into(), value(state))])),
                (
                    "/test/virtual",
                    DEVICE,
                    PropMap::from([
                        ("DeviceType".into(), value(1u32)),
                        ("State".into(), value(100u32)),
                        ("Capabilities".into(), value(5u32)),
                    ]),
                ),
            ],
        );
        let (_, data) = overview(&cache, false).unwrap();
        assert_eq!(data.primary, expected);
        assert!(!data.wired && !data.wifi_available && !data.online);
        if state == 50 {
            assert_eq!(data.connectivity, Connectivity::Limited);
        }
    }
}

#[test]
fn signal_ranks_new_lists_without_moving_live_targets() {
    let scan = |first: u8, previous: &[Target]| {
        let cache = objects(
            keep,
            [
                (
                    MANAGER,
                    NM,
                    PropMap::from([
                        ("State".into(), value(20u32)),
                        ("WirelessEnabled".into(), value(true)),
                    ]),
                ),
                (
                    WIFI,
                    WIRELESS,
                    PropMap::from([(
                        "AccessPoints".into(),
                        value(vec![Path::from(CURRENT), Path::from("/test/ap2")]),
                    )]),
                ),
                (CURRENT, AP, ap(first, true, b"A")),
                ("/test/ap2", AP, ap(60, true, b"B")),
            ],
        );
        let (mut ids, mut data) = overview(&cache, true).unwrap();
        rows(
            &cache,
            &mut ids,
            &mut data,
            &Profiles::default(),
            true,
            previous,
        );
        (ids.rows, data.networks)
    };
    let (ids, list) = scan(20, &[]);
    assert_eq!(list[0].name, "B");
    let (_, changed) = scan(93, &ids);
    assert_eq!(changed[0].name, "B");
    assert_eq!(changed[1].signal, 93);
    let (_, reopened) = scan(93, &[]);
    assert_eq!(reopened[0].name, "A");
}
