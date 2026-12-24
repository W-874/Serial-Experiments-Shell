//! Freedesktop Notifications 1.3. Decode borrowed wire values in the bus
//! callback. No image buffers, descriptors or original messages enter a queue.
use super::{
    NAME, NoticeUrgency, PATH,
    store::{Event, Store, Submission},
};
use crate::backend::label;
use dbus::{
    Message,
    arg::{ArgType, Array, Dict, Iter, Variant},
    channel::Sender,
    nonblock::SyncConnection,
};
use std::time::Instant;
use tokio::sync::mpsc;

const INTROSPECT: &str = "org.freedesktop.DBus.Introspectable";
const PEER: &str = "org.freedesktop.DBus.Peer";
const INVALID: &str = "org.freedesktop.DBus.Error.InvalidArgs";
const UNKNOWN: &str = "org.freedesktop.DBus.Error.UnknownMethod";
const LIMIT: &str = "org.freedesktop.DBus.Error.LimitsExceeded";
const FAILED: &str = "org.freedesktop.DBus.Error.Failed";
const MAX_ACTIONS: usize = 32;
type Hints<'a> = Dict<'a, &'a str, Variant<Iter<'a>>, Iter<'a>>;
type Strings<'a> = Array<'a, &'a str, Iter<'a>>;

fn text(value: &str, limit: usize) -> String {
    let line: String = value
        .chars()
        .take(limit)
        .map(|c| match c {
            '\n' | '\r' | '\t' => ' ',
            other => other,
        })
        .collect();
    label(&line)
}

// Copy a small thumbnail only. Do not follow image paths or decode
// compressed payloads supplied by arbitrary notification senders.
fn thumbnail(value: &mut Iter<'_>) -> Option<crate::backend::Artwork> {
    if &*value.signature() != "(iiibiiay)" {
        return None;
    }
    let (w, h, stride, alpha, bits, channels, data) =
        value.get::<(i32, i32, i32, bool, i32, i32, &[u8])>()?;
    if !(1..=1024).contains(&w)
        || !(1..=1024).contains(&h)
        || bits != 8
        || channels != if alpha { 4 } else { 3 }
        || stride < w * channels
        || stride > 8192
        || data.len() > 4194304
        || data.len() < (stride * (h - 1) + w * channels) as usize
    {
        return None;
    }
    let mut image = tiny_skia::Pixmap::new(40, 40)?;
    for (i, pixel) in image.pixels_mut().iter_mut().enumerate() {
        let offset = (i / 40 * h as usize / 40) * stride as usize
            + (i % 40 * w as usize / 40) * channels as usize;
        let p = &data[offset..];
        *pixel = tiny_skia::ColorU8::from_rgba(p[0], p[1], p[2], if alpha { p[3] } else { 255 })
            .premultiply();
    }
    Some(crate::backend::Artwork::private(image))
}

impl Submission {
    fn parse(args: &mut Iter<'_>) -> Option<Self> {
        let mut input = Self {
            app: text(args.read().ok()?, 96),
            replace: args.read().ok()?,
            ..Self::default()
        };
        if input.app.is_empty() {
            input.app = "应用".into();
        }
        input.icon_name = crate::icons::theme_name(args.read().ok()?)
            .unwrap_or_default()
            .to_owned();
        input.summary = text(args.read().ok()?, 256);
        input.body = text(args.read().ok()?, 512);
        if input.summary.is_empty() && input.body.is_empty() {
            input.summary = "通知".into();
        }

        // dbus::arg::Array and Dict check only the outer type. Verify the
        // element signature explicitly, even when the containers are empty.
        if args.arg_type() != ArgType::Array || &*args.signature() != "as" {
            return None;
        }
        let mut actions = args.read::<Strings<'_>>().ok()?;
        let mut count = 0;
        while let Some(key) = actions.next() {
            let caption = actions.next()?;
            count += 1;
            if count > 32 || key.is_empty() || key.len() > 128 {
                return None;
            }
            if key == "default" {
                input.default_action = true;
            } else if input.actions.len() < MAX_ACTIONS
                && !input.actions.iter().any(|(previous, _)| previous == key)
            {
                let title = text(caption, 80);
                if !title.is_empty() {
                    input.actions.push((key.to_owned(), title));
                }
            }
        }
        if args.arg_type() != ArgType::Array || &*args.signature() != "a{sv}" {
            return None;
        }
        for (index, (key, Variant(mut value))) in args.read::<Hints<'_>>().ok()?.enumerate() {
            if index >= 64 {
                return None;
            }
            match key {
                "desktop-entry" => {
                    input.desktop_id = value.get::<&str>().and_then(crate::launcher::NoticeApp::id);
                }
                "value" => {
                    input.progress = value
                        .get::<i32>()
                        .filter(|n| (0..=100).contains(n))
                        .map(|n| n as u8)
                }
                "image-data" | "image_data" | "icon_data" => input.art = thumbnail(&mut value),
                "action-icons" => input.action_icons = value.get().unwrap_or(false),
                "transient" => input.transient = value.get().unwrap_or(false),
                "resident" => input.resident = value.get().unwrap_or(false),
                "urgency" => {
                    input.urgency = match value.get::<u8>() {
                        Some(0) => NoticeUrgency::Low,
                        Some(2) => NoticeUrgency::Critical,
                        _ => NoticeUrgency::Normal,
                    }
                }
                _ => {}
            }
        }
        input.timeout = args.read().ok()?;
        (input.timeout >= -1).then_some(input)
    }
}

