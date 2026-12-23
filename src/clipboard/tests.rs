//! No test here opens a display. Protocol integration runs in headless Sway.
use super::{
    Client, Settings, Status,
    history::{Format, Formats, History, MARKER},
    transfer::Transfers,
};
use rustix::pipe::{PipeFlags, pipe_with};
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::net::UnixStream,
    sync::Arc,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

fn data(text: &str) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(text.as_bytes().to_vec())
}

#[test]
fn private_start_never_creates_a_listener() {
    let settings = Settings {
        privacy: true,
        ..Settings::default()
    };
    let (ping, _source) = smithay_client_toolkit::reexports::calloop::ping::make_ping().unwrap();
    let mut client = Client::start(&settings, ping).unwrap();
    assert!(client.privacy && !client.listening && client.worker.is_none());
    assert_eq!(client.status, Status::Disabled);
    assert!(client.select(1).is_err() && client.clear().is_err());
    assert!(
        Settings {
            history_limit: 0,
            ..settings.clone()
        }
        .validate()
        .is_err()
    );
    assert!(
        Settings {
            max_bytes: 65535,
            ..settings
        }
        .validate()
        .is_err()
    );
}

#[test]
fn disconnected_workers_drop_old_rows_back_off_and_stop_retrying_when_paused() {
    // Construct a paused client to exercise deadlines without ever opening
    // the login display, even if this test runs outside nix develop.
    let settings = Settings {
        privacy: true,
        ..Settings::default()
    };
    let (ping, _source) = smithay_client_toolkit::reexports::calloop::ping::make_ping().unwrap();
    let mut client = Client::start(&settings, ping).unwrap();
    let mut history = History::new(settings);
    history.insert(Format::Text, data("discard me"));
    client.items = history.snapshot().items;
    let old = client.items[0].id;
    client.privacy = false;
    let mut now = Instant::now();
    for seconds in [1, 2, 4, 8, 16, 32, 60, 60] {
        client.listening = true;
        client.ready_since = Some(now);
        client.stop(Status::Unavailable, now);
        assert!(client.items.is_empty() && !client.listening);
        assert!(client.select(old).is_err());
        assert_eq!(client.deadline(), Some(now + Duration::from_secs(seconds)));
        now += Duration::from_secs(seconds);
    }
    client.ready_since = Some(now);
    now += Duration::from_secs(30);
    client.stop(Status::Unavailable, now);
    assert_eq!(client.deadline(), Some(now + Duration::from_secs(1)));
    client.toggle_privacy().unwrap();
    assert!(client.privacy && client.deadline().is_none());
    client.privacy = false;
    client.stop(Status::Unsupported, now);
    assert!(client.deadline().is_none());
}

#[test]
fn never_request_marked_or_own_data_regardless_of_offer_order() {
    for marker in [
        "x-kde-passwordManagerHint",
        "application/x-KeePassXC",
        "application/x-bitwarden",
        "application/x-credential",
        "application/x-kwallet",
        "application/x-passphrase",
        "org.nspasteboard.ConcealedType",
        "application/x-sensitive",
        MARKER,
        "application/x-ses-clipboard-source;version=1",
    ] {
        for offers in [[marker, "text/plain"], ["image/png", marker]] {
            let mut formats = Formats::default();
            for mime in offers {
                formats.add(mime.into());
            }
            assert_eq!(formats.take(), None);
        }
    }
    let mut formats = Formats::default();
    for mime in [
        "text/html",
        "text/plain",
        "text/plain; charset=UTF-8",
        "STRING",
    ] {
        formats.add(mime.into());
    }
    assert_eq!(
        formats.take(),
        Some((Format::Text, "text/plain; charset=UTF-8".into()))
    );
    let mut formats = Formats::default();
    for _ in 0..65 {
        formats.add("text/plain".into());
    }
    assert_eq!(formats.take(), None);
}

#[test]
fn short_number_policy_leaves_labels_and_long_numbers_protected() {
    for (mode, port, code) in [
        ("strict", false, false),
        ("otp", true, false),
        ("off", true, true),
    ] {
        let settings: Settings =
            toml::from_str(&format!("shortNumberFilter = \"{mode}\"")).unwrap();
        if mode == "strict" {
            assert_eq!(settings, Settings::default());
        }
        let mut history = History::new(settings);
        for (text, keep) in [
            ("2026-12-22", true),
            ("2024-02-29", true),
            ("2026-02-29", code),
            ("2026", port),
            ("8080", port),
            ("12345", port),
            ("003 713", code),
            ("1234-5678", code),
            ("123456", code),
            ("20261222", code),
            ("OTP 2026", false),
            ("Your verification code is 694231", false),
            ("动态码 9139", false),
            ("password=fixture", false),
            ("1234 5678 9012 3456", false),
        ] {
            assert_eq!(
                history.insert(Format::Text, data(text)),
                keep,
                "{mode}: {text}"
            );
        }
    }
    assert!(toml::from_str::<Settings>("shortNumberFilter = \"typo\"").is_err());
}

