//! NetworkManager. The bar observes connection state and the current AP.
//! Detailed profile matching is scoped to an open view and never scans.
mod edit;
mod ip;
mod profiles;
#[cfg(test)]
mod tests;
mod uplink;
mod wire;

use super::{
    Bus, Request, Result, Service, Settings, Signals,
    agent::{Action, Guard},
    bus::PROPS,
    radio::{Call, Interfaces, Objects, Path, View, deadline, reply},
};
use crate::{
    backend::{Command, Feedback, Network, NetworkDetails, NetworkSnapshot, Status, label},
    config::Module,
};
use dbus::arg::{PropMap, Variant, prop_cast};
use profiles::{Auth, Profiles, SETTINGS};
use std::{cell::Cell, collections::BTreeMap, rc::Rc, time::Duration};
use tokio::time::{Instant, timeout};

const ROOT: &str = "/org/freedesktop";
const MANAGER: &str = "/org/freedesktop/NetworkManager";
const NM: &str = "org.freedesktop.NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const AP: &str = "org.freedesktop.NetworkManager.AccessPoint";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";

fn keep(interface: &str, key: &str) -> bool {
    match interface {
        NM => matches!(
            key,
            "State"
                | "NetworkingEnabled"
                | "WirelessEnabled"
                | "WirelessHardwareEnabled"
                | "PrimaryConnection"
                | "Connectivity"
                | "ActiveConnections"
        ),
        DEVICE => matches!(
            key,
            "DeviceType"
                | "Interface"
                | "Capabilities"
                | "State"
                | "StateReason"
                | "Real"
                | "Managed"
                | "ActiveConnection"
                | "AvailableConnections"
                | "Ip4Config"
                | "Ip6Config"
        ),
        uplink::WIRED => matches!(key, "Carrier" | "Speed"),
        WIRELESS => matches!(
            key,
            "Bitrate" | "ActiveAccessPoint" | "AccessPoints" | "LastScan"
        ),
        AP => matches!(
            key,
            "Ssid" | "Strength" | "Flags" | "WpaFlags" | "RsnFlags" | "Mode"
        ),
        ACTIVE => matches!(
            key,
            "State"
                | "Id"
                | "Default"
                | "Default6"
                | "Vpn"
                | "Type"
                | "Uuid"
                | "Connection"
                | "Devices"
                | "Ip4Config"
                | "Ip6Config"
        ),
        SETTINGS => matches!(key, "VersionId" | "Flags" | "Unsaved"),
        _ => false,
    }
}

fn wifi_device(cache: &Objects) -> Option<&Path> {
    uplink::best(
        cache,
        cache
            .iter(WIRELESS)
            .filter(|(path, _)| {
                cache.property(path, DEVICE, "Real") != Some(&false)
                    && cache.property(path, DEVICE, "Managed") != Some(&false)
            })
            .map(|(path, _)| path),
    )
}

#[derive(Clone, PartialEq)]
struct Target {
    ap: Path,
    ssid: Vec<u8>,
    auth: Auth,
    profile: Option<Path>,
    ambiguous: bool,
    edit: Option<Box<edit::Edit>>,
}

#[derive(Default, PartialEq)]
struct Targets {
    device: Option<Path>,
    uplink: Option<Path>,
    powered: bool,
    blocked: bool,
    current: Option<Path>,
    link: Option<Link>,
    rows: Vec<Target>,
}

// A connection path belongs to one unique NM owner. Checking the link again
// just before deactivation protects against path reuse and a switch to a
// different AP. Never send the adapter-wide Device.Disconnect method.
#[derive(Clone, PartialEq)]
struct Link {
    path: Path,
    profile: Path,
    uuid: String,
}

fn active_wifi(cache: &Objects, device: &Path) -> Option<Link> {
    let path = cache.property::<Path>(device, DEVICE, "ActiveConnection")?;
    if *path == "/"
        || !cache
            .property::<Vec<Path>>(&MANAGER.into(), NM, "ActiveConnections")?
            .contains(path)
    {
        return None;
    }
    let active = cache.get(path, ACTIVE)?;
    let uuid = prop_cast::<String>(active, "Uuid")?;
    let profile = prop_cast::<Path>(active, "Connection")?;
    (edit::uuid_valid(uuid)
        && *profile != "/"
        && prop_cast::<String>(active, "Type")? == profiles::WIFI
        && prop_cast::<bool>(active, "Vpn") != Some(&true)
        && prop_cast::<u32>(active, "State")? == &2
        && prop_cast::<Vec<Path>>(active, "Devices")?.as_slice() == std::slice::from_ref(device))
    .then(|| Link {
        path: path.clone(),
        profile: profile.clone(),
        uuid: uuid.clone(),
    })
}

