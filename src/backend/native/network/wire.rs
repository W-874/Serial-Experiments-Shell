//! GetSettings excludes secrets by contract. The normal view only opens
//! identity and state fields. Inspect the remaining signatures before offering
//! an edit: Update2 replaces the entire dictionary, so dropping a field or
//! changing a wire type would be destructive. Never open a secret value.
use super::{
    Interfaces, PropMap,
    profiles::{SECURITY, WIFI},
};
use dbus::{
    Signature,
    arg::{Arg, ArgType, Get, Iter, RefArg, Variant},
};
use std::collections::HashSet;

pub(super) struct Document<const FULL: bool> {
    pub data: Interfaces,
    pub supported: bool,
}

impl<const FULL: bool> Arg for Document<FULL> {
    const ARG_TYPE: ArgType = ArgType::Array;
    fn signature() -> Signature<'static> {
        <Interfaces as Arg>::signature()
    }
}

fn summary(group: &str, key: &str) -> bool {
    match group {
        "connection" => matches!(
            key,
            "id" | "uuid" | "type" | "permissions" | "autoconnect" | "read-only"
        ),
        WIFI => matches!(key, "ssid" | "mode"),
        SECURITY => key == "key-mgmt",
        _ => false,
    }
}

fn supported(group: &str, key: &str) -> bool {
    if matches!(
        key,
        "psk"
            | "password"
            | "password-raw"
            | "pin"
            | "secrets"
            | "private-key"
            | "wep-key0"
            | "wep-key1"
            | "wep-key2"
            | "wep-key3"
    ) || key.ends_with("-password")
    {
        return false;
    }
    match group {
        "connection" | WIFI | "ipv4" | "ipv6" | "proxy" | "match" | "ethtool" => true,
        SECURITY => matches!(
            key,
            "key-mgmt"
                | "auth-alg"
                | "proto"
                | "pairwise"
                | "group"
                | "pmf"
                | "psk-flags"
                | "wps-method"
                | "fils"
                | "wep-key-flags"
                | "wep-key-type"
                | "wep-tx-keyidx"
                | "leap-password-flags"
        ),
        _ => false,
    }
}

fn scalar(signature: &str) -> bool {
    matches!(
        signature,
        "b" | "s" | "i" | "u" | "t" | "x" | "y" | "q" | "ay" | "as" | "au"
    )
}

// Address, route and policy-rule records contain scalar variants. Check
// duplicate keys before decoding them into maps, including empty arrays.
fn records(mut input: Iter<'_>) -> Option<()> {
    let mut rows = input.recurse(ArgType::Array)?;
    let mut count = 0;
    while rows.arg_type() != ArgType::Invalid {
        count += 1;
        if count > 512 {
            return None;
        }
        let mut fields = rows.recurse(ArgType::Array)?;
        let mut names = HashSet::new();
        while fields.arg_type() != ArgType::Invalid {
            let mut entry = fields.recurse(ArgType::DictEntry)?;
            if !names.insert(entry.read::<&str>().ok()?)
                || names.len() > 64
                || !scalar(&entry.recurse(ArgType::Variant)?.signature())
            {
                return None;
            }
            Iter::next(&mut fields);
        }
        Iter::next(&mut rows);
    }
    Some(())
}

fn safe_value(input: &mut Iter<'_>) -> bool {
    match &*input.signature() {
        "aa{sv}" => records(*input).is_some(),
        "aau" | "aay" | "a(ayuay)" | "a(ayuayu)" => true,
        signature => scalar(signature),
    }
}

fn decode(mut input: Iter<'_>) -> Option<Variant<Box<dyn RefArg>>> {
    let signature = input.signature();
    let value: Box<dyn RefArg> = match &*signature {
        // Use typed containers to preserve the inner signature of empty arrays.
        "aa{sv}" => Box::new(input.get::<Vec<PropMap>>()?),
        "aau" => Box::new(input.get::<Vec<Vec<u32>>>()?),
        "aay" => Box::new(input.get::<Vec<Vec<u8>>>()?),
        "a(ayuay)" => Box::new(input.get::<Vec<(Vec<u8>, u32, Vec<u8>)>>()?),
        "a(ayuayu)" => Box::new(input.get::<Vec<(Vec<u8>, u32, Vec<u8>, u32)>>()?),
        _ => input.get_refarg()?,
    };
    (value.signature() == signature).then_some(Variant(value))
}

