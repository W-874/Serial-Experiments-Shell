//! Only inspect profiles made available to the selected Wi-Fi device.
//! GetSettings omits secrets. Retain only the identity and display fields,
//! and release them when the detailed view is no longer needed.
use super::{
    Bus, Feedback, Interfaces, MANAGER, NM, Objects, Path, Result,
    edit::{Edit, Identity, inactive, version},
    wire::Document,
};
use dbus::arg::{PropMap, RefArg, Variant, prop_cast};
use rustix::rand::{GetRandomFlags, getrandom};
use std::{collections::HashMap, time::Duration};
use tokio::time::timeout;

pub(super) const SETTINGS: &str = "org.freedesktop.NetworkManager.Settings.Connection";
pub(super) const WIFI: &str = "802-11-wireless";
pub(super) const SECURITY: &str = "802-11-wireless-security";
const PSK: u32 = 0x100;
const EAP: u32 = 0x200;
const SAE: u32 = 0x400;
const OWE: u32 = 0x800;
const SUITE_B: u32 = 0x2000;

pub(super) struct NewProfile {
    pub settings: Interfaces,
    pub options: PropMap,
    pub uuid: String,
    // Only personal WPA / SAE needs a SecretAgent.
    pub sae: Option<bool>,
}

fn fresh_uuid() -> Result<String> {
    let mut bytes = [0u8; 16];
    if getrandom(&mut bytes[..], GetRandomFlags::empty()).map_err(|_| Feedback::Failed)?
        != bytes.len()
    {
        return Err(Feedback::Failed);
    }
    bytes[6] = 0x40 | (bytes[6] & 0x0f);
    bytes[8] = 0x80 | (bytes[8] & 0x3f);
    let mut uuid = format!("{:032x}", u128::from_be_bytes(bytes));
    for i in [20, 16, 12, 8] {
        uuid.insert(i, '-');
    }
    Ok(uuid)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Auth {
    Open,
    Legacy,
    Protected(u32),
}

impl Auth {
    pub(super) fn from_ap(ap: &PropMap) -> Option<Self> {
        let flags = *prop_cast::<u32>(ap, "Flags")?;
        let wpa = *prop_cast::<u32>(ap, "WpaFlags")? | *prop_cast::<u32>(ap, "RsnFlags")?;
        Some(if wpa != 0 {
            Self::Protected(wpa & (PSK | EAP | SAE | OWE | SUITE_B))
        } else if flags & 1 != 0 {
            Self::Legacy
        } else {
            Self::Open
        })
    }

    fn accepts(self, key: Option<&str>) -> bool {
        match (self, key) {
            (Self::Open, None) | (Self::Legacy, Some("none" | "ieee8021x")) => true,
            (Self::Protected(flags), Some(method)) => {
                let accepted = match method {
                    "wpa-psk" => PSK | SAE,
                    "sae" => SAE,
                    "owe" => OWE,
                    "wpa-eap" => EAP,
                    "wpa-eap-suite-b-192" => SUITE_B,
                    _ => return false,
                };
                flags & accepted != 0
            }
            _ => false,
        }
    }

    pub(super) fn transient_method(self) -> Result<Option<&'static str>> {
        Ok(match self {
            Self::Open => None,
            Self::Protected(flags) if flags & PSK != 0 => Some("wpa-psk"),
            Self::Protected(flags) if flags & SAE != 0 => Some("sae"),
            Self::Protected(flags) if flags & OWE != 0 => Some("owe"),
            _ => return Err(Feedback::AgentRequired),
        })
    }

    // New profiles last only until disconnection. A fresh UUID scopes any
    // callback to this operation, including retries on the very same AP.
    pub(super) fn transient(self, ssid: Vec<u8>) -> Result<NewProfile> {
        fn value(v: impl RefArg + 'static) -> Variant<Box<dyn RefArg>> {
            Variant(Box::new(v))
        }
        let uuid = fresh_uuid()?;
        let mut profile = Interfaces::from([
            (
                "connection".into(),
                PropMap::from([
                    ("autoconnect".into(), value(false)),
                    ("uuid".into(), value(uuid.clone())),
                    ("type".into(), value(WIFI.to_owned())),
                ]),
            ),
            (WIFI.into(), PropMap::from([("ssid".into(), value(ssid))])),
        ]);
        let method = self.transient_method()?;
        if let Some(method) = method {
            let mut security = PropMap::from([("key-mgmt".into(), value(method.to_owned()))]);
            if method != "owe" {
                // NM_SETTING_SECRET_FLAG_NOT_SAVED
                security.insert("psk-flags".into(), value(2u32));
            }
            profile.insert(SECURITY.into(), security);
        }
        Ok(NewProfile {
            settings: profile,
            options: PropMap::from([("persist".into(), value("volatile".to_owned()))]),
            uuid,
            sae: method.filter(|m| *m != "owe").map(|m| m == "sae"),
        })
    }
}

