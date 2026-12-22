//! Exercise the UI side of the boundary with in-memory channels only. Tests
//! never construct a live driver or allow a command through to a device.
use super::*;
use smithay_client_toolkit::reexports::calloop::ping::make_ping;

fn isolated(kind: Provider, read_only: bool) -> (Native, mpsc::Receiver<Request>) {
    let (ping, _source) = make_ping().unwrap();
    let mut native = Native::new(ping, read_only);
    let mut receive = None;
    let endpoints = Provider::ALL.map(|provider| {
        let (plan, _) = watch::channel(None);
        let (commands, requests) = mpsc::channel(8);
        if provider == kind {
            receive = Some(requests);
        }
        supervisor::Endpoint { plan, commands }
    });
    native.driver = Some(Driver {
        endpoints,
        counts: Arc::default(),
        art: watch::channel(None).0,
    });
    let mut demand = Demand::default();
    demand.request(kind.module(), true);
    demand.services.volume_limit = 62;
    native.demand(demand);
    (native, receive.unwrap())
}

fn publisher(native: &Native) -> Publisher<AudioSnapshot> {
    let kind = Provider::Audio;
    let epoch = native.inbox.lock().epochs[kind as usize];
    Publisher::new(native.inbox.clone(), kind, epoch, Snapshot::Audio)
}

fn audio(level: u8) -> AudioSnapshot {
    AudioSnapshot {
        volume: level,
        output: Some(0),
        outputs: vec!["private-marker".into()],
        ..AudioSnapshot::default()
    }
}

#[test]
fn only_current_demand_can_publish_and_disabled_data_is_retired() {
    let (mut native, _) = isolated(Provider::Audio, false);
    assert_eq!(native.state.health(Provider::Audio).status, Status::Loading);
    assert_eq!(native.state().level(Slider::Volume), None);
    let old = publisher(&native);
    let mut new = native.demand.clone();
    new.services.read_only = true;
    native.demand(new);
    let current = publisher(&native);
    for level in 10..=48 {
        current.publish(2, Status::Ready, audio(level), Feedback::Idle);
    }
    old.publish(1, Status::Ready, audio(99), Feedback::Idle);
    assert!(native.drain());
    assert_eq!(native.state().level(Slider::Volume), Some(48));
    assert!(!native.drain());
    assert!(!native.diagnostics().to_string().contains("private-marker"));
    native.demand(Demand::default());
    assert!(native.driver.is_none());
    current.publish(2, Status::Ready, audio(40), Feedback::Idle);
    assert!(!native.drain());
    assert!(native.state.audio.outputs.is_empty());
    assert_eq!(
        native.state.health(Provider::Audio).status,
        Status::Disabled
    );
    assert_eq!(native.diagnostics()["subscriptions"], 0);
}

#[test]
fn coalescing_keeps_last_value_and_never_retargets_after_hotplug() {
    let (mut native, mut requests) = isolated(Provider::Audio, false);
    let publish = publisher(&native);
    publish.publish(10, Status::Ready, audio(32), Feedback::Idle);
    native.drain();
    let at = Instant::now() + Duration::from_secs(1);
    native.next_level = at;
    for level in 30..99 {
        native.send(Command::Set(Slider::Volume, level)).unwrap();
    }
    assert_eq!(native.state().level(Slider::Volume), Some(62));
    assert!(requests.try_recv().is_err());
    native.expire(at);
    assert_eq!(
        requests.try_recv().unwrap(),
        Request {
            ticket: 0,
            command: Command::Set(Slider::Volume, 62),
            revision: 10
        }
    );
    assert!(requests.try_recv().is_err());
    native.next_level = at;
    native.send(Command::Set(Slider::Volume, 50)).unwrap();
    publish.publish(11, Status::Ready, audio(28), Feedback::Idle);
    native.drain();
    native.expire(at);
    assert!(requests.try_recv().is_err());
    assert_eq!(native.state().level(Slider::Volume), Some(28));
    assert!(native.deadline().is_none());
}

