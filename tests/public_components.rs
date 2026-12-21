//! An extension consumer that can only see the public Rust interfaces.
//! No access to the internal renderer, View, device controller or Wayland.
use ses::{
    backend::compositor::{Compositor, MockDesktop},
    config::{Config, Module},
    preview,
    ui::{Action, Frame, Key, Page, Shell},
};
use ses_components::{Error, Item, Session, Snapshot};
use std::time::Instant;

const OUTPUT: &str = "virtual-1";
const FIRST: &[u8] = include_bytes!("../fixtures/nearby.json");

fn show(shell: &Shell) -> Frame {
    let desk = MockDesktop::default().desktop(OUTPUT);
    let layout = shell.layout(OUTPUT, 1366, &desk);
    shell.panel_frame(&layout, 1366, 768, None).unwrap()
}

#[test]
fn a_consumer_can_publish_select_cancel_and_refresh_through_the_public_contract() {
    let now = Instant::now();
    let (mut shell, _) = preview::sample("nearby", Config::default()).unwrap();
    let mut session = Session::new("nearby");
    session.receive(session.generation(), FIRST).unwrap();
    shell.nearby = Some(session);
    shell.open(OUTPUT, Module::Nearby, false);

    let initial = show(&shell);
    let first = initial.hit(115., 110.).unwrap();
    let Action::Extension {
        generation,
        rev,
        id,
    } = &first.action
    else {
        panic!("not a component action")
    };
    assert_eq!((*generation, *rev, id.as_str()), (1, 1, "select:p1"));
    assert_eq!(first.name, "Xiaomi 15 · Quick Share");
    shell.activate(OUTPUT, first.action.clone(), None, now);
    let pending = shell.nearby.as_ref().unwrap().pending().unwrap();
    assert_eq!(
        serde_json::to_string(pending).unwrap(),
        include_str!("../fixtures/action.json").trim()
    );
    shell.key(&show(&shell), Key::Escape, now);
    assert!(shell.nearby.as_ref().unwrap().pending().is_none());

    // The provider can change labels, actions and ordering between snapshots.
    // A row retained from the old frame must have no authority in the new one.
    let mut next: Snapshot = serde_json::from_slice(FIRST).unwrap();
    next.rev = 2;
    next.items = vec![Item::Device {
        label: "测试设备 03".into(),
        detail: "LocalSend".into(),
        action: "select:fresh".into(),
    }];
    let session = shell.nearby.as_mut().unwrap();
    session
        .receive(1, &serde_json::to_vec(&next).unwrap())
        .unwrap();
    shell.activate(OUTPUT, first.action.clone(), None, now);
    assert!(shell.nearby.as_ref().unwrap().pending().is_none());
    let refreshed = show(&shell);
    assert_eq!(refreshed.targets.len(), 1);
    assert_eq!(refreshed.targets[0].name, "测试设备 03 · LocalSend");
    for k in [Key::Down, Key::Enter] {
        shell.key(&refreshed, k, now);
    }
    assert_eq!(
        shell.nearby.as_ref().unwrap().pending().unwrap().action,
        "select:fresh"
    );
    assert_eq!(
        shell.panel.as_ref().unwrap().location.page,
        Page::Share("测试设备 03".into())
    );
    shell.close();
    assert!(shell.nearby.as_ref().unwrap().pending().is_none());

    let session = shell.nearby.as_mut().unwrap();
    assert_eq!(session.receive(1, b"{}"), Err(Error::InvalidFrame));
    assert_eq!(session.snapshot().unwrap(), &next);
    shell.open(OUTPUT, Module::Nearby, false);
    assert_eq!(show(&shell).targets[0].action, Action::Retry);
}