enum Method {
    Capabilities,
    Information,
    Notify(Submission),
    Close(u32),
    Introspect,
    Ping,
}

impl Method {
    fn parse(call: &Message) -> std::result::Result<Self, &'static str> {
        let mut args = call.iter_init();
        let method = match (call.interface().as_deref(), call.member().as_deref()) {
            (Some(NAME) | None, Some("GetCapabilities")) => Self::Capabilities,
            (Some(NAME) | None, Some("GetServerInformation")) => Self::Information,
            (Some(NAME) | None, Some("Notify")) => {
                Self::Notify(Submission::parse(&mut args).ok_or(INVALID)?)
            }
            (Some(NAME) | None, Some("CloseNotification")) => {
                Self::Close(args.read().map_err(|_| INVALID)?)
            }
            (Some(INTROSPECT) | None, Some("Introspect")) => Self::Introspect,
            (Some(PEER) | None, Some("Ping")) => Self::Ping,
            _ => return Err(UNKNOWN),
        };
        if args.arg_type() != ArgType::Invalid {
            return Err(INVALID);
        }
        Ok(method)
    }
}

pub(super) struct Call {
    sender: String,
    method: Method,
    accept: Option<Message>,
    reject: Option<Message>,
}

impl Call {
    pub fn receive(call: Message, conn: &SyncConnection, tx: &mpsc::Sender<Self>) {
        let error = |name: &'static str| {
            if !call.get_no_reply() {
                let _ = conn.send(call.error(&name.into(), c""));
            }
        };
        let Some(sender) = call.sender().filter(|sender| sender.starts_with(':')) else {
            return error(FAILED);
        };
        if !call
            .destination()
            .is_some_and(|name| &*name == NAME || name == conn.unique_name())
        {
            return error(UNKNOWN);
        }
        let Ok(slot) = tx.try_reserve() else {
            return error(LIMIT);
        };
        match Method::parse(&call) {
            Err(name) => error(name),
            Ok(method) => slot.send(Self {
                sender: sender.to_string(),
                method,
                accept: (!call.get_no_reply()).then(|| call.method_return()),
                reject: (!call.get_no_reply()).then(|| call.error(&FAILED.into(), c"")),
            }),
        }
    }

    pub fn cancel(self, conn: &SyncConnection) {
        if let Some(reply) = self.reject {
            let _ = conn.send(reply);
        }
    }

    pub fn handle(self, store: &mut Store, conn: &SyncConnection) -> bool {
        let mut changed = false;
        let reply = match self.method {
            Method::Capabilities => self
                .accept
                .map(|reply| reply.append1(vec!["actions", "body", "action-icons"])),
            Method::Information => self.accept.map(|reply| {
                reply
                    .append3("SES", "Serial Experiments Shell", env!("CARGO_PKG_VERSION"))
                    .append1("1.3")
            }),
            Method::Introspect => self
                .accept
                .map(|reply| reply.append1(include_str!("interface.xml"))),
            Method::Ping => self.accept,
            Method::Notify(input) => match store.notify(self.sender, input, Instant::now()) {
                Some(id) => {
                    changed = true;
                    self.accept.map(|reply| reply.append1(id))
                }
                None => self.reject,
            },
            Method::Close(id) => {
                changed = store.withdraw(&self.sender, id).is_some();
                if changed { self.accept } else { self.reject }
            }
        };
        if let Some(reply) = reply {
            let _ = conn.send(reply);
        }
        changed
    }
}

