use super::{
    Command, Feedback, NoticeUrgency, NotificationConfig, Request,
    store::{Event, MAX_ENTRIES, Reason, Store, Submission},
};
use std::time::{Duration, Instant};

const A: &str = ":1.17";
const B: &str = ":1.44";

fn config() -> NotificationConfig {
    NotificationConfig {
        history_limit: 3,
        max_visible: 3,
        slots: None,
        hovered: None,
        timeout_ms: 1250,
        quiet: false,
        popups: true,
    }
}

fn example() -> Submission {
    Submission {
        summary: "文件传输".into(),
        default_action: true,
        actions: vec![("show".into(), "显示".into())],
        timeout: -1,
        ..Default::default()
    }
}

fn timed() -> Submission {
    Submission {
        timeout: 1250,
        ..example()
    }
}

fn request(store: &Store, command: Command) -> Request {
    Request {
        ticket: 0,
        command: match command {
            Command::InvokeNotice(i, a) => {
                Command::InvokeNotice(store.snapshot().items[i].generation, a)
            }
            Command::Dismiss(i) => Command::Dismiss(store.snapshot().items[i].generation),
            c => c,
        },
        revision: store.revision,
    }
}

#[test]
fn popup_timeout_keeps_live_actions_only_for_non_transient_messages() {
    let mut store = Store::new(config());
    let now = Instant::now();
    let actionable = store.notify(A.into(), example(), now).unwrap();
    let open = request(&store, Command::InvokeNotice(0, None));
    let plain = store
        .notify(
            A.into(),
            Submission {
                timeout: -1,
                ..Default::default()
            },
            now,
        )
        .unwrap();
    let temporary = store
        .notify(
            B.into(),
            Submission {
                transient: true,
                ..example()
            },
            now,
        )
        .unwrap();
    store.expire(now + Duration::from_secs(2));
    let snapshot = store.snapshot();
    assert!(snapshot.popups.is_empty());
    assert_eq!(snapshot.items.len(), 2);
    assert!(!snapshot.items[0].active);
    assert!(snapshot.items[1].default_action);
    assert_eq!(store.deadline(), None);
    store.command(open).unwrap();
    assert_eq!(
        store.events,
        [
            (A.into(), plain, Event::Closed(Reason::Expired)),
            (B.into(), temporary, Event::Closed(Reason::Expired)),
            (A.into(), actionable, Event::Action("default".into())),
            (A.into(), actionable, Event::Closed(Reason::Dismissed)),
        ]
    );
}

#[test]
fn disconnect_retires_the_default_lifetime_and_invalidates_pending_clicks() {
    let mut store = Store::new(config());
    let now = Instant::now();
    store.notify(A.into(), example(), now).unwrap();
    let pending = request(&store, Command::InvokeNotice(0, None));
    assert!(store.departed(A));
    assert_eq!(store.command(pending), Err(Feedback::Stale));
    store.expire(Instant::now() + Duration::from_secs(2));
    assert!(!store.snapshot().items[0].active);
}

#[test]
fn notification_desktop_ids_are_names_only() {
    use crate::launcher::NoticeApp;
    for hint in ["org.example.Test-2", "org.example.Test-2.desktop"] {
        assert_eq!(
            NoticeApp::id(hint).as_deref(),
            Some("org.example.Test-2.desktop")
        );
    }
    for hint in [
        "",
        ".desktop",
        "../demo",
        "a..b",
        "a/b",
        "/tmp/demo",
        "demo --arg",
        "a;b",
        "a\\b",
        "file:///app",
        "-option",
        &"x".repeat(248),
    ] {
        assert!(NoticeApp::id(hint).is_none());
    }
}

#[test]
fn replacement_is_atomic_and_retires_the_previous_action() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let id = store.notify(A.into(), example(), now).unwrap();
    assert_ne!(id, 0);
    let stale = request(&store, Command::InvokeNotice(0, Some(0)));
    let replace = || Submission {
        replace: id,
        timeout: 0,
        ..example()
    };
    assert!(store.notify(B.into(), replace(), now).is_none());
    assert!(store.withdraw(B, id).is_none());
    assert_eq!(store.notify(A.into(), replace(), now), Some(id));
    assert_eq!(store.command(stale), Err(Feedback::Stale));
    assert_eq!(store.snapshot().items.len(), 1);
    assert!(store.events.is_empty());
    store.expire(now + Duration::from_secs(2));
    assert!(store.snapshot().items[0].active);
    assert_eq!(store.snapshot().popups, Vec::<u32>::new());
    assert_eq!(store.deadline(), None);
    store.withdraw(A, id).unwrap();
    assert!(store.withdraw(A, id).is_none());
    assert!(store.notify(A.into(), replace(), now).is_none());
    assert_eq!(
        store.events,
        [(A.into(), id, Event::Closed(Reason::Withdrawn))]
    );
}