#[test]
fn read_only_override_and_agent_gates_precede_queueing() {
    let (mut native, mut requests) = isolated(Provider::Network, true);
    let mut demand = native.demand.clone();
    demand.services.read_only = false;
    demand.services.external_agents = true;
    native.demand(demand);
    native.state.health[Provider::Network as usize].status = Status::Ready;
    assert!(native.state.read_only() && !native.state.external_agents);
    for cmd in [
        Command::Wifi,
        Command::Scan(Module::Network),
        Command::Connect(0),
        Command::ConnectNew(0),
    ] {
        assert_eq!(native.send(cmd), Err("只读模式"));
    }
    assert!(requests.try_recv().is_err());
    let (mut native, mut requests) = isolated(Provider::Network, false);
    native.state.health[Provider::Network as usize].status = Status::Ready;
    assert!(native.send(Command::ConnectNew(0)).is_err());
    assert!(native.send(Command::Disconnect).is_err());
    assert!(requests.try_recv().is_err());
}

#[test]
fn failed_level_change_restores_actual_value_and_disarms_deadline() {
    let (mut native, mut requests) = isolated(Provider::Audio, false);
    let tx = publisher(&native);
    tx.publish(1, Status::Ready, audio(42), Feedback::Idle);
    native.drain();
    native.send(Command::Set(Slider::Volume, 33)).unwrap();
    assert!(requests.try_recv().is_ok());
    assert_eq!(native.state.level(Slider::Volume), Some(33));
    tx.publish(1, Status::Ready, audio(42), Feedback::Denied);
    native.drain();
    assert_eq!(native.state.level(Slider::Volume), Some(42));
    assert!(native.deadline().is_none());
}

#[test]
fn demand_is_a_union_of_all_consumers() {
    let mut demand = Demand::default();
    demand.request(Module::Mic, false);
    demand.request(Module::Audio, true);
    demand.request(Module::Audio, false);
    demand.request(Module::Mic, false);
    demand.request(Module::Clock, false);
    assert_eq!(demand.modules[Provider::Audio as usize], Some(true));
    assert_eq!(demand.modules.iter().flatten().count(), 1);
}

#[test]
fn stale_art_cannot_overwrite_current_owner_or_survive_close() {
    let (mut native, _) = isolated(Provider::Media, false);
    let item = |n| Update {
        health: Health {
            status: Status::Ready,
            feedback: Feedback::Idle,
            revision: n,
        },
        data: Snapshot::Media(MediaSnapshot {
            art: Some("/private-marker".into()),
            ..Default::default()
        }),
    };
    native.apply(Provider::Media, item(1));
    let id = native.cover;
    native.apply(Provider::Media, item(2));
    let pixels = Artwork::new(tiny_skia::Pixmap::new(1, 1).unwrap());
    native.inbox.lock().artwork = Some((id, pixels.clone()));
    assert!(!native.drain());
    assert!(native.state.artwork.is_none());
    native.inbox.lock().artwork = Some((native.cover, pixels));
    assert!(native.drain());
    assert!(native.state.artwork.is_some());
    assert!(!native.diagnostics().to_string().contains("private-marker"));
    native.demand(Demand::default());
    assert!(native.state.artwork.is_none());
}

#[test]
fn shortcut_acknowledgement_survives_newer_device_data_but_not_reconfiguration() {
    let (mut native, mut requests) = isolated(Provider::Audio, false);
    let source = publisher(&native);
    source.publish(42, Status::Ready, audio(60), Feedback::Idle);
    native.drain();
    let id = native.shortcut(Shortcut::Louder, 100).unwrap().unwrap();
    let request = requests.try_recv().unwrap();
    assert_eq!(request.ticket, id);
    assert_eq!(request.command, Command::Set(Slider::Volume, 62));
    assert_eq!(native.result(Provider::Audio, id), None);
    source.publish_reply(
        42,
        Status::Ready,
        audio(62),
        Feedback::Success,
        Some((id, Feedback::Success)),
    );
    source.publish(42, Status::Ready, audio(23), Feedback::Idle);
    native.drain();
    assert_eq!(native.state().audio.volume, 23);
    assert_eq!(native.result(Provider::Audio, id), Some(Feedback::Success));
    assert_eq!(native.result(Provider::Media, id), None);
    assert_eq!(native.result(Provider::Audio, id + 1), None);
    let mut disabled = native.demand.clone();
    disabled.services.read_only = true;
    native.demand(disabled);
    source.publish_reply(
        42,
        Status::Ready,
        audio(31),
        Feedback::Success,
        Some((id, Feedback::Success)),
    );
    assert!(!native.drain());
    assert_eq!(native.result(Provider::Audio, id), None);
    assert_eq!(native.shortcut(Shortcut::Mute, 100), Err("read-only"));
    assert!(requests.try_recv().is_err());
}