pub(super) struct Profile {
    pub path: Path,
    pub ssid: Vec<u8>,
    pub method: Option<String>,
    pub auto_connect: bool,
    pub identity: Option<Identity>,
}

impl Profile {
    pub(super) fn parse<const FULL: bool>(path: Path, doc: &Document<FULL>) -> Option<Self> {
        let settings = &doc.data;
        let connection = settings.get("connection")?;
        let wireless = settings.get(WIFI)?;
        if prop_cast::<String>(connection, "type")? != WIFI
            || (wireless.contains_key("mode")
                && prop_cast::<String>(wireless, "mode")?.as_str() != "infrastructure")
        {
            return None;
        }
        let method = match settings.get(SECURITY) {
            Some(sec) => Some(prop_cast::<String>(sec, "key-mgmt")?.clone()),
            None => None,
        };
        let ssid = prop_cast::<Vec<u8>>(wireless, "ssid")?;
        let auto_connect = if connection.contains_key("autoconnect") {
            *prop_cast::<bool>(connection, "autoconnect")?
        } else {
            true
        };
        (1..=32).contains(&ssid.len()).then(|| Self {
            path,
            ssid: ssid.clone(),
            method,
            auto_connect,
            identity: Identity::parse(connection, doc.supported),
        })
    }
}

#[derive(Default)]
pub(super) struct Permissions {
    system: bool,
    own: bool,
}

impl Permissions {
    pub(super) async fn query(bus: &Bus, owner: &str) -> Result<Self> {
        let (values,): (HashMap<String, String>,) =
            bus.call(owner, MANAGER, NM, "GetPermissions", ()).await?;
        let yes = |name: &str| values.get(name).is_some_and(|result| result == "yes");
        Ok(Self {
            system: yes("org.freedesktop.NetworkManager.settings.modify.system"),
            own: yes("org.freedesktop.NetworkManager.settings.modify.own"),
        })
    }

    pub(super) fn allows(&self, id: &Identity) -> bool {
        id.writable && if id.own { self.own } else { self.system }
    }
}

#[derive(Default)]
pub(super) struct Profiles {
    saved: Vec<Profile>,
    pub error: Option<Feedback>,
    permissions: Permissions,
}

pub(super) struct Selection {
    pub profile: Path,
    pub auto_connect: bool,
    pub ambiguous: bool,
    pub edit: Option<Edit>,
}

impl Profiles {
    pub(super) async fn load(
        bus: &Bus,
        owner: &str,
        paths: Vec<Path>,
        may_edit: bool,
    ) -> Result<Self> {
        // One outstanding call, one deadline for the whole batch. A large
        // profile list must not multiply the bus timeout by its length.
        let mut out = Self::default();
        let count = paths.len();
        let fetch = async {
            for path in paths {
                let settings: Result<(Document<false>,)> =
                    bus.call(owner, &path, SETTINGS, "GetSettings", ()).await;
                match settings {
                    Ok((doc,)) => out.saved.extend(Profile::parse(path, &doc)),
                    Err(error) => out.error = Some(error),
                }
            }
            if may_edit
                && out.error.is_none()
                && out.saved.len() == count
                && out.saved.iter().all(|p| p.identity.is_some())
                && out
                    .saved
                    .iter()
                    .any(|p| p.identity.as_ref().is_some_and(|id| id.writable))
            {
                out.permissions = Permissions::query(bus, owner).await.unwrap_or_default();
            }
        };
        if timeout(Duration::from_secs(5), fetch).await.is_err() {
            out.error = Some(Feedback::Timeout);
        }
        Ok(out)
    }

