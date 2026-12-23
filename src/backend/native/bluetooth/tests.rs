use super::*;
use crate::backend::native::radio::fixtures::{objects, value};

const RADIO: &str = "/fixture/adapter";
const PEER: &str = "/fixture/headset";

#[test]
fn speaker_icon_and_loudspeaker_class_both_support_audio_routing() {
    let class = PropMap::from([("Class".into(), value(0x240414u32))]);
    let icon = PropMap::from([("Icon".into(), value("audio-speakers".to_owned()))]);
    for props in [class, icon] {
        assert_eq!(device_kind(&props), DeviceKind::Speaker);
    }
}

fn capture(cache: &Objects, previous: &Targets, panel: bool) -> (Targets, BluetoothSnapshot) {
    snapshot(
        cache,
        previous,
        Settings {
            panel,
            ..Default::default()
        },
        &HashSet::new(),
    )
}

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
                    ("ServicesResolved".into(), value(connected)),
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
    let (ids, data) = capture(&cache, &Targets::default(), false);
    assert_eq!(data.devices.len(), 1);
    assert_eq!(data.devices[0].name, "耳机Fixture");
    assert_eq!(data.devices[0].battery, None);
    assert_eq!(data.devices[0].kind, DeviceKind::Headphones);
    let (_, panel) = capture(&cache, &ids, true);
    assert_eq!(panel.devices[1].kind, DeviceKind::Keyboard);
    assert_eq!(panel.devices[1].name, "未命名设备");
}

#[test]
fn battery_change_preserves_actions_but_connection_change_rejects_a_stale_request() {
    let mut view = View::new();
    let (ids, data) = capture(&cache(false, 53), &view.targets, true);
    assert!(view.update(ids, data, Status::Ready, Feedback::Idle));
    let request = Request {
        ticket: 0,
        command: Command::SetDeviceConnected(0, true),
        revision: view.revision,
    };
    let settings = Settings {
        panel: true,
        ..Default::default()
    };
    let (ids, data) = capture(&cache(false, 50), &view.targets, true);
    assert!(view.update(ids, data, Status::Ready, Feedback::Idle));
    assert_eq!(request.revision, view.revision);
    let mut connect = Operation::new(&view, settings, request).unwrap();
    let connecting = cache(false, 50);
    assert_eq!(connect.observed(&connecting, false, true), None);
    let connected = cache(true, 50);
    assert_eq!(connect.observed(&connected, true, true), None);
    assert_eq!(
        connect.observed(&connected, false, true),
        Some(Feedback::Success)
    );
    let (ids, data) = capture(&connected, &view.targets, true);
    assert!(view.update(ids, data, Status::Ready, Feedback::Idle));
    assert!(matches!(
        Operation::new(&view, settings, request),
        Err(Feedback::Stale)
    ));
}

#[test]
fn pairing_requires_an_opt_in_and_read_only_blocks_every_write() {
    let mut view = View::new();
    let (ids, data) = capture(&cache(false, 53), &view.targets, true);
    view.update(ids, data, Status::Ready, Feedback::Idle);
    let settings = Settings {
        panel: true,
        ..Default::default()
    };
    let request = |command| Request {
        ticket: 0,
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
        Command::PairAndConnect(1),
        Command::Remove(0),
        Command::Trust(0),
        Command::SetDeviceConnected(0, true),
        Command::Scan(Module::Bluetooth),
    ] {
        assert!(matches!(
            Operation::new(&view, read_only, request(cmd)),
            Err(Feedback::Denied)
        ));
    }
}

const ADAPTER_PATH: &str = "/org/bluez/hci7";
const DEVICE_PATH: &str = "/org/bluez/hci7/test_headset";

fn bond_cache(edit: impl FnOnce(&mut PropMap, &mut PropMap)) -> Objects {
    let mut adapter = PropMap::from([
        ("Powered".into(), value(true)),
        ("Address".into(), value("02:00:00:00:00:01".to_owned())),
    ]);
    let mut peer = PropMap::from([
        ("Adapter".into(), value(Path::from(ADAPTER_PATH))),
        ("Address".into(), value("02:00:00:00:00:02".to_owned())),
        ("AddressType".into(), value("public".to_owned())),
        ("Paired".into(), value(true)),
        ("Connected".into(), value(false)),
    ]);
    edit(&mut adapter, &mut peer);
    objects(
        keep,
        [
            (ADAPTER_PATH, ADAPTER, adapter),
            (DEVICE_PATH, DEVICE, peer),
        ],
    )
}

