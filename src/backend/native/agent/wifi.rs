//! Only a fresh profile created for this operation may ask for its PSK.
//! Never decode the settings into a PropMap. GetSecrets can contain unrelated
//! sensitive fields and SaveSecrets can contain an entire credential set.
use super::{Challenge, Path, Request};
use dbus::{
    Message,
    arg::{ArgType, Iter, Variant},
};

pub(super) const MANAGER_PATH: &str = "/org/freedesktop/NetworkManager/AgentManager";
pub(super) const MANAGER: &str = "org.freedesktop.NetworkManager.AgentManager";
pub(super) const AGENT_PATH: &str = "/org/freedesktop/NetworkManager/SecretAgent";
pub(super) const AGENT: &str = "org.freedesktop.NetworkManager.SecretAgent";
pub(super) const SECURITY: &str = "802-11-wireless-security";
const SETTINGS: &str = "/org/freedesktop/NetworkManager/Settings/";
const WIRELESS: &str = "802-11-wireless";
const NOT_SAVED: u32 = 2;
const ALLOW_INTERACTION: u32 = 1;
const REQUEST_NEW: u32 = 2;
const USER_REQUESTED: u32 = 4;
const WPS_PBC_ACTIVE: u32 = 8;

pub(super) struct Target {
    pub uuid: String,
    pub ssid: Vec<u8>,
    pub sae: bool,
}

impl Target {
    pub(super) fn parse(&self, msg: &Message) -> Option<Request> {
        match msg.member().as_deref()? {
            "GetSecrets" if !msg.get_no_reply() => self.get(msg.iter_init()),
            "CancelGetSecrets" => {
                let mut args = msg.iter_init();
                let path = profile(&mut args)?;
                (args.arg_type() == ArgType::Invalid).then_some(Request::Cancel(Some(path)))
            }
            // In particular, never even open a SaveSecrets or DeleteSecrets body.
            _ => None,
        }
    }

    fn get(&self, mut args: Iter<'_>) -> Option<Request> {
        let settings = array(&mut args, "a{sa{sv}}")?;
        let path = profile(&mut args)?;
        // NetworkManager's wireless backend normally supplies no hints.
        // An explicit hint must be exclusively for this one key.
        let mut hints = array(&mut args, "as")?;
        if hints.arg_type() != ArgType::Invalid
            && (hints.read::<&str>().ok()? != "psk" || hints.arg_type() != ArgType::Invalid)
        {
            return None;
        }
        let flags = args.read::<u32>().ok()?;
        let required = ALLOW_INTERACTION | USER_REQUESTED;
        let allowed = required | REQUEST_NEW | WPS_PBC_ACTIVE;
        if flags & required != required
            || flags & !allowed != 0
            || args.arg_type() != ArgType::Invalid
        {
            return None;
        }

        let [connection, wireless, security] =
            select(settings, ["connection", WIRELESS, SECURITY])?;
        let [uuid, kind] = select(connection?.recurse(ArgType::Array)?, ["uuid", "type"])?;
        if uuid?.get::<Variant<&str>>()?.0 != self.uuid
            || kind?.get::<Variant<&str>>()?.0 != WIRELESS
        {
            return None;
        }
        let [ssid] = select(wireless?.recurse(ArgType::Array)?, ["ssid"])?;
        if ssid?.get::<Variant<&[u8]>>()?.0 != self.ssid {
            return None;
        }
        let [management, flags, existing] = select(
            security?.recurse(ArgType::Array)?,
            ["key-mgmt", "psk-flags", "psk"],
        )?;
        let method = if self.sae { "sae" } else { "wpa-psk" };
        if existing.is_some()
            || management?.get::<Variant<&str>>()?.0 != method
            || flags?.get::<Variant<u32>>()?.0 != NOT_SAVED
        {
            return None;
        }
        let challenge = if self.sae {
            Challenge::WifiSae
        } else {
            Challenge::WifiPsk
        };
        Some(Request::Ask(challenge, Some(path)))
    }
}

fn profile(args: &mut Iter<'_>) -> Option<Path> {
    let path = args.read::<Path>().ok()?;
    let id = path.strip_prefix(SETTINGS)?;
    if id.is_empty()
        || !id.bytes().all(|b| b.is_ascii_digit())
        || args.read::<&str>().ok()? != SECURITY
    {
        return None;
    }
    Some(path)
}

fn array<'a>(args: &mut Iter<'a>, signature: &str) -> Option<Iter<'a>> {
    if args.arg_type() != ArgType::Array || args.signature() != signature {
        return None;
    }
    let entries = args.recurse(ArgType::Array)?;
    Iter::next(args);
    Some(entries)
}

/// Return borrowed cursors, leaving every value unopened. Reject ambiguous
/// duplicate keys and bound the work per section. Iter::next advances without
/// decoding values, whereas Iterator::next would materialize a RefArg.
fn select<'a, const N: usize>(mut map: Iter<'a>, keys: [&str; N]) -> Option<[Option<Iter<'a>>; N]> {
    let mut fields = [None; N];
    for _ in 0..128 {
        if map.arg_type() == ArgType::Invalid {
            return Some(fields);
        }
        let mut entry = map.recurse(ArgType::DictEntry)?;
        let key = entry.read::<&str>().ok()?;
        if let Some(index) = keys.iter().position(|&candidate| candidate == key)
            && fields[index].replace(entry).is_some()
        {
            return None;
        }
        Iter::next(&mut map);
    }
    None
}