    pub(super) fn matching(&self, cache: &Objects, ssid: &[u8], auth: Auth) -> Option<Selection> {
        let mut candidates = self
            .saved
            .iter()
            .filter(|p| p.ssid == ssid && auth.accepts(p.method.as_deref()));
        let selected = candidates.next()?;
        let ambiguous = candidates.next().is_some();
        let edit = selected.identity.as_ref().and_then(|id| {
            if ambiguous
                || self.error.is_some()
                || !self.permissions.allows(id)
                || self.saved.iter().any(|other| {
                    other.path != selected.path
                        && (other.ssid == selected.ssid
                            || other.identity.as_ref().is_some_and(|p| {
                                p.id == id.id || p.uuid.eq_ignore_ascii_case(&id.uuid)
                            }))
                })
            {
                return None;
            }
            Some(Edit {
                identity: id.clone(),
                method: selected.method.clone(),
                auto_connect: selected.auto_connect,
                version: version(cache, &selected.path)?,
                removable: inactive(cache, &selected.path, &id.uuid),
            })
        });
        Some(Selection {
            profile: selected.path.clone(),
            auto_connect: !ambiguous && selected.auto_connect,
            ambiguous,
            edit,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_ap_cannot_reuse_a_protected_profile() {
        let auth = Auth::Protected(PSK | SAE);
        let ssid = b"same label".to_vec();
        let profile = Document::<false> {
            data: auth.transient(ssid.clone()).unwrap().settings,
            supported: true,
        };
        let path = Path::from("/fixture/profile");
        let profiles = Profiles {
            saved: vec![Profile::parse(path.clone(), &profile).unwrap()],
            ..Default::default()
        };
        let cache = Objects::from_objects(Default::default(), super::super::keep);
        let matched = profiles.matching(&cache, &ssid, auth).unwrap();
        assert_eq!(matched.profile, path);
        assert!(!matched.auto_connect && matched.edit.is_none());
        assert!(profiles.matching(&cache, &ssid, Auth::Open).is_none());
        assert!(
            profiles
                .matching(&cache, &ssid, Auth::Protected(EAP))
                .is_none()
        );
        assert!(profiles.matching(&cache, b"same label\0", auth).is_none());
    }

    #[test]
    fn new_personal_connection_is_volatile_and_bound_to_a_fresh_uuid() {
        let new = Auth::Protected(SAE).transient(b"fixture".to_vec()).unwrap();
        assert_eq!(new.sae, Some(true));
        let uuid = &new.uuid;
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "4");
        assert!(matches!(&uuid[19..20], "8" | "9" | "a" | "b"));
        assert_ne!(uuid, &fresh_uuid().unwrap());
        assert_eq!(
            prop_cast::<String>(&new.settings["connection"], "uuid"),
            Some(uuid)
        );
        assert_eq!(
            prop_cast::<String>(&new.options, "persist").unwrap(),
            "volatile"
        );
        let sec = &new.settings[SECURITY];
        assert_eq!(prop_cast::<String>(sec, "key-mgmt").unwrap(), "sae");
        assert_eq!(prop_cast::<u32>(sec, "psk-flags"), Some(&2));
        assert!(!sec.contains_key("psk"));
        assert_eq!(Auth::Open.transient(vec![1]).unwrap().sae, None);
        assert_eq!(Auth::Protected(OWE).transient(vec![1]).unwrap().sae, None);
        assert!(Auth::Protected(EAP).transient(Vec::new()).is_err());
        assert!(Auth::Legacy.transient(Vec::new()).is_err());
    }
}