#[test]
fn transport_alone_never_confirms_a_connection_or_allows_removal() {
    for (paired, resolved, unconfirmed, ready) in [
        (false, Some(value(true)), false, false),
        (true, None, false, false),
        (true, Some(value(1u32)), false, false),
        (true, Some(value(false)), false, false),
        (true, Some(value(true)), true, false),
        (true, Some(value(true)), false, true),
    ] {
        let cache = bond_cache(|_, peer| {
            peer.insert("Paired".into(), value(paired));
            peer.insert("Connected".into(), value(true));
            if let Some(flag) = resolved {
                peer.insert("ServicesResolved".into(), flag);
            }
        });
        let blocked = if unconfirmed {
            HashSet::from([Path::from(DEVICE_PATH)])
        } else {
            HashSet::new()
        };
        let (_, data) = snapshot(
            &cache,
            &Targets::default(),
            Settings {
                panel: true,
                ..Default::default()
            },
            &blocked,
        );
        assert_eq!(data.devices[0].connected, ready);
        assert_eq!(data.details.link_only.contains(&0), !ready);
        assert_eq!(data.details.can_pair_and_connect.contains(&0), !paired);
        assert!(data.details.can_remove.is_empty());
    }
}

#[test]
fn a_combined_request_needs_a_known_peer_and_an_enabled_agent() {
    let unpaired = |address: bool| {
        bond_cache(|_, peer| {
            peer.insert("Paired".into(), value(false));
            if !address {
                peer.remove("Address");
            }
        })
    };
    let attempt = |cache: &Objects, settings| {
        let view = device_view(cache);
        Operation::new(
            &view,
            settings,
            Request {
                ticket: 0,
                command: Command::PairAndConnect(0),
                revision: view.revision,
            },
        )
    };
    let mut settings = Settings {
        panel: true,
        ..Default::default()
    };
    assert!(matches!(
        attempt(&unpaired(true), settings),
        Err(Feedback::AgentRequired)
    ));
    settings.native_agent = true;
    assert!(matches!(
        attempt(&unpaired(false), settings),
        Err(Feedback::Stale)
    ));
    let mut pair = attempt(&unpaired(true), settings).unwrap();
    let paired = bond_cache(|_, peer| {
        peer.insert("Connected".into(), value(true));
    });
    assert!(matches!(pair.next_goal(), Some(Goal::VerifyPair(_))));
    assert_eq!(pair.observed(&paired, true, true), None);
    assert_eq!(pair.observed(&paired, false, true), Some(Feedback::Success));
    pair.goal = pair.next_goal().unwrap();
    assert_eq!(
        pair.observed(&unpaired(true), false, true),
        Some(Feedback::Stale)
    );
    pair.goal = pair.next_goal().unwrap();
    assert_eq!(pair.observed(&paired, false, true), None);
    let changed = bond_cache(|_, peer| {
        peer.insert("Connected".into(), value(true));
        peer.insert("ServicesResolved".into(), value(true));
        peer.insert("Address".into(), value("02:00:00:00:00:03".to_string()));
    });
    assert_eq!(pair.observed(&changed, false, true), Some(Feedback::Stale));
}

fn device_view(cache: &Objects) -> View<BluetoothSnapshot, Targets> {
    let mut view = View::new();
    let (ids, data) = capture(cache, &view.targets, true);
    view.update(ids, data, Status::Ready, Feedback::Idle);
    view
}

fn remove(view: &View<BluetoothSnapshot, Targets>, panel: bool) -> Result<Operation> {
    Operation::new(
        view,
        Settings {
            panel,
            ..Default::default()
        },
        Request {
            ticket: 0,
            command: Command::Remove(0),
            revision: view.revision,
        },
    )
}