#[test]
fn configuration_changes_retire_only_affected_subscriptions() {
    use Provider::*;
    let (mut native, _) = isolated(Audio, false);
    let mut demand = native.demand.clone();
    demand.modules.fill(Some(false));
    native.demand(demand.clone());
    // Inspect plans as well as epochs. An unrelated watch update would
    // otherwise wake an adapter even if it did not restart.
    let plans = |native: &Native| {
        Provider::ALL.map(|kind| {
            *native.driver.as_ref().unwrap().endpoints[kind as usize]
                .plan
                .borrow()
        })
    };
    let mut check = |demand: &Demand, updates: &[Provider], restarts: &[Provider]| {
        let before = plans(&native);
        native.demand(demand.clone());
        let after = plans(&native);
        for kind in Provider::ALL {
            let old = before[kind as usize];
            let new = after[kind as usize];
            assert_eq!(old != new, updates.contains(&kind), "{kind:?} plan");
            assert_eq!(
                old.map(|p| p.epoch) != new.map(|p| p.epoch),
                restarts.contains(&kind),
                "{kind:?} epoch"
            );
        }
    };
    demand.services.volume_limit = 44;
    check(&demand, &[Audio], &[Audio]);
    demand.services.external_agents = true;
    check(&demand, &[Network, Bluetooth], &[Network, Bluetooth]);
    demand.services.bluetooth_agent = true;
    demand.services.network_agent = true;
    check(&demand, &[], &[]);
    demand.approval = Some(Bluetooth);
    check(&demand, &[Bluetooth], &[]);
    demand.approval = Some(Network);
    check(&demand, &[Network, Bluetooth], &[Network]);
    demand.notifications.quiet = true;
    demand.tray_limit = 3;
    check(&demand, &[Notifications, Tray], &[]);
    demand.modules.fill(Some(true));
    check(&demand, &[Audio, Bluetooth, Network, Tray], &[]);
    demand.services.read_only = true;
    let writable = [
        Audio,
        Bluetooth,
        Network,
        Backlight,
        Media,
        Profiles,
        Session,
        Notifications,
        Tray,
    ];
    check(&demand, &writable, &writable);
    demand.services.external_agents = false;
    check(&demand, &[], &[]);
}

#[test]
fn lowering_audio_limit_discards_old_level_and_preserves_radio_revision() {
    let (mut native, mut requests) = isolated(Provider::Audio, false);
    let mut demand = native.demand.clone();
    demand.request(Module::Network, true);
    native.demand(demand.clone());
    let old_radio = native.state().health(Provider::Network).revision;
    publisher(&native).publish(1, Status::Ready, audio(35), Feedback::Idle);
    native.drain();
    let at = Instant::now() + Duration::from_secs(1);
    native.next_level = at;
    native.send(Command::Set(Slider::Volume, 61)).unwrap();
    demand.services.volume_limit = 30;
    native.demand(demand);
    native.expire(at);
    assert!(requests.try_recv().is_err());
    assert!(native.deadline().is_none());
    assert_eq!(old_radio, native.state().health(Provider::Network).revision);
}

#[test]
fn resume_retires_device_epochs_but_does_not_lose_queued_registry_updates() {
    let (mut native, _) = isolated(Provider::Audio, false);
    let mut demand = native.demand.clone();
    demand.request(Module::Notifications, false);
    demand.request(Module::Tray, false);
    native.demand(demand);
    let epochs = native.inbox.lock().epochs;
    let tray = Provider::Tray;
    let notices = Provider::Notifications;
    Publisher::new(
        native.inbox.clone(),
        tray,
        epochs[tray as usize],
        Snapshot::Tray,
    )
    .publish(
        4,
        Status::Ready,
        TraySnapshot {
            items_revision: 58,
            ..Default::default()
        },
        Feedback::Idle,
    );
    Publisher::new(
        native.inbox.clone(),
        notices,
        epochs[notices as usize],
        Snapshot::Notifications,
    )
    .publish(
        5,
        Status::Unavailable,
        NotificationsSnapshot::default(),
        Feedback::Idle,
    );
    publisher(&native).publish(6, Status::Ready, audio(42), Feedback::Idle);
    native.inbox.resume();
    assert!(native.drain());
    assert_eq!(
        native.state().health(Provider::Audio).status,
        Status::Loading
    );
    assert_eq!(native.state().health(notices).status, Status::Unavailable);
    assert_eq!(native.state().tray.items_revision, 58);
    assert!(!native.drain());
}
