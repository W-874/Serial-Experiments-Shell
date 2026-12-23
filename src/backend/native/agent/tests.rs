//! Synthetic messages only. No bus connection, credentials, or device access.
use super::*;
use dbus::{
    MessageType,
    arg::{PropMap, RefArg, Variant},
};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

const UUID: &str = "3047db6c-1101-4046-9ad7-a4e8733e5f67";
const WIRELESS: &str = "802-11-wireless";
const PROFILE: &str = "/org/freedesktop/NetworkManager/Settings/1";
const DEVICE: &str = "/org/bluez/hci0/dev_synthetic";

fn call(member: &str) -> Message {
    let mut msg = Message::new_method_call(
        "org.example.Fixture",
        "/fixture",
        "org.example.Fixture",
        member,
    )
    .unwrap();
    msg.set_serial(1);
    msg
}

fn target() -> wifi::Target {
    wifi::Target {
        uuid: UUID.into(),
        ssid: vec![0x53, 0xff],
        sae: false,
    }
}

fn value(v: impl RefArg + 'static) -> Variant<Box<dyn RefArg>> {
    Variant(Box::new(v))
}

fn get(flags: u32, hints: Vec<&str>, change: impl FnOnce(&mut BTreeMap<&str, PropMap>)) -> Message {
    let mut settings = BTreeMap::from([
        (
            "connection",
            PropMap::from([
                ("uuid".into(), value(UUID.to_owned())),
                ("type".into(), value(WIRELESS.to_owned())),
            ]),
        ),
        (
            WIRELESS,
            PropMap::from([("ssid".into(), value(target().ssid))]),
        ),
        (
            wifi::SECURITY,
            PropMap::from([
                ("key-mgmt".into(), value("wpa-psk".to_owned())),
                ("psk-flags".into(), value(2u32)),
            ]),
        ),
    ]);
    change(&mut settings);
    call("GetSecrets")
        .append3(settings, Path::from(PROFILE), wifi::SECURITY)
        .append2(hints, flags)
}

#[test]
fn only_interactive_requests_for_the_exact_new_profile() {
    let mut selected = target();
    for flags in [5, 7, 13, 15] {
        assert!(matches!(selected.parse(&get(flags, vec![], |_| {})),
            Some(Request::Ask(Challenge::WifiPsk, Some(path))) if path == PROFILE));
    }
    for flags in [0, 1, 3, 4, 6, 21, u32::MAX] {
        assert!(selected.parse(&get(flags, vec![], |_| {})).is_none());
    }
    for hints in [vec!["other"], vec!["psk", "other"], vec!["psk", "psk"]] {
        assert!(selected.parse(&get(5, hints, |_| {})).is_none());
    }
    let msg = get(5, vec!["psk"], |_| {});
    assert!(selected.parse(&msg).is_some());
    selected.ssid[1] = 0xfe;
    assert!(selected.parse(&msg).is_none());
    selected = target();
    selected.uuid.replace_range(0..1, "9");
    assert!(selected.parse(&msg).is_none());
    selected = target();
    selected.sae = true;
    assert!(selected.parse(&msg).is_none());
    let sae = get(5, vec![], |s| {
        s.get_mut(wifi::SECURITY)
            .unwrap()
            .insert("key-mgmt".into(), value("sae".to_owned()));
    });
    assert!(matches!(
        selected.parse(&sae),
        Some(Request::Ask(Challenge::WifiSae, _))
    ));
}

#[test]
fn ignore_existing_secret_fields_save_delete_and_malformed_calls() {
    let selected = target();
    let existing = get(5, vec![], |s| {
        // The field name alone disqualifies the request, regardless of type.
        s.get_mut(wifi::SECURITY)
            .unwrap()
            .insert("psk".into(), value(false));
    });
    assert!(selected.parse(&existing).is_none());
    let saved = get(5, vec![], |s| {
        s.get_mut(wifi::SECURITY).unwrap().remove("psk-flags");
    });
    assert!(selected.parse(&saved).is_none());
    assert!(
        selected
            .parse(&get(5, vec![], |_| {}).append1(false))
            .is_none()
    );
    let mut no_reply = get(5, vec![], |_| {});
    no_reply.set_no_reply(true);
    assert!(selected.parse(&no_reply).is_none());
    for method in [
        "SaveSecrets",
        "DeleteSecrets",
        "GetSecrets",
        "CancelGetSecrets",
    ] {
        assert!(selected.parse(&call(method).append1(0u32)).is_none());
    }
    let cancel = |setting| call("CancelGetSecrets").append2(Path::from(PROFILE), setting);
    assert!(selected.parse(&cancel("other")).is_none());
    assert!(
        matches!(selected.parse(&cancel(wifi::SECURITY)), Some(Request::Cancel(Some(path))) if path == PROFILE)
    );
}