#[test]
fn removal_needs_an_unambiguous_disconnected_bond_and_visible_panel() {
    let valid = bond_cache(|_, _| {});
    let view = device_view(&valid);
    assert!(remove(&view, true).is_ok());
    assert!(matches!(remove(&view, false), Err(Feedback::Stale)));
    for invalid in [
        bond_cache(|a, _| {
            a.insert("Powered".into(), value(false));
        }),
        bond_cache(|a, _| {
            a.remove("Address");
        }),
        bond_cache(|_, d| {
            d.remove("Connected");
        }),
        bond_cache(|_, d| {
            d.insert("Connected".into(), value(true));
        }),
        bond_cache(|_, d| {
            d.insert("Paired".into(), value(false));
        }),
        bond_cache(|_, d| {
            d.insert("Connected".into(), value(0u8));
        }),
        bond_cache(|_, d| {
            d.insert("AddressType".into(), value("alien".to_owned()));
        }),
        bond_cache(|_, d| {
            d.insert("Address".into(), value("malformed".to_owned()));
        }),
        bond_cache(|_, d| {
            d.insert("Adapter".into(), value(Path::from("/wrong")));
        }),
    ] {
        assert!(matches!(
            remove(&device_view(&invalid), true),
            Err(Feedback::Stale)
        ));
        let mut op = remove(&view, true).unwrap();
        assert_eq!(op.observed(&invalid, true, true), Some(Feedback::Stale));
    }
}

#[test]
fn reusing_a_path_with_a_different_address_retires_the_confirmation() {
    let original = bond_cache(|_, _| {});
    for replacement in [
        bond_cache(|a, _| {
            a.insert("Address".into(), value("02:00:00:00:00:03".to_owned()));
        }),
        bond_cache(|_, d| {
            d.insert("Address".into(), value("02:00:00:00:00:03".to_owned()));
        }),
        bond_cache(|_, d| {
            d.insert("AddressType".into(), value("random".to_owned()));
        }),
    ] {
        let mut view = device_view(&original);
        let mut op = remove(&view, true).unwrap();
        assert_eq!(op.observed(&replacement, true, true), Some(Feedback::Stale));
        let (ids, data) = capture(&replacement, &view.targets, true);
        assert_eq!(data, view.data);
        view.update(ids, data, Status::Ready, Feedback::Idle);
        assert_ne!(view.revision, op.revision);
    }
}

#[test]
fn removal_needs_a_sent_write_a_matching_disappearance_and_a_successful_reply() {
    let initial = bond_cache(|_, _| {});
    let unpaired = bond_cache(|_, d| {
        d.insert("Paired".into(), value(false));
    });
    let gone = bond_cache(|_, d| d.clear());
    let view = device_view(&initial);
    let mut op = remove(&view, true).unwrap();
    let observe = |op: &mut Operation, cache| op.observed(cache, true, true);
    assert_eq!(observe(&mut op, &gone), Some(Feedback::Stale));
    let Goal::Edit(removal) = &mut op.goal else {
        panic!()
    };
    assert!(removal.checked());
    assert!(!removal.checked());
    assert_eq!(op.observed(&gone, true, false), Some(Feedback::Stale));
    assert_eq!(op.observed(&initial, false, true), None);
    assert_eq!(op.observed(&unpaired, false, true), None);
    assert_eq!(observe(&mut op, &gone), None);
    assert_eq!(op.observed(&gone, false, true), Some(Feedback::Success));
    assert_eq!(op.observed(&initial, false, true), Some(Feedback::Stale));
}

#[test]
fn trust_requires_known_current_pair_and_a_fresh_visible_confirmation() {
    let trust = |view: &View<BluetoothSnapshot, Targets>, panel| {
        Operation::new(
            view,
            Settings {
                panel,
                ..Default::default()
            },
            Request {
                ticket: 0,
                command: Command::Trust(0),
                revision: view.revision,
            },
        )
    };
    let fixture = |trusted| {
        bond_cache(|_, d| {
            d.insert("Trusted".into(), value(trusted));
            d.insert("Connected".into(), value(true));
        })
    };
    let old = fixture(false);
    let updated = fixture(true);
    let mut view = device_view(&old);
    assert_eq!(view.data.details.can_set_trust, [0]);
    assert!(view.data.details.can_remove.is_empty());
    assert!(matches!(trust(&view, false), Err(Feedback::Stale)));
    for bad in [
        bond_cache(|_, _| {}),
        bond_cache(|_, d| {
            d.insert("Trusted".into(), value(0u32));
        }),
        bond_cache(|_, d| {
            d.insert("Trusted".into(), value(false));
            d.insert("Paired".into(), value(false));
        }),
        bond_cache(|_, d| {
            d.insert("Trusted".into(), value(true));
            d.remove("AddressType");
        }),
    ] {
        let invalid = device_view(&bad);
        assert!(invalid.data.details.can_set_trust.is_empty());
        assert!(matches!(trust(&invalid, true), Err(Feedback::Stale)));
    }
    let mut op = trust(&view, true).unwrap();
    assert_eq!(op.observed(&updated, true, true), Some(Feedback::Stale));
    let Goal::Edit(edit) = &mut op.goal else {
        panic!()
    };
    assert!(edit.checked());
    assert_eq!(op.observed(&updated, true, false), Some(Feedback::Stale));
    assert_eq!(op.observed(&updated, true, true), None);
    assert_eq!(op.observed(&old, false, true), None);
    assert_eq!(op.observed(&updated, false, true), Some(Feedback::Success));
    let other = bond_cache(|_, d| {
        d.insert("Trusted".into(), value(true));
        d.insert("Connected".into(), value(true));
        d.insert("Address".into(), value("02:00:00:00:00:08".to_owned()));
    });
    assert_eq!(op.observed(&other, false, true), Some(Feedback::Stale));
    let (targets, data) = capture(&updated, &view.targets, true);
    view.update(targets, data, Status::Ready, Feedback::Idle);
    assert_ne!(view.revision, op.revision);
}