#[test]
fn filter_runs_before_preview_generation_and_covers_multiline_text() {
    let mut history = History::new(Settings::default());
    for text in [
        "037251",
        "OTP 验证码 719437",
        "password = fixture",
        "header\nAuthorization: Bearer example",
        "-----BEGIN OPENSSH PRIVATE KEY-----",
        "https://example:demo@invalid.example/",
        "aD4!zX5u6p9KE7",
        "prelude\n{\"token\": \"fixture\"}",
        "not\u{0}text",
        "\n \t",
    ] {
        assert!(!history.insert(Format::Text, data(text)));
    }
    assert!(!history.insert(Format::Text, Zeroizing::new(vec![255, 255])));
    assert!(history.snapshot().items.is_empty());
    let mut relaxed = History::new(Settings {
        filter_sensitive: false,
        ..Settings::default()
    });
    assert!(relaxed.insert(Format::Text, data("037251")));
}

#[test]
fn dedup_preserves_ids_and_original_bytes_and_bounds_search() {
    let mut history = History::new(Settings {
        history_limit: 2,
        ..Settings::default()
    });
    let source = "假设\u{202e}\nAlpha\tβ";
    assert!(history.insert(Format::Text, data(source)));
    let item = history.snapshot().items.pop().unwrap();
    assert_eq!(item.label, "假设 Alpha β");
    assert!(item.matches("ALPHA") && item.matches("β"));
    assert_eq!(
        history.payload(item.id).unwrap().1.as_slice(),
        source.as_bytes()
    );
    assert!(!history.insert(Format::Text, data(source)));
    assert!(history.insert(Format::Text, data("Second row")));
    let second = history.snapshot().items[0].id;
    assert!(history.insert(Format::Text, data(source)));
    assert_eq!(history.snapshot().items[0].id, item.id);
    let text = format!("{}Hidden", "x".repeat(4096));
    assert!(history.insert(Format::Text, data(&text)));
    assert!(!history.snapshot().items[0].matches("Hidden"));
    assert!(history.payload(second).is_none());
    assert!(history.remove(item.id) && !history.remove(item.id));
    history.clear();
    assert!(history.snapshot().items.is_empty());
}

#[test]
fn images_keep_original_payload_and_byte_budget_evicts_old_records() {
    let mut history = History::new(Settings {
        max_bytes: 65536,
        ..Settings::default()
    });
    let png = tiny_skia::Pixmap::new(256, 192)
        .unwrap()
        .encode_png()
        .unwrap();
    assert!(!history.insert(Format::Jpeg, Zeroizing::new(png.clone())));
    assert!(!history.insert(Format::Png, data("not an image")));
    assert!(history.insert(Format::Png, Zeroizing::new(png.clone())));
    let item = history.snapshot().items.pop().unwrap();
    assert_eq!(item.thumbnail.as_ref().unwrap().0.width(), 64);
    assert!(item.matches("PNG") && item.matches("图片"));
    assert_eq!(history.payload(item.id).unwrap().1.as_slice(), png);
    for ch in ['a', 'b'] {
        assert!(history.insert(Format::Text, data(&ch.to_string().repeat(40_000))));
    }
    assert_eq!(history.snapshot().items.len(), 1);
    assert!(!history.insert(Format::Text, data(&"a".repeat(65537))));
}

#[test]
fn stalled_transfers_are_cancellable_and_incomplete_data_never_appears() {
    let (socket, wake) = UnixStream::pair().unwrap();
    let mut transfers = Transfers::default();
    let mut history = History::new(Settings::default());
    let mut producer = File::from(transfers.request(Format::Text, 4).unwrap());
    producer.write_all(b"test").unwrap();
    let wait = |io: &Transfers| {
        io.wait(
            &socket,
            &wake,
            false,
            Some(Instant::now() + Duration::from_millis(250)),
        )
        .unwrap()
    };
    assert!(!transfers.advance(&wait(&transfers), &mut history));
    transfers.cancel_read();
    assert!(producer.write_all(b"x").is_err());
    assert!(history.snapshot().items.is_empty());
    let (read, write) = pipe_with(PipeFlags::CLOEXEC | PipeFlags::NONBLOCK).unwrap();
    transfers.send(write, Arc::new(data("original")));
    assert!(!transfers.advance(&wait(&transfers), &mut history));
    let mut received = String::new();
    File::from(read).read_to_string(&mut received).unwrap();
    assert_eq!(received, "original");
}

#[test]
fn growing_and_trimming_a_transfer_preserves_only_the_completed_payload() {
    let (socket, wake) = UnixStream::pair().unwrap();
    let mut transfers = Transfers::default();
    let mut history = History::new(Settings::default());
    let mut producer = File::from(transfers.request(Format::Text, 4096).unwrap());
    let mut expected = Vec::new();
    for chunk in [b"one ".as_slice(), &[b'x'; 1800], b" done"] {
        producer.write_all(chunk).unwrap();
        expected.extend_from_slice(chunk);
        let ready = transfers.wait(&socket, &wake, false, None).unwrap();
        assert!(!transfers.advance(&ready, &mut history));
        assert!(history.snapshot().items.is_empty());
    }
    drop(producer);
    let ready = transfers.wait(&socket, &wake, false, None).unwrap();
    assert!(transfers.advance(&ready, &mut history));
    let item = history.snapshot().items.pop().unwrap();
    let (_, bytes) = history.payload(item.id).unwrap();
    assert_eq!(bytes.as_slice(), expected);
    assert_eq!(bytes.capacity(), expected.len());
}