pub(super) fn flush(store: &mut Store, conn: &SyncConnection) {
    for (sender, id, event) in store.events.drain(..) {
        let message = match event {
            Event::Activation(token) => {
                Message::new_signal(PATH, NAME, "ActivationToken").map(|m| m.append2(id, token))
            }
            Event::Action(key) => {
                Message::new_signal(PATH, NAME, "ActionInvoked").map(|m| m.append2(id, key))
            }
            Event::Closed(reason) => Message::new_signal(PATH, NAME, "NotificationClosed")
                .map(|m| m.append2(id, reason as u32)),
        };
        // Keep action keys private to the originating bus connection.
        if let Ok(mut message) = message {
            message.set_destination(Some(sender.into()));
            let _ = conn.send(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::{PropMap, RefArg};

    fn notify(
        actions: impl dbus::arg::Append,
        hints: impl dbus::arg::Append,
        timeout: i32,
    ) -> Message {
        Message::new_method_call(NAME, PATH, NAME, "Notify")
            .unwrap()
            .append3("测试\u{202e}", 0u32, "file:///never-open")
            .append3("标题\n下一行", "文".repeat(4096), actions)
            .append2(hints, timeout)
    }

    #[test]
    fn notifications_decode_only_bounded_plain_text_and_supported_hints() {
        let mut hints = PropMap::new();
        for key in ["resident", "transient"] {
            hints.insert(key.into(), Variant(Box::new(true)));
        }
        hints.insert("urgency".into(), Variant(Box::new(2u8)));
        hints.insert(
            "image-data".into(),
            Variant(Box::new(vec![42u8; 4096]) as Box<dyn RefArg>),
        );
        let mut actions = vec!["default".to_string(), String::new()];
        for index in 0..20 {
            actions.push(index.to_string());
            actions.push("查看\u{202e}".to_string());
        }
        let message = notify(actions, hints, -1);
        let Method::Notify(data) = Method::parse(&message).unwrap() else {
            panic!()
        };
        assert_eq!(data.app, "测试");
        assert_eq!(data.summary, "标题 下一行");
        assert_eq!(data.body.chars().count(), 512);
        assert_eq!(data.urgency, NoticeUrgency::Critical);
        assert!(data.resident && data.transient);
        assert!(data.default_action);
        assert_eq!(data.actions.len(), 20);
        assert_eq!(data.actions[0], ("0".into(), "查看".into()));
    }

    #[test]
    fn urgency_accepts_only_standard_bytes_and_defaults_to_normal() {
        for (hint, expected) in [
            (None, NoticeUrgency::Normal),
            (Some(Box::new(0u8) as Box<dyn RefArg>), NoticeUrgency::Low),
            (Some(Box::new(1u8)), NoticeUrgency::Normal),
            (Some(Box::new(2u8)), NoticeUrgency::Critical),
            (Some(Box::new(255u8)), NoticeUrgency::Normal),
            (Some(Box::new(2u32)), NoticeUrgency::Normal),
        ] {
            let mut hints = PropMap::new();
            if let Some(value) = hint {
                hints.insert("urgency".into(), Variant(value));
            }
            let call = notify(Vec::<String>::new(), hints, -1);
            let Method::Notify(data) = Method::parse(&call).unwrap() else {
                panic!()
            };
            assert_eq!(data.urgency, expected);
        }
    }

    #[test]
    fn reject_partial_or_wrong_signatures_before_mutating_history() {
        let empty = Vec::<String>::new;
        for message in [
            notify(vec!["missing-title"], PropMap::new(), -1),
            notify(Vec::<u32>::new(), PropMap::new(), -1),
            notify(empty(), Vec::<u32>::new(), -1),
            notify(empty(), PropMap::new(), -2),
            notify(empty(), PropMap::new(), 0).append1(1u32),
            notify(vec!["x"; 66], PropMap::new(), -1),
        ] {
            assert!(matches!(Method::parse(&message), Err(INVALID)));
        }
    }
}