impl<'a, const FULL: bool> Get<'a> for Document<FULL> {
    fn get(input: &mut Iter<'a>) -> Option<Self> {
        if input.arg_type() != ArgType::Array || input.signature() != Self::signature() {
            return None;
        }
        let mut groups = input.recurse(ArgType::Array)?;
        let mut data = Interfaces::new();
        let mut complete = true;
        while groups.arg_type() != ArgType::Invalid {
            let mut entry = groups.recurse(ArgType::DictEntry)?;
            let group = entry.read::<&str>().ok()?;
            if data.len() >= 24 || group.len() > 128 || data.contains_key(group) {
                return None;
            }
            let mut fields = entry.recurse(ArgType::Array)?;
            complete &= group == SECURITY || supported(group, "");
            let mut keys = HashSet::new();
            let mut kept = PropMap::new();
            while fields.arg_type() != ArgType::Invalid {
                let mut field = fields.recurse(ArgType::DictEntry)?;
                let key = field.read::<&str>().ok()?;
                if keys.len() >= 256 || key.len() > 128 || !keys.insert(key) {
                    return None;
                }
                if !supported(group, key) {
                    if FULL {
                        return None;
                    }
                    complete = false;
                    Iter::next(&mut fields);
                    continue;
                }
                let mut value = field.recurse(ArgType::Variant)?;
                let safe = safe_value(&mut value);
                complete &= safe;
                if FULL || summary(group, key) {
                    if !safe {
                        return None;
                    }
                    kept.insert(key.to_owned(), decode(value)?);
                }
                Iter::next(&mut fields);
            }
            data.insert(group.to_owned(), kept);
            Iter::next(&mut groups);
        }
        Some(Self {
            data,
            supported: complete,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::native::radio::fixtures::value;
    use dbus::Message;

    fn message(data: Interfaces) -> Message {
        Message::new_signal("/", "org.example.Network", "Fixture")
            .unwrap()
            .append1(data)
    }

    #[test]
    fn complete_read_preserves_even_empty_typed_containers() {
        let data = Interfaces::from([(
            "ipv6".into(),
            PropMap::from([
                ("address-data".into(), value(Vec::<PropMap>::new())),
                (
                    "routes".into(),
                    value(Vec::<(Vec<u8>, u32, Vec<u8>, u32)>::new()),
                ),
                ("dns".into(), value(vec![vec![0u8; 16]])),
            ]),
        )]);
        let wire = message(data);
        let (partial,): (Document<false>,) = wire.read_all().unwrap();
        assert!(partial.supported && partial.data["ipv6"].is_empty());
        let (whole,): (Document<true>,) = wire.read_all().unwrap();
        let (copy,): (Document<true>,) = message(whole.data).read_all().unwrap();
        let ip = &copy.data["ipv6"];
        assert_eq!(ip["address-data"].0.signature(), "aa{sv}");
        assert_eq!(ip["routes"].0.signature(), "a(ayuayu)");
        assert_eq!(ip["dns"].0.signature(), "aay");
    }

    #[test]
    fn unexpected_sensitive_keys_are_never_materialized_or_forwarded() {
        let wire = message(Interfaces::from([(
            SECURITY.into(),
            PropMap::from([
                ("key-mgmt".into(), value("wpa-psk".to_owned())),
                ("psk".into(), value(false)),
            ]),
        )]));
        let (partial,): (Document<false>,) = wire.read_all().unwrap();
        assert!(!partial.supported);
        assert!(!partial.data[SECURITY].contains_key("psk"));
        assert!(wire.read_all::<(Document<true>,)>().is_err());
    }
}