fn overview(cache: &Objects, panel: bool) -> Result<(Targets, NetworkSnapshot)> {
    let manager = cache.get(&MANAGER.into(), NM).ok_or(Feedback::Stale)?;
    let device = wifi_device(cache);
    let blocked = prop_cast(manager, "WirelessHardwareEnabled") == Some(&false)
        || prop_cast(manager, "NetworkingEnabled") == Some(&false);
    let powered =
        device.is_some() && !blocked && prop_cast(manager, "WirelessEnabled") == Some(&true);
    let connected =
        device.filter(|path| powered && cache.property(path, DEVICE, "State") == Some(&100u32));
    let current = connected
        .and_then(|path| cache.property::<Path>(path, WIRELESS, "ActiveAccessPoint"))
        .filter(|path| **path != "/")
        .cloned();
    let local = device.and_then(|path| cache.property::<u32>(path, DEVICE, "State"));
    let mut data = NetworkSnapshot {
        wifi_available: device.is_some(),
        wifi_on: powered,
        connecting: prop_cast::<u32>(manager, "State") == Some(&40)
            || matches!(local, Some(40..=90)),
        ..Default::default()
    };
    let uplink = uplink::project(cache, connected, &mut data, panel);
    for (_, active) in cache.iter(ACTIVE) {
        if prop_cast(active, "State") == Some(&2u32) {
            let kind = prop_cast::<String>(active, "Type").map(String::as_str);
            data.vpn |= prop_cast(active, "Vpn") == Some(&true)
                || matches!(kind, Some("vpn" | "wireguard"));
        }
    }
    Ok((
        Targets {
            device: device.cloned(),
            uplink,
            powered,
            blocked,
            current,
            link: connected.and_then(|card| active_wifi(cache, card)),
            rows: Vec::new(),
        },
        data,
    ))
}

fn available(cache: &Objects, targets: &Targets, panel: bool) -> Vec<Path> {
    if !panel || !targets.powered {
        return Vec::new();
    }
    let paths = targets
        .device
        .as_ref()
        .and_then(|path| cache.property::<Vec<Path>>(path, DEVICE, "AvailableConnections"));
    let mut paths = paths.cloned().unwrap_or_default();
    paths.sort();
    paths.dedup();
    paths.truncate(128);
    paths
}

