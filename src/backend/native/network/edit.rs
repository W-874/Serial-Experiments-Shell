//! A saved-profile mutation is distinct from association. Do not disconnect
//! devices, request credentials, or fall back to unversioned Update.
use super::{
    ACTIVE, AP, Auth, Bus, DEVICE, Feedback, Interfaces, MANAGER, NM, Objects, Path, PropMap, ROOT,
    Result, Target, Variant, WIRELESS, keep, overview,
    profiles::{Permissions, Profile, SETTINGS},
    prop_cast,
    wire::Document,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, PartialEq)]
pub(super) struct Identity {
    pub id: String,
    pub uuid: String,
    pub own: bool,
    pub writable: bool,
}

pub(super) fn uuid_valid(uuid: &str) -> bool {
    uuid.len() == 36
        && uuid.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
        && uuid.bytes().any(|c| c != b'-' && c != b'0')
}

impl Identity {
    pub(super) fn parse(connection: &PropMap, supported: bool) -> Option<Self> {
        let id = prop_cast::<String>(connection, "id")?;
        let uuid = prop_cast::<String>(connection, "uuid")?;
        if id.trim().is_empty() || id.len() > 256 || !uuid_valid(uuid) {
            return None;
        }
        // A restricted profile still participates in duplicate detection.
        let writable = supported
            && (!connection.contains_key("read-only")
                || prop_cast::<bool>(connection, "read-only") == Some(&false));
        // NetworkManager requires modify.own only for a single user ACL.
        // It checks the actual caller on GetSettings and again on the write.
        let own = connection.contains_key("permissions")
            && prop_cast::<Vec<String>>(connection, "permissions")?.len() == 1;
        Some(Self {
            id: id.clone(),
            uuid: uuid.clone(),
            own,
            writable,
        })
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Edit {
    pub identity: Identity,
    pub method: Option<String>,
    pub auto_connect: bool,
    pub version: u64,
    pub removable: bool,
}

pub(super) fn version(cache: &Objects, path: &Path) -> Option<u64> {
    let id = path.strip_prefix("/org/freedesktop/NetworkManager/Settings/")?;
    let value = *cache.property::<u64>(path, SETTINGS, "VersionId")?;
    // Unsaved, generated, volatile and externally managed profiles must
    // never be persisted or removed through this interface.
    (!id.is_empty()
        && id.bytes().all(|c| c.is_ascii_digit())
        && value > 0
        && cache.property::<bool>(path, SETTINGS, "Unsaved") == Some(&false)
        && cache.property::<u32>(path, SETTINGS, "Flags") == Some(&0))
    .then_some(value)
}

/// An activating or deactivating connection also protects the profile.
/// Missing objects and incomplete active identities fail closed.
pub(super) fn inactive(cache: &Objects, profile: &Path, uuid: &str) -> bool {
    let Some(active) = cache.property::<Vec<Path>>(&MANAGER.into(), NM, "ActiveConnections") else {
        return false;
    };
    let distinct = |path: &Path| {
        cache
            .property::<Path>(path, ACTIVE, "Connection")
            .is_some_and(|p| p != profile && *p != "/")
            && cache
                .property::<String>(path, ACTIVE, "Uuid")
                .is_some_and(|id| uuid_valid(id) && !id.eq_ignore_ascii_case(uuid))
    };
    active.iter().all(distinct)
        && cache.iter(ACTIVE).all(|(p, _)| distinct(p))
        && cache.iter(DEVICE).all(|(_, props)| {
            prop_cast::<Path>(props, "ActiveConnection").is_none_or(|p| *p == "/" || distinct(p))
        })
}

/// Bind the entire visible profile set, not just the chosen row. That keeps a
/// duplicate profile added or renamed during confirmation from being ignored.
fn versions(cache: &Objects, card: &Path) -> Option<Vec<(Path, u64)>> {
    let profiles = cache.property::<Vec<Path>>(card, DEVICE, "AvailableConnections")?;
    if profiles.is_empty() || profiles.len() > 128 {
        return None;
    }
    let mut result = Vec::with_capacity(profiles.len());
    for path in profiles {
        let version = *cache.property::<u64>(path, SETTINGS, "VersionId")?;
        if version == 0 {
            return None;
        }
        result.push((path.clone(), version));
    }
    result.sort();
    (!result.windows(2).any(|w| w[0] == w[1])).then_some(result)
}

pub(super) fn available(cache: &Objects, card: &Path) -> bool {
    versions(cache, card)
        .is_some_and(|all| all.iter().any(|(path, _)| version(cache, path).is_some()))
}

pub(super) struct Change {
    card: Path,
    ap: Path,
    ssid: Vec<u8>,
    auth: Auth,
    profile: Path,
    edit: Edit,
    versions: Vec<(Path, u64)>,
    forget: bool,
}

impl Change {
    pub(super) fn new(cache: &Objects, card: &Path, target: &Target, forget: bool) -> Result<Self> {
        let edit = target.edit.as_deref().cloned().ok_or(Feedback::Denied)?;
        if forget && !edit.removable {
            return Err(Feedback::Denied);
        }
        Ok(Self {
            card: card.clone(),
            ap: target.ap.clone(),
            ssid: target.ssid.clone(),
            auth: target.auth,
            profile: target.profile.clone().ok_or(Feedback::Stale)?,
            edit,
            versions: versions(cache, card).ok_or(Feedback::Stale)?,
            forget,
        })
    }

    fn valid(&self, cache: &Objects) -> bool {
        let Ok((ids, _)) = overview(cache, false) else {
            return false;
        };
        ids.powered
            && ids.device.as_ref() == Some(&self.card)
            && cache
                .property::<Vec<Path>>(&self.card, WIRELESS, "AccessPoints")
                .is_some_and(|aps| aps.contains(&self.ap))
            && cache.property::<Vec<u8>>(&self.ap, AP, "Ssid") == Some(&self.ssid)
            && cache.get(&self.ap, AP).and_then(Auth::from_ap) == Some(self.auth)
            && version(cache, &self.profile) == Some(self.edit.version)
            && versions(cache, &self.card).as_deref() == Some(self.versions.as_slice())
            && (!self.forget
                || (ids.current.as_ref() != Some(&self.ap)
                    && inactive(cache, &self.profile, &self.edit.identity.uuid)))
    }

    async fn read<const FULL: bool>(&self, bus: &Bus, owner: &str) -> Result<Interfaces> {
        let (doc,): (Document<FULL>,) = bus
            .call(owner, &self.profile, SETTINGS, "GetSettings", ())
            .await?;
        let profile = Profile::parse(self.profile.clone(), &doc).ok_or(Feedback::Stale)?;
        if profile.identity.as_ref() != Some(&self.edit.identity)
            || profile.ssid != self.ssid
            || profile.method != self.edit.method
            || profile.auto_connect != self.edit.auto_connect
        {
            return Err(Feedback::Stale);
        }
        Ok(doc.data)
    }

    pub(super) async fn run(
        self,
        bus: &Bus,
        owner: &str,
        sent: Rc<Cell<bool>>,
    ) -> Result<Option<Path>> {
        let mut document = if self.forget {
            self.read::<false>(bus, owner).await?
        } else {
            self.read::<true>(bus, owner).await?
        };
        if !Permissions::query(bus, owner)
            .await?
            .allows(&self.edit.identity)
        {
            return Err(Feedback::Denied);
        }
        // One fresh ObjectManager reply checks profile versions, device and
        // every active link together. Delete has no version or inactivity
        // argument. Never retry it, including after an ambiguous timeout.
        if !self.valid(&Objects::load(bus, owner, ROOT, keep).await?) {
            return Err(Feedback::Stale);
        }
        // Return to the biased actor loop before the first write. Cancellation,
        // owner loss, panel closure and queued identity changes take priority.
        tokio::task::yield_now().await;
        if self.forget {
            sent.set(true);
            bus.call::<()>(owner, &self.profile, SETTINGS, "Delete", ())
                .await?;
        } else {
            document
                .get_mut("connection")
                .ok_or(Feedback::Stale)?
                .insert(
                    "autoconnect".into(),
                    Variant(Box::new(!self.edit.auto_connect)),
                );
            let mut options = PropMap::new();
            options.insert("version-id".into(), Variant(Box::new(self.edit.version)));
            // TO_DISK | NO_REAPPLY. An entirely secret-free payload lets
            // NetworkManager retain its existing system and agent secrets.
            sent.set(true);
            let reply: std::result::Result<(PropMap,), _> = bus
                .call_raw(
                    owner,
                    &self.profile,
                    SETTINGS,
                    "Update2",
                    (document, 0x41u32, options),
                )
                .await;
            reply.map_err(|error| {
                if error
                    .name()
                    .is_some_and(|name| name.ends_with(".VersionIdMismatch"))
                {
                    Feedback::Stale
                } else {
                    super::super::bus::failure(&error)
                }
            })?;
        }
        Ok(None)
    }
}
