//! Keep only fresh reply envelopes while waiting for UI input. Neither the
//! incoming request nor its settings dictionary escapes the bus callback.
use super::{Answer, Challenge, Provider, wifi};
use dbus::{Message, arg::Variant};
use std::collections::BTreeMap;
use zeroize::{Zeroize, Zeroizing};

const NO_SECRETS: &str = "org.freedesktop.NetworkManager.SecretAgent.NoSecrets";
const USER_CANCELED: &str = "org.freedesktop.NetworkManager.SecretAgent.UserCanceled";
const AGENT_CANCELED: &str = "org.freedesktop.NetworkManager.SecretAgent.AgentCanceled";
const REJECTED: &str = "org.bluez.Error.Rejected";
const CANCELED: &str = "org.bluez.Error.Canceled";

fn error(call: &Message, name: &'static str) -> Message {
    call.error(&name.into(), c"Request declined")
}

pub(super) fn decline(call: &Message, provider: Provider) -> Message {
    error(
        call,
        if provider == Provider::Network {
            NO_SECRETS
        } else {
            REJECTED
        },
    )
}

pub(super) enum Expected {
    Decision,
    Psk,
    Sae,
    Pin,
    Passkey,
}

impl Expected {
    pub(super) fn for_challenge(challenge: &Challenge) -> Option<Self> {
        match challenge {
            Challenge::Authorize | Challenge::AuthorizeService(_) | Challenge::Confirm(_) => {
                Some(Self::Decision)
            }
            Challenge::WifiPsk => Some(Self::Psk),
            Challenge::WifiSae => Some(Self::Sae),
            Challenge::Pin => Some(Self::Pin),
            Challenge::Passkey => Some(Self::Passkey),
            Challenge::DisplayPin(_) | Challenge::DisplayKey(_, _) => None,
        }
    }

    pub(super) fn valid(&self, value: &str) -> bool {
        match self {
            Self::Psk => match value.len() {
                8..=63 => value.bytes().all(|b| (0x20..=0x7e).contains(&b)),
                64 => value.bytes().all(|b| b.is_ascii_hexdigit()),
                _ => false,
            },
            Self::Sae => (1..=256).contains(&value.len()) && !value.chars().any(char::is_control),
            Self::Pin => {
                (1..=16).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric())
            }
            Self::Passkey => {
                (1..=6).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
            }
            Self::Decision => false,
        }
    }
}

pub(super) struct Response {
    kind: Expected,
    accept: Message,
    reject: Message,
    cancel: Message,
}

impl Response {
    pub(super) fn new(call: &Message, provider: Provider, kind: Expected) -> Self {
        // A rejection for our own active profile must not cause NetworkManager
        // to fall through to another desktop's agent and ask a second time.
        let (reject, cancel) = if provider == Provider::Network {
            (USER_CANCELED, AGENT_CANCELED)
        } else {
            (REJECTED, CANCELED)
        };
        Self {
            kind,
            accept: call.method_return(),
            reject: error(call, reject),
            cancel: error(call, cancel),
        }
    }

    pub(super) fn cancel(self, from_daemon: bool) -> Message {
        if from_daemon {
            self.cancel
        } else {
            self.reject
        }
    }

    pub(super) fn finish(self, answer: Option<Answer>) -> Message {
        match answer {
            Some(Answer::Approved) if matches!(self.kind, Expected::Decision) => self.accept,
            Some(Answer::Text(mut value)) if self.kind.valid(&value) => match self.kind {
                Expected::Psk | Expected::Sae => {
                    terminate(&mut value);
                    let setting = BTreeMap::from([("psk", Variant(value.as_str()))]);
                    self.accept
                        .append1(BTreeMap::from([(wifi::SECURITY, setting)]))
                }
                Expected::Pin => {
                    terminate(&mut value);
                    self.accept.append1(value.as_str())
                }
                Expected::Passkey => {
                    let Ok(mut number) = value.parse::<u32>() else {
                        return self.reject;
                    };
                    let message = self.accept.append1(number);
                    number.zeroize();
                    message
                }
                Expected::Decision => self.reject,
            },
            _ => self.reject,
        }
    }
}

// dbus 0.9's &str encoder can borrow a NUL-terminated string directly. Giving
// it one avoids an additional unprotected temporary Vec. libdbus and the bus
// still own their transport buffers. Never reallocate an unwiped string.
fn terminate(value: &mut Zeroizing<String>) {
    if value.capacity() == value.len() {
        let mut buffer = Zeroizing::new(String::with_capacity(value.len() + 1));
        buffer.push_str(value);
        value.zeroize();
        *value = buffer;
    }
    value.push('\0');
}