fn rows(
    cache: &Objects,
    targets: &mut Targets,
    data: &mut NetworkSnapshot,
    profiles: &Profiles,
    panel: bool,
    previous: &[Target],
) {
    let Some(device) = targets.device.as_ref().filter(|_| targets.powered) else {
        return;
    };
    let visible = cache
        .property::<Vec<Path>>(device, WIRELESS, "AccessPoints")
        .filter(|_| panel)
        .into_iter()
        .flatten();
    let mut best = BTreeMap::new();
    for path in visible.chain(targets.current.iter()) {
        let Some(ap) = cache.get(path, AP) else {
            continue;
        };
        let current = targets.current.as_ref() == Some(path);
        if !current && prop_cast::<u32>(ap, "Mode").is_some_and(|mode| *mode != 2) {
            continue;
        }
        let (Some(ssid), Some(auth), Some(&strength)) = (
            prop_cast::<Vec<u8>>(ap, "Ssid"),
            Auth::from_ap(ap),
            prop_cast::<u8>(ap, "Strength"),
        ) else {
            continue;
        };
        if ssid.len() > 32 || (!current && ssid.iter().all(|byte| *byte == 0)) {
            continue;
        }
        // Never use a lossy display label for identity. Keep the active BSSID
        // when a different AP for the same network has a stronger signal.
        let candidate = (current, strength.min(100), path);
        let entry = best.entry((ssid, auth)).or_insert(candidate);
        *entry = candidate.max(*entry);
    }
    let mut rows = Vec::new();
    let mut saved_labels = BTreeMap::<String, usize>::new();
    for ((ssid, auth), (current, signal, path)) in best {
        let selected = profiles.matching(cache, ssid, auth);
        let mut name = label(&String::from_utf8_lossy(ssid));
        if name.is_empty() {
            name = "隐藏网络".into();
        }
        if selected.is_some() {
            *saved_labels.entry(name.clone()).or_default() += 1;
        }
        rows.push((
            current,
            Network {
                name,
                signal,
                secured: auth != Auth::Open,
                saved: selected.is_some(),
                auto_connect: selected.as_ref().is_some_and(|p| p.auto_connect),
            },
            Target {
                ap: path.clone(),
                ssid: ssid.clone(),
                auth,
                profile: selected.as_ref().map(|p| p.profile.clone()),
                ambiguous: selected.as_ref().is_some_and(|p| p.ambiguous),
                edit: selected.and_then(|p| p.edit).map(Box::new),
            },
        ));
    }
    // Freeze relative order during live strength updates. Re-rank on open
    // and on a requested scan, but never move a row just because RSSI drifted.
    let order: BTreeMap<_, _> = previous
        .iter()
        .enumerate()
        .map(|(i, target)| ((&target.ssid, target.auth), i))
        .collect();
    rows.sort_by_cached_key(|(current, network, target)| {
        (
            !current,
            !network.saved,
            order
                .get(&(&target.ssid, target.auth))
                .copied()
                .unwrap_or(usize::MAX),
            std::cmp::Reverse(network.signal),
        )
    });
    for (current, network, mut id) in rows.into_iter().take(128) {
        // Even distinct raw SSIDs can become indistinguishable after UTF-8
        // replacement or truncation. Never pick between those saved rows.
        if network.saved && saved_labels[&network.name] > 1 {
            id.ambiguous = true;
            id.edit = None;
        }
        let index = data.networks.len();
        if current {
            data.connected = Some(index);
            data.network_details.can_disconnect = panel && targets.link.is_some();
        } else if id.ambiguous
            || (id.profile.is_none()
                && (profiles.error.is_some() || id.auth.transient_method().is_err()))
        {
            data.network_details.unavailable.push(index);
        }
        if let Some(edit) = &id.edit {
            data.network_details.editable.push(index);
            if !current && edit.removable {
                data.network_details.removable.push(index);
            }
        }
        data.networks.push(network);
        targets.rows.push(id);
    }
}

enum Goal {
    Power(bool),
    Deactivate {
        path: Path,
        sent: Rc<Cell<bool>>,
    },
    Scan(i64),
    Manage(Rc<Cell<bool>>),
    Activate {
        target: Target,
        uuid: Option<String>,
        previous: Vec<Path>,
        active: Option<Path>,
        seen: bool,
    },
}

struct Operation {
    goal: Goal,
    device: Path,
    revision: u64,
    due: Instant,
}

type Remote<'a> = Call<'a, Option<Path>>;
type Activation<'a> = Action<'a, Option<Path>>;

