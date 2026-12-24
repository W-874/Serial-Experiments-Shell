//! Select a physical uplink independently of Wi-Fi radio power. VPN and tunnel
//! connections can own the default route without being the underlying link.
use super::{ACTIVE, DEVICE, MANAGER, NM, Objects, Path, WIRELESS, profiles, prop_cast};
use crate::backend::{Connectivity, LinkInfo, LinkType, NetworkSnapshot, label};

pub(super) const WIRED: &str = "org.freedesktop.NetworkManager.Device.Wired";
const ETHERNET: &str = "802-3-ethernet";

fn active<'a>(cache: &'a Objects, card: &Path) -> Option<&'a Path> {
    let id = cache.property::<Path>(card, DEVICE, "ActiveConnection")?;
    let listed = cache.property::<Vec<Path>>(&MANAGER.into(), NM, "ActiveConnections");
    if *id == "/" || listed.is_some_and(|paths| !paths.contains(id)) {
        return None;
    }
    let props = cache.get(id, ACTIVE)?;
    (prop_cast::<u32>(props, "State") == Some(&2)
        && prop_cast::<bool>(props, "Vpn") != Some(&true)
        && prop_cast::<Vec<Path>>(props, "Devices").is_none_or(|v| v.contains(card)))
    .then_some(id)
}

fn rank(cache: &Objects, card: &Path) -> (bool, bool, bool) {
    let Some(id) = active(cache, card) else {
        return (false, false, false);
    };
    (
        cache.property::<Path>(&MANAGER.into(), NM, "PrimaryConnection") == Some(id),
        ["Default", "Default6"]
            .iter()
            .any(|key| cache.property::<bool>(id, ACTIVE, key) == Some(&true)),
        true,
    )
}

pub(super) fn best<'a>(
    cache: &'a Objects,
    devices: impl Iterator<Item = &'a Path>,
) -> Option<&'a Path> {
    devices.max_by_key(|path| {
        (
            cache.property(path, DEVICE, "State") == Some(&100u32),
            rank(cache, path),
        )
    })
}

fn ethernet(cache: &Objects, path: &Path) -> bool {
    // NM_DEVICE_CAP_IS_SOFTWARE excludes virtual Ethernet interfaces.
    cache.property::<u32>(path, DEVICE, "DeviceType") == Some(&1)
        && cache.property::<u32>(path, DEVICE, "State") == Some(&100)
        && cache.property::<bool>(path, DEVICE, "Real") != Some(&false)
        && cache.property::<bool>(path, WIRED, "Carrier") != Some(&false)
        && !cache
            .property::<u32>(path, DEVICE, "Capabilities")
            .is_some_and(|c| c & 4 != 0)
        && cache
            .property::<Path>(path, DEVICE, "ActiveConnection")
            .is_none_or(|_| {
                active(cache, path).is_some_and(|id| {
                    cache
                        .property::<String>(id, ACTIVE, "Type")
                        .is_none_or(|kind| kind == ETHERNET)
                })
            })
}

pub(super) fn project(
    cache: &Objects,
    wifi: Option<&Path>,
    snapshot: &mut NetworkSnapshot,
    panel: bool,
) -> Option<Path> {
    let wired = best(
        cache,
        cache
            .iter(DEVICE)
            .map(|(path, _)| path)
            .filter(|p| ethernet(cache, p)),
    );
    snapshot.wired = wired.is_some();
    let manager = Path::from(MANAGER);
    let state = cache.property::<u32>(&manager, NM, "State").copied();
    snapshot.connectivity = match cache.property::<u32>(&manager, NM, "Connectivity") {
        Some(2) => Connectivity::Portal,
        Some(3) => Connectivity::Limited,
        Some(4) => Connectivity::Full,
        Some(1) => Connectivity::None,
        None if state == Some(70) => Connectivity::Full,
        None if matches!(state, Some(50 | 60)) => Connectivity::Limited,
        _ => Connectivity::Unknown,
    };
    snapshot.online = snapshot.connectivity == Connectivity::Full;
    let primary = match (wired, wifi) {
        (Some(w), Some(r)) if rank(cache, w) > rank(cache, r) => Some((w, LinkType::Ethernet)),
        (_, Some(r)) => Some((r, LinkType::Wifi)),
        (Some(w), None) => Some((w, LinkType::Ethernet)),
        _ => None,
    };
    let Some((card, kind)) = primary else {
        snapshot.primary = match state {
            Some(10 | 20) => LinkType::Offline,
            Some(50 | 60 | 70) => LinkType::Other,
            _ => LinkType::Unknown,
        };
        return None;
    };
    snapshot.primary = kind;
    if panel {
        let (iface, attr, divisor) = if kind == LinkType::Ethernet {
            (WIRED, "Speed", 1)
        } else {
            (WIRELESS, "Bitrate", 1000)
        };
        snapshot.link = Some(LinkInfo {
            name: active(cache, card)
                .filter(|id| {
                    cache
                        .property::<String>(id, ACTIVE, "Type")
                        .is_none_or(|kind| matches!(kind.as_str(), ETHERNET | profiles::WIFI))
                })
                .and_then(|id| cache.property::<String>(id, ACTIVE, "Id"))
                .map(|v| label(v))
                .unwrap_or_default(),
            interface: cache
                .property::<String>(card, DEVICE, "Interface")
                .map(|v| label(v))
                .unwrap_or_default(),
            mbps: cache
                .property::<u32>(card, iface, attr)
                .map(|speed| speed / divisor)
                .filter(|speed| *speed > 0),
        });
    }
    Some(card.clone())
}