#[test]
fn replacement_changes_urgency_and_expiry_preserves_the_last_tint() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let id = store
        .notify(
            A.into(),
            Submission {
                urgency: NoticeUrgency::Critical,
                ..example()
            },
            now,
        )
        .unwrap();
    assert_eq!(store.snapshot().items[0].urgency, NoticeUrgency::Critical);
    let revised = Submission {
        replace: id,
        urgency: NoticeUrgency::Low,
        ..timed()
    };
    assert_eq!(store.notify(A.into(), revised, now), Some(id));
    store.expire(now + Duration::from_secs(2));
    let view = store.snapshot();
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].urgency, NoticeUrgency::Low);
    assert!(!view.items[0].active);
    assert_eq!(view.popups, Vec::<u32>::new());
}

#[test]
fn expiry_keeps_only_inert_history_and_never_repeats_a_signal() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let first = store.notify(A.into(), timed(), now).unwrap();
    let second = store
        .notify(
            B.into(),
            Submission {
                timeout: 30,
                transient: true,
                ..example()
            },
            now,
        )
        .unwrap();
    assert_eq!(store.deadline(), Some(now + Duration::from_millis(30)));
    assert_eq!(store.snapshot().popups, vec![first, second]);
    store.expire(now + Duration::from_millis(30));
    assert_eq!(store.snapshot().items.len(), 1);
    assert_eq!(store.snapshot().popups, vec![first]);
    assert_eq!(store.deadline(), Some(now + Duration::from_millis(1250)));
    store.expire(now + Duration::from_secs(2));
    assert_eq!(store.deadline(), None);
    let view = store.snapshot();
    assert_eq!(view.items[0].id, first);
    assert!(!view.items[0].active);
    assert!(!view.items[0].default_action && view.items[0].actions.is_empty());
    assert_eq!(
        store.command(request(&store, Command::InvokeNotice(0, None))),
        Err(Feedback::Stale)
    );
    assert!(store.withdraw(A, first).is_none());
    store.command(request(&store, Command::Dismiss(0))).unwrap();
    assert!(store.snapshot().items.is_empty());
    assert_eq!(
        store.events,
        [
            (B.into(), second, Event::Closed(Reason::Expired)),
            (A.into(), first, Event::Closed(Reason::Expired)),
        ]
    );
}

#[test]
fn resident_actions_and_default_follow_distinct_lifetimes() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let resident = store
        .notify(
            A.into(),
            Submission {
                resident: true,
                ..example()
            },
            now,
        )
        .unwrap();
    store
        .command(request(&store, Command::InvokeNotice(0, Some(0))))
        .unwrap();
    assert_eq!(store.deadline(), None);
    assert!(store.snapshot().items[0].active);
    assert_eq!(
        store.command(request(&store, Command::InvokeNotice(0, Some(1)))),
        Err(Feedback::Stale)
    );
    let other = store.notify(B.into(), example(), now).unwrap();
    store
        .command(request(&store, Command::InvokeNotice(0, None)))
        .unwrap();
    store.command(request(&store, Command::Clear)).unwrap();
    assert_eq!(
        store.events,
        [
            (A.into(), resident, Event::Action("show".into())),
            (B.into(), other, Event::Action("default".into())),
            (B.into(), other, Event::Closed(Reason::Dismissed)),
            (A.into(), resident, Event::Closed(Reason::Dismissed)),
        ]
    );
}

#[test]
fn limits_quiet_and_resume_never_resurrect_a_popup() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let critical = || Submission {
        urgency: NoticeUrgency::Critical,
        ..example()
    };
    let oldest = store.notify(A.into(), critical(), now).unwrap();
    store.configure(config(), true);
    assert_eq!(store.deadline(), None);
    store.command(request(&store, Command::Quiet)).unwrap();
    for _ in 0..3 {
        store.notify(A.into(), critical(), now).unwrap();
    }
    assert!(store.events.is_empty());
    assert_eq!(store.snapshot().items.len(), 4);
    store.configure(
        NotificationConfig {
            history_limit: 1,
            ..config()
        },
        false,
    );
    assert!(store.snapshot().quiet);
    assert_eq!(store.snapshot().items.len(), 4);
    assert_eq!(store.snapshot().items[3].id, oldest);
    assert!(store.events.is_empty());
    store.command(request(&store, Command::Quiet)).unwrap();
    assert_eq!(store.snapshot().popups, Vec::<u32>::new());
    assert_eq!(store.deadline(), None);
    store.configure(
        NotificationConfig {
            popups: false,
            ..config()
        },
        false,
    );
    store.notify(A.into(), example(), now).unwrap();
    assert_eq!(store.snapshot().popups, Vec::<u32>::new());
}