impl Operation {
    fn start<'a>(
        view: &View<NetworkSnapshot, Targets>,
        cache: &Objects,
        settings: Settings,
        profiles_error: Option<Feedback>,
        request: Request,
        bus: &'a Bus,
        owner: &'a str,
    ) -> Result<(Self, Activation<'a>, Feedback)> {
        if settings.read_only {
            return Err(Feedback::Denied);
        }
        if request.revision != view.revision {
            return Err(Feedback::Stale);
        }
        let ids = &view.targets;
        let device = ids.device.clone().ok_or(Feedback::Stale)?;
        if ids.blocked {
            return Err(Feedback::Denied);
        }
        let remote_device = device.clone();
        let mut register: Option<Call<'a, Guard>> = None;
        let (goal, seconds, feedback, call): (_, _, _, Remote<'a>) = match request.command {
            Command::Wifi => {
                let on = !ids.powered;
                let call = async move {
                    bus.call::<()>(
                        owner,
                        MANAGER,
                        PROPS,
                        "Set",
                        (NM, "WirelessEnabled", Variant(on)),
                    )
                    .await?;
                    Ok(None)
                };
                (Goal::Power(on), 8, Feedback::Applying, Box::pin(call))
            }
            Command::Disconnect if ids.powered && settings.panel => {
                let link = ids.link.clone().ok_or(Feedback::Stale)?;
                let ap = ids.current.clone().ok_or(Feedback::Stale)?;
                if view.data.connected.is_none() || !view.data.network_details.can_disconnect {
                    return Err(Feedback::Stale);
                }
                let sent = Rc::new(Cell::new(false));
                let sent_action = sent.clone();
                let path = link.path.clone();
                let call = async move {
                    let latest = Objects::load(bus, owner, ROOT, keep).await?;
                    let (targets, _) = overview(&latest, false)?;
                    if targets.device.as_ref() != Some(&remote_device)
                        || targets.current.as_ref() != Some(&ap)
                        || targets.link.as_ref() != Some(&link)
                    {
                        return Err(Feedback::Stale);
                    }
                    sent_action.set(true);
                    bus.call::<()>(owner, MANAGER, NM, "DeactivateConnection", (link.path,))
                        .await?;
                    Ok(None)
                };
                (
                    Goal::Deactivate { path, sent },
                    15,
                    Feedback::Disconnecting,
                    Box::pin(call),
                )
            }
            Command::Scan(Module::Network) if ids.powered && settings.panel => {
                let last = cache
                    .property::<i64>(&device, WIRELESS, "LastScan")
                    .copied()
                    .unwrap_or(-1);
                let call = async move {
                    bus.call::<()>(
                        owner,
                        &remote_device,
                        WIRELESS,
                        "RequestScan",
                        (PropMap::new(),),
                    )
                    .await?;
                    Ok(None)
                };
                (Goal::Scan(last), 20, Feedback::Scanning, Box::pin(call))
            }
            Command::AutoConnect(i) | Command::Forget(i) if ids.powered && settings.panel => {
                if let Some(error) = profiles_error {
                    return Err(error);
                }
                let target = ids.rows.get(i).ok_or(Feedback::Stale)?;
                let forget = matches!(request.command, Command::Forget(_));
                if target.ambiguous || (forget && ids.current.as_ref() == Some(&target.ap)) {
                    return Err(Feedback::Stale);
                }
                let change = edit::Change::new(cache, &device, target, forget)?;
                let sent = Rc::new(Cell::new(false));
                let call = Box::pin(change.run(bus, owner, sent.clone()));
                (Goal::Manage(sent), 15, Feedback::Applying, call)
            }
            Command::Connect(i) | Command::ConnectNew(i) if ids.powered && settings.panel => {
                let target = ids.rows.get(i).ok_or(Feedback::Stale)?;
                if target.ambiguous || ids.current.as_ref() == Some(&target.ap) {
                    return Err(Feedback::Stale);
                }
                let ap = target.ap.clone();
                let mut uuid = None;
                let call: Remote<'a> = match (&target.profile, request.command) {
                    (Some(profile), Command::Connect(_)) => {
                        let profile = profile.clone();
                        Box::pin(async move {
                            let (active,): (Path,) = bus
                                .call(
                                    owner,
                                    MANAGER,
                                    NM,
                                    "ActivateConnection",
                                    (profile, remote_device, ap),
                                )
                                .await?;
                            Ok(Some(active))
                        })
                    }
                    (None, Command::ConnectNew(_))
                        if settings.native_agent || settings.external_agents =>
                    {
                        if let Some(error) = profiles_error {
                            return Err(error);
                        }
                        let new = target.auth.transient(target.ssid.clone())?;
                        if settings.native_agent
                            && let Some(sae) = new.sae
                        {
                            let name = view
                                .data
                                .networks
                                .get(i)
                                .ok_or(Feedback::Stale)?
                                .name
                                .clone();
                            register = Some(Box::pin(Guard::network(
                                bus,
                                owner,
                                new.uuid.clone(),
                                target.ssid.clone(),
                                sae,
                                name,
                            )));
                        }
                        uuid = Some(new.uuid);
                        Box::pin(async move {
                            let (_, active, _): (Path, Path, PropMap) = bus
                                .call_timeout(
                                    owner,
                                    MANAGER,
                                    NM,
                                    "AddAndActivateConnection2",
                                    (new.settings, remote_device, ap, new.options),
                                    Duration::from_secs(90),
                                )
                                .await?;
                            Ok(Some(active))
                        })
                    }
                    (None, _) => return Err(profiles_error.unwrap_or(Feedback::AgentRequired)),
                    _ => return Err(Feedback::Stale),
                };
                let mut previous: Vec<Path> =
                    cache.iter(ACTIVE).map(|(path, _)| path.clone()).collect();
                previous.extend(
                    cache
                        .property::<Path>(&device, DEVICE, "ActiveConnection")
                        .cloned(),
                );
                (
                    Goal::Activate {
                        target: target.clone(),
                        uuid,
                        previous,
                        active: None,
                        seen: false,
                    },
                    90,
                    Feedback::Connecting,
                    call,
                )
            }
            _ => return Err(Feedback::Stale),
        };
        let due = Instant::now() + Duration::from_secs(seconds);
        Ok((
            Self {
                goal,
                device,
                revision: request.revision,
                due,
            },
            Action::new(bus, call, register),
            feedback,
        ))
    }

    fn valid(&self, cache: &Objects, targets: &Targets, started: bool) -> bool {
        let Goal::Activate { target, .. } = &self.goal else {
            return true;
        };
        targets.powered
            && targets.device.as_ref() == Some(&self.device)
            && cache
                .property::<Vec<Path>>(&self.device, WIRELESS, "AccessPoints")
                .is_some_and(|aps| aps.contains(&target.ap))
            && cache.property::<Vec<u8>>(&target.ap, AP, "Ssid") == Some(&target.ssid)
            && cache.get(&target.ap, AP).and_then(Auth::from_ap) == Some(target.auth)
            && (started
                || (targets.rows.contains(target) && targets.current.as_ref() != Some(&target.ap)))
    }

    fn observed(&mut self, cache: &Objects, targets: &Targets) -> Option<Feedback> {
        let Some(device) = cache.get(&self.device, DEVICE) else {
            return Some(Feedback::Stale);
        };
        match &mut self.goal {
            Goal::Power(on) => (targets.powered == *on).then_some(Feedback::Success),
            Goal::Manage(_) => Some(Feedback::Success),
            Goal::Deactivate { path, .. } => {
                if targets.device.as_ref() != Some(&self.device) {
                    return Some(Feedback::Stale);
                }
                let active = prop_cast::<Path>(device, "ActiveConnection")?;
                if *active != "/" && active != path {
                    return Some(Feedback::Stale);
                }
                // A successful D-Bus return only acknowledges the request.
                // Wait for both the old link and its device to detach.
                let gone = matches!(cache.property::<u32>(path, ACTIVE, "State"), None | Some(4));
                (gone && *active == "/" && targets.current.is_none()).then_some(Feedback::Success)
            }
            _ if !targets.powered => Some(Feedback::Cancelled),
            Goal::Scan(last) => cache
                .property::<i64>(&self.device, WIRELESS, "LastScan")
                .filter(|now| **now > *last)
                .map(|_| Feedback::Success),
            Goal::Activate {
                active: Some(path),
                uuid,
                target,
                seen,
                ..
            } => {
                if uuid
                    .as_ref()
                    .zip(cache.property::<String>(path, ACTIVE, "Uuid"))
                    .is_some_and(|(a, b)| a != b)
                    || target
                        .profile
                        .as_ref()
                        .zip(cache.property::<Path>(path, ACTIVE, "Connection"))
                        .is_some_and(|(a, b)| a != b)
                {
                    return Some(Feedback::Stale);
                }
                let state = cache.property::<u32>(path, ACTIVE, "State");
                if *seen && state.is_none() {
                    return Some(Feedback::Failed);
                }
                *seen |= state.is_some();
                if state == Some(&2) {
                    return Some(Feedback::Success);
                }
                let failed = prop_cast(device, "State") == Some(&120u32)
                    && prop_cast::<Path>(device, "ActiveConnection") == Some(&*path);
                if matches!(state, Some(3 | 4)) || failed {
                    let reason = device
                        .get("StateReason")
                        .and_then(|v| v.0.as_iter()?.nth(1)?.as_u64());
                    return Some(if reason == Some(7) {
                        Feedback::AgentRequired
                    } else {
                        Feedback::Failed
                    });
                }
                None
            }
            Goal::Activate { .. } => None,
        }
    }

    /// RequestScan has no abort method. For an activation, only deactivate
    /// the specific, newly-created object while it is still activating.
    /// Never disconnect a device, an existing session or an established link.
    async fn cancel(self, bus: &Bus, owner: &str, call: Option<Remote<'_>>) -> Result<()> {
        let Goal::Activate {
            previous,
            active,
            uuid,
            target,
            ..
        } = self.goal
        else {
            return Ok(());
        };
        let active = match (active, call) {
            (Some(path), _) => path,
            (None, Some(call)) => call.await?.ok_or(Feedback::Stale)?,
            _ => return Ok(()),
        };
        if active == "/" || previous.contains(&active) {
            return Ok(());
        }
        let (props,): (PropMap,) = bus.call(owner, &active, PROPS, "GetAll", (ACTIVE,)).await?;
        let ours = match (uuid, target.profile) {
            (Some(uuid), _) => prop_cast::<String>(&props, "Uuid") == Some(&uuid),
            (_, Some(profile)) => prop_cast::<Path>(&props, "Connection") == Some(&profile),
            _ => false,
        };
        if ours
            && prop_cast(&props, "State") == Some(&1u32)
            && prop_cast::<Vec<Path>>(&props, "Devices")
                .is_some_and(|devices| devices.contains(&self.device))
        {
            bus.call::<()>(owner, MANAGER, NM, "DeactivateConnection", (active,))
                .await?;
        }
        Ok(())
    }
}