fn connect_operation(initial: &Objects) -> Operation {
    let view = device_view(initial);
    Operation::new(
        &view,
        Settings {
            panel: true,
            ..Default::default()
        },
        Request {
            ticket: 0,
            command: Command::SetDeviceConnected(0, true),
            revision: view.revision,
        },
    )
    .unwrap()
}

#[test]
fn acknowledged_link_recovers_after_discovery_grace_without_another_write() {
    // Neither an icon nor a BLE address type is proof of a usable profile.
    for (icon, address_type) in [
        ("audio-headset", "public"),
        ("input-keyboard", "public"),
        ("input-mouse", "random"),
        ("unknown", "random"),
    ] {
        for resolved in [None, Some(false)] {
            let linked = |resolved: Option<bool>| {
                bond_cache(|_, p| {
                    p.insert("Icon".into(), value(icon.to_owned()));
                    p.insert("AddressType".into(), value(address_type.to_owned()));
                    p.insert("Connected".into(), value(true));
                    if let Some(flag) = resolved {
                        p.insert("ServicesResolved".into(), value(flag));
                    }
                })
            };
            let waiting = linked(resolved);
            let mut connect = connect_operation(&waiting);
            let mut blocked = HashSet::from([connect.path.clone()]);
            assert_eq!(connect.observed(&waiting, true, true), None);
            assert_eq!(connect.deadline(), connect.due);
            assert_eq!(connect.expire(&mut blocked), Feedback::Timeout);
            assert!(blocked.contains(&connect.path));
            assert_eq!(connect.observed(&waiting, false, true), None);
            let grace = connect.deadline();
            assert!(grace < connect.due);
            assert_eq!(connect.observed(&waiting, false, true), None);
            assert_eq!(connect.deadline(), grace);
            assert_eq!(connect.expire(&mut blocked), Feedback::Idle);
            let project =
                |objects| snapshot(objects, &Targets::default(), Settings::default(), &blocked).1;
            let before = project(&waiting);
            assert!(!before.devices[0].connected);
            assert_eq!(before.details.link_only, [0]);
            assert!(before.details.can_remove.is_empty());
            assert_eq!(connect_operation(&waiting).path, connect.path);
            let after = project(&linked(Some(true)));
            assert!(after.devices[0].connected);
            assert!(after.details.link_only.is_empty());
        }
    }
}

#[test]
fn a_lost_link_or_unpaired_peer_does_not_finish_discovery() {
    let mut connect = connect_operation(&bond_cache(|_, _| {}));
    let waiting = bond_cache(|_, p| {
        p.insert("Connected".into(), value(true));
    });
    assert_eq!(connect.observed(&waiting, false, true), None);
    assert!(connect.deadline() < connect.due);
    let disconnected = bond_cache(|_, _| {});
    assert_eq!(connect.observed(&disconnected, false, true), None);
    assert_eq!(connect.deadline(), connect.due);
    let mut blocked = HashSet::from([connect.path.clone()]);
    assert_eq!(connect.expire(&mut blocked), Feedback::Timeout);
    assert!(!blocked.is_empty());
    let unpaired = bond_cache(|_, p| {
        p.insert("Paired".into(), value(false));
    });
    assert_eq!(
        connect.observed(&unpaired, false, true),
        Some(Feedback::Stale)
    );
}