#[test]
fn history_limit_only_retires_expired_rows_and_live_actions_survive_reload() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let live = store
        .notify(
            A.into(),
            Submission {
                timeout: 0,
                ..example()
            },
            now,
        )
        .unwrap();
    let action = request(&store, Command::InvokeNotice(0, Some(0)));
    let first = store.notify(B.into(), timed(), now).unwrap();
    let second = store.notify(B.into(), timed(), now).unwrap();
    store.expire(now + Duration::from_secs(2));
    let view = store.snapshot();
    assert_eq!(view.items.len(), 3);
    assert_eq!(view.items[1].id, first);
    store.configure(
        NotificationConfig {
            history_limit: 1,
            ..config()
        },
        false,
    );
    let view = store.snapshot();
    assert_eq!(view.items.len(), 2);
    assert_eq!(view.items[0].id, second);
    assert!(!view.items[0].active);
    assert_eq!(view.items[1].id, live);
    store.command(action).unwrap();
    assert_eq!(
        store.events[2],
        (A.into(), live, Event::Action("show".into()))
    );
    assert_eq!(
        store.events[3],
        (A.into(), live, Event::Closed(Reason::Dismissed))
    );
}

#[test]
fn a_burst_of_nonexpiring_requests_cannot_grow_without_bound() {
    let now = Instant::now();
    let mut store = Store::new(NotificationConfig {
        popups: false,
        ..config()
    });
    let oldest = store.notify(A.into(), Submission::default(), now).unwrap();
    let expired = store.notify(A.into(), timed(), now).unwrap();
    store.expire(now + Duration::from_secs(2));
    for _ in 0..MAX_ENTRIES - 1 {
        store.notify(B.into(), Submission::default(), now).unwrap();
    }
    assert_eq!(store.snapshot().items.len(), MAX_ENTRIES);
    assert_eq!(store.snapshot().items.last().unwrap().id, oldest);
    assert_eq!(
        store.events,
        [(A.into(), expired, Event::Closed(Reason::Expired))]
    );
    store.notify(B.into(), Submission::default(), now).unwrap();
    assert_eq!(store.snapshot().items.len(), MAX_ENTRIES);
    assert_eq!(
        store.events[1],
        (A.into(), oldest, Event::Closed(Reason::Other))
    );
}

#[test]
fn viewing_history_consumes_popups_without_revoking_actions() {
    let now = Instant::now();
    let mut store = Store::new(config());
    let id = store
        .notify(
            A.into(),
            Submission {
                timeout: 0,
                ..example()
            },
            now,
        )
        .unwrap();
    assert_eq!(store.snapshot().unread, 1);
    assert_eq!(store.snapshot().popups, [id]);
    store.viewing(true);
    assert_eq!(store.snapshot().unread, 0);
    let action = request(&store, Command::InvokeNotice(0, None));
    store.notify(B.into(), example(), now).unwrap();
    store.viewing(false);
    assert_eq!(store.snapshot().unread, 0);
    assert!(store.snapshot().popups.is_empty());
    store.command(action).unwrap();
    assert_eq!(
        store.events[0],
        (A.into(), id, Event::Action("default".into()))
    );
}

#[test]
fn unrelated_activity_keeps_actions_live_and_waiting_cards_get_their_own_time() {
    let now = Instant::now();
    let mut cfg = config();
    cfg.max_visible = 1;
    let mut store = Store::new(cfg);
    let first = store.notify(A.into(), example(), now).unwrap();
    let action = request(&store, Command::InvokeNotice(0, Some(0)));
    let second = store.notify(B.into(), example(), now).unwrap();
    assert_eq!(store.snapshot().popups, [first]);
    cfg.hovered = Some(store.snapshot().items[1].generation);
    store.configure(cfg, false);
    assert_eq!(store.deadline(), None);
    store.expire(now + Duration::from_secs(4));
    store.command(action).unwrap();
    assert_eq!(store.snapshot().popups, [second]);
    let key = store.snapshot().items[0].generation;
    assert!(store.departed(B));
    assert!(!store.snapshot().items[0].default_action);
    assert!(store.snapshot().items[0].actions.is_empty());
    assert_ne!(store.snapshot().items[0].generation, key);
}