async fn abort(
    op: &mut Option<Operation>,
    action: &mut Activation<'_>,
    bus: &Bus,
    owner: &str,
) -> Feedback {
    let call = action.abort();
    let Some(p) = op.take() else {
        return Feedback::Cancelled;
    };
    match timeout(Duration::from_secs(3), p.cancel(bus, owner, call)).await {
        Ok(Ok(())) => Feedback::Cancelled,
        Ok(Err(error)) => error,
        Err(_) => Feedback::Timeout,
    }
}

pub(super) async fn run(
    service: &mut Service<NetworkSnapshot>,
    bus: &Bus,
    owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let mut settings = *service.settings.borrow_and_update();
    let mut cache = Objects::load(bus, owner, ROOT, keep).await?;
    let mut view = View::<NetworkSnapshot, Targets>::new();
    let mut paths = Vec::new();
    let mut profiles = Profiles::default();
    let mut loading: Option<Call<'_, Profiles>> = None;
    let mut refresh = false;
    let mut source: Option<ip::Source> = None;
    let mut details = NetworkDetails::default();
    let mut fetching: Option<Call<'_, NetworkDetails>> = None;
    let mut action = Activation::default();
    let mut op: Option<Operation> = None;
    let mut feedback = Feedback::Idle;
    let mut dirty = true;
    loop {
        if dirty {
            let (mut targets, mut data) = overview(&cache, settings.panel)?;
            let next = ip::Source::current(&cache, &targets, settings.panel);
            if source != next {
                source = next;
                details = NetworkDetails::default();
                fetching = if let Some(current) = source.clone() {
                    Some(Box::pin(current.read(bus, owner)))
                } else {
                    None
                };
            }
            data.network_details = details.clone();
            let wanted = available(&cache, &targets, settings.panel);
            if refresh || wanted != paths {
                refresh = false;
                paths = wanted;
                profiles = Profiles::default();
                loading = if paths.is_empty() {
                    None
                } else {
                    let may_edit = !settings.read_only
                        && targets
                            .device
                            .as_ref()
                            .is_some_and(|card| edit::available(&cache, card));
                    Some(Box::pin(Profiles::load(
                        bus,
                        owner,
                        paths.clone(),
                        may_edit,
                    )))
                };
            }
            let reorder = matches!(op.as_ref().map(|p| &p.goal), Some(Goal::Scan(_)))
                || view.targets.device != targets.device;
            rows(
                &cache,
                &mut targets,
                &mut data,
                &profiles,
                settings.panel,
                if reorder { &[] } else { &view.targets.rows },
            );
            if action.expired() {
                feedback = abort(&mut op, &mut action, bus, owner).await;
            } else if (action.native()
                && ((!action.started() && (loading.is_some() || profiles.error.is_some()))
                    || op
                        .as_ref()
                        .is_some_and(|p| !p.valid(&cache, &targets, action.started()))))
                || (matches!(op.as_ref().map(|p| &p.goal), Some(Goal::Deactivate {sent, ..}) if !sent.get())
                    && view.targets != targets)
                || (matches!(op.as_ref().map(|p| &p.goal), Some(Goal::Manage(sent)) if !sent.get())
                    && (loading.is_some() || view.targets != targets))
            {
                abort(&mut op, &mut action, bus, owner).await;
                feedback = Feedback::Stale;
            } else if !action.pending()
                && let Some(done) = op.as_mut().and_then(|p| p.observed(&cache, &targets))
            {
                action = Activation::default();
                op = None;
                feedback = done;
            }
            if view.update(targets, data, Status::Ready, feedback) {
                service
                    .tx
                    .publish(view.revision, Status::Ready, view.data.clone(), feedback);
            }
        }
        dirty = true;
        tokio::select! {
            // Process queued cancellation and identity changes before dispatch.
            biased;
            _ = deadline(op.as_ref().map(|p| p.due)) => {
                abort(&mut op, &mut action, bus, owner).await;
                feedback = Feedback::Timeout;
            }
            changed = service.settings.changed() => {
                if changed.is_err() { return Ok(()) }
                let next = *service.settings.borrow_and_update();
                if next.resume != settings.resume {
                    action = Activation::default();
                    op = None;
                    cache = Objects::load(bus, owner, ROOT, keep).await?;
                    paths.clear();
                    profiles = Profiles::default();
                    loading = None;
                    source = None;
                    fetching = None;
                    details = NetworkDetails::default();
                    view = View::new();
                    feedback = Feedback::Idle;
                }
                refresh |= settings.read_only != next.read_only;
                settings = next;
                if action.expired() || (action.native() && (!settings.native_agent || !settings.panel || settings.read_only))
                    || ((!settings.panel || settings.read_only) && op.as_ref().is_some_and(|p| matches!(p.goal, Goal::Manage(_) | Goal::Deactivate { .. })))
                    || (!settings.panel && op.as_ref().is_some_and(|p| matches!(p.goal, Goal::Scan(_)))) {
                    feedback = abort(&mut op, &mut action, bus, owner).await;
                } else if !settings.panel && op.is_none() {
                    feedback = Feedback::Idle;
                }
            }
            event = signals.recv() => {
                let event = event?;
                let ip_changed = source.as_ref().is_some_and(|s| s.changed(&event));
                if ip_changed {
                    if event.member().as_deref() != Some("InterfacesRemoved") {
                        source = None;
                    }
                    fetching = None;
                    details = NetworkDetails::default();
                }
                refresh = !paths.is_empty() && match (event.interface().as_deref(), event.member().as_deref()) {
                    (Some(NM), Some("CheckPermissions")) => event.path().as_deref() == Some(MANAGER),
                    (Some(SETTINGS), Some("Updated" | "Removed")) => {
                        event.path().is_some_and(|path| paths.contains(&path.into_static()))
                    }
                    (Some(PROPS), Some("PropertiesChanged")) => event.get1::<&str>() == Some(SETTINGS)
                        && event.path().is_some_and(|path| paths.contains(&path.into_static())),
                    (Some(super::bus::OBJECTS), _) => event.get1::<Path>().is_some_and(|p| paths.contains(&p)),
                    _ => false,
                };
                dirty = cache.update(bus, owner, &event).await? || refresh || ip_changed;
            }
            result = reply(&mut fetching) => {
                fetching = None;
                details = result?;
            }
            result = reply(&mut loading) => {
                loading = None;
                profiles = result?;
                if op.is_none() && let Some(error) = profiles.error {
                    feedback = error;
                }
            }
            request = service.commands.recv() => {
                let Some(request) = request else { return Ok(()) };
                if let Some(p) = &op {
                    if request.command == Command::Cancel(Module::Network)
                        && (request.revision == view.revision || request.revision == p.revision)
                    {
                        feedback = abort(&mut op, &mut action, bus, owner).await;
                    }
                } else if request.command != Command::Cancel(Module::Network) {
                    let error = if loading.is_some() { Some(Feedback::Stale) } else { profiles.error };
                    match Operation::start(&view, &cache, settings, error, request, bus, owner) {
                        Ok((next, call, progress)) => {
                            op = Some(next);
                            action = call;
                            feedback = progress;
                        }
                        Err(error) => feedback = error,
                    }
                }
            }
            result = action.progress() => {
                match result {
                    Ok(Some(Some(path))) => {
                        if let Some(Operation { goal: Goal::Activate { active, .. }, .. }) = &mut op {
                            *active = Some(path);
                        }
                    }
                    Ok(Some(None)) if op.as_ref().is_some_and(|p| matches!(p.goal, Goal::Manage(_))) => {
                        refresh = loading.is_none();
                    }
                    Ok(_) => {}
                    Err(error) => {
                        let managing = op.as_ref().is_some_and(|p| matches!(p.goal, Goal::Manage(_)));
                        abort(&mut op, &mut action, bus, owner).await;
                        if managing || error == Feedback::Stale {
                            refresh = true;
                            if error == Feedback::Stale {
                                cache = Objects::load(bus, owner, ROOT, keep).await?;
                            }
                        }
                        feedback = error;
                    }
                }
            }
        }
    }
}