#[test]
fn pairing_messages_are_scoped_typed_and_bounded() {
    let selected = Path::from(DEVICE);
    let parse = |message: Message| bluez::parse(&message, &selected);
    let ask = |member| call(member).append1(&selected);
    assert!(parse(call("RequestAuthorization").append1(Path::from("/other"))).is_none());
    assert!(parse(ask("RequestAuthorization").append1(true)).is_none());
    assert!(parse(ask("RequestConfirmation").append1(1_000_000u32)).is_none());
    assert!(parse(ask("DisplayPasskey").append2(0u32, 7u16)).is_none());
    assert!(parse(ask("DisplayPinCode").append1("invalid")).is_none());
    let pin = parse(ask("DisplayPinCode").append1("0".repeat(6)));
    assert!(matches!(
        pin,
        Some(Request::Ask(Challenge::DisplayPin(_), None))
    ));
    assert!(parse(ask("AuthorizeService").append1("invalid")).is_none());
    assert!(matches!(
        parse(ask("AuthorizeService").append1(UUID)),
        Some(Request::Ask(Challenge::AuthorizeService(_), None))
    ));
    assert!(matches!(
        parse(ask("RequestPinCode")),
        Some(Request::Ask(Challenge::Pin, None))
    ));
    assert!(matches!(
        parse(ask("RequestPasskey")),
        Some(Request::Ask(Challenge::Passkey, None))
    ));
    assert!(matches!(
        parse(ask("RequestConfirmation").append1(0u32)),
        Some(Request::Ask(Challenge::Confirm(0), None))
    ));
    for entered in 0..=6u16 {
        let display = parse(ask("DisplayPasskey").append2(0u32, entered));
        assert!(
            matches!(display, Some(Request::Ask(Challenge::DisplayKey(0, n), None)) if n == entered)
        );
    }
    assert!(matches!(parse(call("Cancel")), Some(Request::Cancel(None))));
    assert!(matches!(parse(call("Release")), Some(Request::Release)));
}

#[test]
fn decision_and_display_challenges_never_accept_text_or_implicit_approval() {
    let call = call("RequestAuthorization");
    let decision = || reply::Response::new(&call, Provider::Bluetooth, reply::Expected::Decision);
    let text = || Answer::Text(Zeroizing::new("a".repeat(8)));
    for answer in [None, Some(Answer::Rejected), Some(text())] {
        assert!(decision().finish(answer).msg_type() == MessageType::Error);
    }
    assert!(decision().finish(Some(Answer::Approved)).msg_type() == MessageType::MethodReturn);
    assert!(reply::Expected::for_challenge(&Challenge::DisplayKey(0, 0)).is_none());
    assert!(!valid_input(&Challenge::Authorize, "a"));
    assert!(!valid_input(&Challenge::DisplayKey(0, 0), "a"));
    let request = || reply::Response::new(&call, Provider::Network, reply::Expected::Psk);
    assert!(request().finish(Some(Answer::Approved)).msg_type() == MessageType::Error);
    let reply = request().finish(Some(text()));
    assert!(reply.iter_init().signature() == "a{sa{sv}}");
    type Fields<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Variant<&'a str>>>;
    let fields = reply.get1::<Fields<'_>>().unwrap();
    assert!(fields.len() == 1 && fields[wifi::SECURITY].len() == 1);
    assert!(fields[wifi::SECURITY]["psk"].0.len() == 8);
}

#[test]
fn unrelated_requests_and_local_or_remote_cancellation_are_distinct() {
    let call = call("GetSecrets");
    let response = || reply::Response::new(&call, Provider::Network, reply::Expected::Psk);
    let code = |mut message: Message| {
        message
            .as_result()
            .err()
            .and_then(|e| e.name().map(str::to_owned))
    };
    assert_eq!(
        code(reply::decline(&call, Provider::Network)).as_deref(),
        Some("org.freedesktop.NetworkManager.SecretAgent.NoSecrets")
    );
    assert_eq!(
        code(response().cancel(false)).as_deref(),
        Some("org.freedesktop.NetworkManager.SecretAgent.UserCanceled")
    );
    assert_eq!(
        code(response().cancel(true)).as_deref(),
        Some("org.freedesktop.NetworkManager.SecretAgent.AgentCanceled")
    );
}

#[test]
fn keyboard_and_serializer_validation_agree_on_bounds() {
    assert!(!valid_input(&Challenge::Pin, ""));
    assert!(valid_input(&Challenge::Pin, &"a".repeat(16)));
    assert!(!valid_input(&Challenge::Pin, &"a".repeat(17)));
    assert!(valid_input(&Challenge::Passkey, &"0".repeat(6)));
    assert!(!valid_input(&Challenge::Passkey, &"0".repeat(7)));
    assert!(!valid_input(&Challenge::Passkey, "+1"));
    assert!(!valid_input(&Challenge::WifiPsk, &"a".repeat(7)));
    assert!(valid_input(&Challenge::WifiPsk, &"f".repeat(64)));
    assert!(!valid_input(&Challenge::WifiPsk, &"g".repeat(64)));
    assert!(!valid_input(&Challenge::WifiSae, "\0"));
    assert!(valid_input(&Challenge::WifiSae, &"a".repeat(256)));
    assert!(!valid_input(&Challenge::WifiSae, &"a".repeat(257)));
}
