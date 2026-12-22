//! BlueZ only receives user-initiated writes. The optional local agent is
//! scoped to one explicit pairing or connection. Trust needs separate confirmation.
use super::{
    Bus, Publisher, Request, Result, Service, Settings, Signals,
    agent::{Action, Guard},
    bus::{PROPS, failure, method_call},
    radio::{Call, Objects, Path, View, deadline},
};
use crate::{
    backend::{BluetoothSnapshot, Command, Device, DeviceKind, Feedback, Status, label},
    config::Module,
};
use bond::{Bond, Change, Edit};
use dbus::arg::{PropMap, Variant, prop_cast};
use std::{collections::HashSet, time::Duration};
use tokio::time::{Instant, sleep};

mod bond;
#[cfg(test)]
mod tests;

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const DISCOVERY: Duration = Duration::from_secs(12);
// After a positive Connect reply and a paired link, give discovery a
// bounded foreground wait. Late property signals still update the row.
const RESOLUTION_GRACE: Duration = Duration::from_secs(5);

fn keep(interface: &str, key: &str) -> bool {
    match interface {
        ADAPTER => matches!(key, "Powered" | "Address"),
        DEVICE => matches!(
            key,
            "Adapter"
                | "Address"
                | "AddressType"
                | "Alias"
                | "Name"
                | "Icon"
                | "Class"
                | "Paired"
                | "Trusted"
                | "Connected"
                | "ServicesResolved"
        ),
        BATTERY => key == "Percentage",
        _ => false,
    }
}

// Connected can be a temporary ACL link opened by Pair, before the
// user has approved anything. Missing or invalid service state is not success.
fn services_ready(props: &PropMap) -> bool {
    prop_cast(props, "ServicesResolved") == Some(&true)
}

fn device_kind(props: &PropMap) -> DeviceKind {
    let icon = prop_cast::<String>(props, "Icon").map(String::as_str);
    let class = prop_cast::<u32>(props, "Class").copied().unwrap_or(0);
    match icon {
        Some("audio-headset" | "audio-headphones") => DeviceKind::Headphones,
        Some("audio-speakers" | "audio-speaker") => DeviceKind::Speaker,
        Some("input-keyboard") => DeviceKind::Keyboard,
        Some("phone") => DeviceKind::Phone,
        _ => match class & 0x1f00 {
            0x0200 => DeviceKind::Phone,
            0x0400 if matches!(class & 0xfc, 0x04 | 0x08 | 0x18) => DeviceKind::Headphones,
            0x0400 if class & 0xfc == 0x14 => DeviceKind::Speaker,
            0x0500 if class & 0x40 != 0 => DeviceKind::Keyboard,
            _ => DeviceKind::Other,
        },
    }
}

fn device_name(props: &PropMap) -> String {
    // BlueZ falls back to an address for unnamed peers. Avoid presenting
    // this identifier as a name, including its dash-separated variant.
    ["Alias", "Name"]
        .into_iter()
        .filter_map(|key| prop_cast::<String>(props, key))
        .map(|name| label(name.trim()))
        .find(|name| {
            !name.is_empty()
                && !(name.len() == 17
                    && name.bytes().enumerate().all(|(i, c)| {
                        if i % 3 == 2 {
                            matches!(c, b':' | b'-')
                        } else {
                            c.is_ascii_hexdigit()
                        }
                    }))
        })
        .unwrap_or_else(|| "未命名设备".into())
}

#[derive(Default, PartialEq)]
struct Targets {
    adapter: Option<Path>,
    powered: bool,
    native_agent: bool,
    devices: Vec<Target>,
}

#[derive(PartialEq)]
struct Target {
    path: Path,
    paired: bool,
    linked: bool,
    // A change of bond identity invalidates even an identically named row.
    identity: Option<Bond>,
    trusted: Option<bool>,
}

fn snapshot(
    cache: &Objects,
    previous: &Targets,
    settings: Settings,
    unconfirmed: &HashSet<Path>,
) -> (Targets, BluetoothSnapshot) {
    // The UI has one adapter switch. Prefer a powered controller on initial
    // discovery, then keep controlling that same adapter until unplugged.
    let selected = previous
        .adapter
        .as_ref()
        .and_then(|path| Some((path, cache.get(path, ADAPTER)?)))
        .or_else(|| {
            cache
                .iter(ADAPTER)
                .min_by_key(|(_, p)| prop_cast(p, "Powered") != Some(&true))
        });
    let Some((adapter, controller)) = selected else {
        return Default::default();
    };
    let powered = prop_cast(controller, "Powered") == Some(&true);
    let mut devices = Vec::new();
    for (path, props) in cache.iter(DEVICE) {
        if prop_cast(props, "Adapter") != Some(adapter) {
            continue;
        }
        let paired = prop_cast(props, "Paired") == Some(&true);
        let linked = powered && prop_cast(props, "Connected") == Some(&true);
        if !paired && !linked && !settings.panel {
            continue;
        }
        let battery = cache
            .property::<u8>(path, BATTERY, "Percentage")
            .copied()
            .filter(|value| *value <= 100);
        devices.push((
            Target {
                path: path.clone(),
                paired,
                linked,
                identity: Bond::identity(adapter, controller, path, props),
                trusted: prop_cast(props, "Trusted").copied(),
            },
            Device {
                name: device_name(props),
                kind: device_kind(props),
                battery,
                paired,
                trusted: prop_cast(props, "Trusted") == Some(&true),
                connected: linked && paired && services_ready(props) && !unconfirmed.contains(path),
            },
        ));
    }
    devices.sort_by(|(_, a), (_, b)| {
        (!a.connected, !a.paired, &a.name).cmp(&(!b.connected, !b.paired, &b.name))
    });
    let (ids, devices): (Vec<_>, Vec<_>) = devices.into_iter().take(128).unzip();
    let mut details = crate::backend::BluetoothDetails::default();
    for (i, target) in ids.iter().enumerate() {
        if target.linked && !devices[i].connected {
            details.link_only.push(i);
        }
        if target.identity.is_none() {
            continue;
        }
        if !target.paired {
            details.can_pair_and_connect.push(i);
            continue;
        }
        if target.trusted.is_some() {
            details.can_set_trust.push(i);
        }
        if !target.linked {
            details.can_remove.push(i);
        }
    }
    (
        Targets {
            adapter: Some(adapter.clone()),
            powered,
            native_agent: settings.native_agent,
            devices: ids,
        },
        BluetoothSnapshot {
            details,
            bluetooth_on: powered,
            devices,
        },
    )
}

/// Discovery sessions belong to the D-Bus connection, which outlives this
/// adapter. Release only our own session, even if the supervisor drops run().
struct Discovery<'a> {
    bus: &'a Bus,
    owner: &'a str,
    path: &'a str,
    armed: bool,
}

impl Drop for Discovery<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.bus
                .send_no_reply(self.owner, self.path, ADAPTER, "StopDiscovery");
        }
    }
}

async fn discover(bus: &Bus, owner: &str, path: &str) -> Result<()> {
    let mut session = Discovery {
        bus,
        owner,
        path,
        armed: true,
    };
    if let Err(error) = bus
        .call::<()>(owner, path, ADAPTER, "StartDiscovery", ())
        .await
    {
        // A timed out request may still have been accepted by BlueZ.
        session.armed = error == Feedback::Timeout;
        return Err(error);
    }
    sleep(DISCOVERY).await;
    bus.call::<()>(owner, path, ADAPTER, "StopDiscovery", ())
        .await?;
    session.armed = false;
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Goal {
    Discovery,
    Power(bool),
    Connection(bool),
    Pair,
    VerifyPair(Bond),
    Edit(Edit),
}

impl Goal {
    fn feedback(self) -> Feedback {
        match self {
            Self::Discovery => Feedback::Scanning,
            Self::Power(_) | Self::Edit(_) => Feedback::Applying,
            Self::Connection(true) | Self::VerifyPair(_) => Feedback::Connecting,
            Self::Pair => Feedback::Pairing,
            Self::Connection(false) => Feedback::Disconnecting,
        }
    }

    fn timeout(self) -> Duration {
        Duration::from_secs(match self {
            Self::Pair => 90,
            Self::Power(_) | Self::VerifyPair(_) => 8,
            Self::Edit(_) => 12,
            Self::Discovery | Self::Connection(_) => 25,
        })
    }

    async fn execute(
        self,
        bus: &Bus,
        owner: &str,
        path: Path,
        adapter: Path,
        tx: &Publisher<BluetoothSnapshot>,
    ) -> Result<()> {
        let method = match self {
            Self::Discovery => return discover(bus, owner, &path).await,
            Self::Power(on) => {
                return bus
                    .call(
                        owner,
                        &path,
                        PROPS,
                        "Set",
                        (ADAPTER, "Powered", Variant(on)),
                    )
                    .await;
            }
            Self::Connection(true) => "Connect",
            Self::Connection(false) => "Disconnect",
            Self::Pair => "Pair",
            Self::VerifyPair(peer) => return peer.verify_paired(bus, owner, adapter, path).await,
            Self::Edit(edit) => return edit.execute(bus, owner, adapter, path, tx).await,
        };
        let message = method_call(owner, &path, DEVICE, method, ()).map_err(|e| failure(&e))?;
        match bus.request(message, self.timeout()).await {
            // Pair may already have established the profiles. This reply
            // alone is insufficient: observed() still checks the properties.
            Err(e)
                if self == Self::Connection(true)
                    && e.name() == Some("org.bluez.Error.AlreadyConnected") =>
            {
                Ok(())
            }
            Err(e) => Err(match (self, e.name()) {
                (Self::Pair, Some("org.bluez.Error.AuthenticationRejected")) => {
                    Feedback::PairingRejected
                }
                (
                    Self::Pair,
                    Some(
                        "org.bluez.Error.AuthenticationFailed"
                        | "org.bluez.Error.ConnectionAttemptFailed"
                        | "org.bluez.Error.Failed",
                    ),
                ) => Feedback::PairingFailed,
                (
                    Self::Connection(true),
                    Some(
                        "org.bluez.Error.Failed"
                        | "org.bluez.Error.NotAvailable"
                        | "org.bluez.Error.ConnectionAttemptFailed",
                    ),
                ) => Feedback::ServiceConnectionFailed,
                _ => failure(&e),
            }),
            Ok(()) => Ok(()),
        }
    }
}

struct Operation {
    goal: Goal,
    path: Path,
    adapter: Path,
    due: Instant,
    resolution_due: Option<Instant>,
    revision: u64,
    // Keep the selected identity through both phases. Never resolve a
    // second request from a possibly reordered list index.
    identity: Option<Bond>,
    connect_after_pair: bool,
}

impl Operation {
    fn new(
        view: &View<BluetoothSnapshot, Targets>,
        settings: Settings,
        request: Request,
    ) -> Result<Self> {
        if settings.read_only {
            return Err(Feedback::Denied);
        }
        if request.revision != view.revision {
            return Err(Feedback::Stale);
        }
        let ids = &view.targets;
        let adapter = ids.adapter.clone().ok_or(Feedback::Stale)?;
        let mut path = adapter.clone();
        let mut identity = None;
        let connect_after_pair = matches!(request.command, Command::PairAndConnect(_));
        let goal = match request.command {
            Command::Bluetooth => Goal::Power(!ids.powered),
            Command::Scan(Module::Bluetooth) if settings.panel && ids.powered => Goal::Discovery,
            Command::SetDeviceConnected(i, _)
            | Command::Pair(i)
            | Command::PairAndConnect(i)
            | Command::Trust(i)
            | Command::Remove(i)
                if ids.powered =>
            {
                let target = ids.devices.get(i).ok_or(Feedback::Stale)?;
                path = target.path.clone();
                match request.command {
                    Command::SetDeviceConnected(_, true)
                        if settings.panel && target.paired && !view.data.devices[i].connected =>
                    {
                        identity = target.identity;
                        Goal::Connection(true)
                    }
                    Command::SetDeviceConnected(_, false)
                        if settings.panel && target.paired && target.linked =>
                    {
                        Goal::Connection(false)
                    }
                    Command::Remove(_) if settings.panel && target.paired && !target.linked => {
                        Goal::Edit(Edit::new(
                            target.identity.ok_or(Feedback::Stale)?,
                            Change::Remove,
                        ))
                    }
                    Command::Trust(_) if settings.panel && target.paired => {
                        let desired = !target.trusted.ok_or(Feedback::Stale)?;
                        Goal::Edit(Edit::new(
                            target.identity.ok_or(Feedback::Stale)?,
                            Change::SetTrust(desired),
                        ))
                    }
                    Command::Pair(_) | Command::PairAndConnect(_)
                        if !target.paired
                            && settings.panel
                            && (settings.native_agent || settings.external_agents) =>
                    {
                        identity = target.identity;
                        if connect_after_pair && identity.is_none() {
                            return Err(Feedback::Stale);
                        }
                        Goal::Pair
                    }
                    Command::Pair(_) | Command::PairAndConnect(_)
                        if !settings.native_agent && !settings.external_agents =>
                    {
                        return Err(Feedback::AgentRequired);
                    }
                    _ => return Err(Feedback::Stale),
                }
            }
            _ => return Err(Feedback::Stale),
        };
        Ok(Self {
            goal,
            path,
            adapter,
            due: Instant::now() + goal.timeout(),
            resolution_due: None,
            revision: request.revision,
            identity,
            connect_after_pair,
        })
    }

    fn cancelled(&self, settings: Settings, action: &Action<'_, ()>) -> bool {
        if self.goal == Goal::Discovery {
            return !settings.panel;
        }
        if self.goal == Goal::Pair || self.connect_after_pair || action.native() {
            return !settings.panel
                || settings.read_only
                || action.native() != settings.native_agent
                || action.expired();
        }
        false
    }

    fn next_goal(&self) -> Option<Goal> {
        match self.goal {
            Goal::Pair if self.connect_after_pair => self.identity.map(Goal::VerifyPair),
            Goal::VerifyPair(_) => Some(Goal::Connection(true)),
            _ => None,
        }
    }

    fn deadline(&self) -> Instant {
        self.resolution_due.unwrap_or(self.due)
    }

    fn expire(&self, unconfirmed: &mut HashSet<Path>) -> Feedback {
        if self.resolution_due.is_some() {
            // The user request was acknowledged. Keep showing link_only
            // until discovery actually completes, without another Connect.
            unconfirmed.remove(&self.path);
            Feedback::Idle
        } else {
            Feedback::Timeout
        }
    }

    // Method completion acknowledges a request. Only a property change
    // confirms the new state, and it may precede the method's reply.
    fn observed(&mut self, cache: &Objects, pending: bool, started: bool) -> Option<Feedback> {
        if matches!(self.goal, Goal::Pair | Goal::Connection(true)) {
            let adapter = cache.property::<Path>(&self.path, DEVICE, "Adapter");
            if adapter != Some(&self.adapter)
                || cache.property(&self.adapter, ADAPTER, "Powered") != Some(&true)
            {
                return Some(Feedback::Stale);
            }
        }
        if let Some(expected) = self.identity {
            let current = cache.get(&self.adapter, ADAPTER).and_then(|controller| {
                Bond::identity(
                    &self.adapter,
                    controller,
                    &self.path,
                    cache.get(&self.path, DEVICE)?,
                )
            });
            if !current.is_some_and(|peer| expected.same_peer(peer)) {
                return Some(Feedback::Stale);
            }
        }
        if matches!(self.goal, Goal::Connection(true) | Goal::VerifyPair(_))
            && cache.property(&self.path, DEVICE, "Paired") != Some(&true)
        {
            return Some(Feedback::Stale);
        }
        if self.goal == Goal::Connection(true) {
            if !cache.get(&self.path, DEVICE).is_some_and(services_ready) {
                if started
                    && !pending
                    && cache.property(&self.path, DEVICE, "Connected") == Some(&true)
                {
                    // Unrelated signals must not keep extending this wait.
                    self.resolution_due
                        .get_or_insert_with(|| self.due.min(Instant::now() + RESOLUTION_GRACE));
                } else {
                    self.resolution_due = None;
                }
                return None;
            }
            self.resolution_due = None;
        }
        let (interface, key, expected) = match self.goal {
            Goal::Discovery => (ADAPTER, "Powered", true),
            Goal::Power(on) => (ADAPTER, "Powered", on),
            Goal::Connection(on) => (DEVICE, "Connected", on),
            Goal::Pair | Goal::VerifyPair(_) => (DEVICE, "Paired", true),
            Goal::Edit(ref mut edit) => {
                return edit.observed(cache, &self.adapter, &self.path, pending, started);
            }
        };
        let Some(value) = cache.property::<bool>(&self.path, interface, key) else {
            return Some(Feedback::Stale);
        };
        if self.goal == Goal::Discovery && !value {
            Some(Feedback::Cancelled)
        } else {
            (!pending && *value == expected).then_some(Feedback::Success)
        }
    }

    fn action<'a>(
        &self,
        bus: &'a Bus,
        owner: &'a str,
        cache: &Objects,
        settings: Settings,
        tx: &'a Publisher<BluetoothSnapshot>,
    ) -> Result<Action<'a, ()>> {
        let mut register: Option<Call<'a, Guard>> = None;
        if settings.native_agent && matches!(self.goal, Goal::Pair | Goal::Connection(true)) {
            let peer = cache.get(&self.path, DEVICE).ok_or(Feedback::Stale)?;
            let services_only = self.goal == Goal::Connection(true);
            // A trusted reconnect needs no agent. For an untrusted bond,
            // BlueZ can still request explicit per-service authorization.
            if !services_only || prop_cast(peer, "Trusted") == Some(&false) {
                register = Some(Box::pin(Guard::bluetooth(
                    bus,
                    owner,
                    self.path.to_string(),
                    device_name(peer),
                    services_only,
                )));
            }
        }
        Ok(Action::new(
            bus,
            Box::pin(
                self.goal
                    .execute(bus, owner, self.path.clone(), self.adapter.clone(), tx),
            ),
            register,
        ))
    }
}

// CancelPairing and Disconnect apply to the whole device. BlueZ does not
// expose an operation token proving a pending request is ours. Stop waiting,
// reject our outstanding challenge, and unregister without risking another
// client's bond or link. Explicit disconnect remains a separate user action.
fn abort(op: &mut Option<Operation>, action: &mut Action<'_, ()>) {
    *action = Action::default();
    *op = None;
}

pub(super) async fn run(
    service: &mut Service<BluetoothSnapshot>,
    bus: &Bus,
    owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let mut settings = *service.settings.borrow_and_update();
    let mut cache = Objects::load(bus, owner, "/", keep).await?;
    let mut view = View::new();
    let mut feedback = Feedback::Idle;
    let mut op: Option<Operation> = None;
    let mut action = Action::default();
    // Pair creates a transport even if authentication or Connect later
    // fails. Until the transport goes away, only an acknowledged Connect
    // can promote that link to a completed user-requested connection.
    let mut unconfirmed = HashSet::<Path>::new();
    let mut dirty = true;
    loop {
        if dirty {
            unconfirmed.retain(|path| cache.property(path, DEVICE, "Connected") == Some(&true));
            if let Some(p) = &op
                && matches!(
                    p.goal,
                    Goal::Pair | Goal::VerifyPair(_) | Goal::Connection(true)
                )
                && cache.property(&p.path, DEVICE, "Connected") == Some(&true)
            {
                unconfirmed.insert(p.path.clone());
            }
        }
        if let Some(done) = op.as_mut().and_then(|p| {
            if p.cancelled(settings, &action) {
                Some(Feedback::Cancelled)
            } else if !action.started()
                && p.goal == Goal::Pair
                && cache.property(&p.path, DEVICE, "Paired") != Some(&false)
            {
                Some(Feedback::Stale)
            } else {
                p.observed(&cache, action.pending(), action.started())
            }
        }) {
            if done == Feedback::Success
                && let Some(p) = &mut op
                && let Some(next) = p.next_goal()
            {
                // Return to the biased select after Pair and again after
                // the fresh identity check. A pending cancellation, device
                // change or closed panel can still prevent Connect.
                p.goal = next;
                feedback = p.goal.feedback();
                p.due = Instant::now() + p.goal.timeout();
                action.follow_up(Box::pin(p.goal.execute(
                    bus,
                    owner,
                    p.path.clone(),
                    p.adapter.clone(),
                    &service.tx,
                )));
            } else {
                if done == Feedback::Success
                    && let Some(p) = &op
                    && p.goal == Goal::Connection(true)
                {
                    unconfirmed.remove(&p.path);
                }
                feedback = done;
                abort(&mut op, &mut action);
            }
        }
        if dirty {
            let (targets, data) = snapshot(&cache, &view.targets, settings, &unconfirmed);
            let status = if targets.adapter.is_some() {
                Status::Ready
            } else {
                Status::Unsupported
            };
            if view.update(targets, data, status, feedback) {
                service
                    .tx
                    .publish(view.revision, status, view.data.clone(), feedback);
            }
        }
        dirty = true;
        // A fresh read can race hotplug, a reordered list, or a closing
        // panel. Re-enter the biased select before polling the write.
        if let Some(p) = &op
            && let Goal::Edit(edit) = p.goal
            && edit.before_write(action.started())
            && (!settings.panel || settings.read_only || p.revision != view.revision)
        {
            abort(&mut op, &mut action);
            feedback = if settings.panel {
                Feedback::Stale
            } else {
                Feedback::Cancelled
            };
            continue;
        }
        tokio::select! {
            // Process queued cancellation and hotplug before dispatch.
            biased;
            _ = deadline(op.as_ref().map(Operation::deadline)) => {
                let p = op.as_ref().expect("only an active operation has a deadline");
                feedback = if p.cancelled(settings, &action) {
                    Feedback::Cancelled
                } else {
                    p.expire(&mut unconfirmed)
                };
                abort(&mut op, &mut action);
            }
            changed = service.settings.changed() => {
                if changed.is_err() {
                    return Ok(());
                }
                let next = *service.settings.borrow_and_update();
                if next.resume != settings.resume {
                    abort(&mut op, &mut action);
                    feedback = Feedback::Idle;
                    view = View::new();
                    unconfirmed.clear();
                    cache = Objects::load(bus, owner, "/", keep).await?;
                }
                settings = next;
                if !settings.panel && op.is_none() {
                    feedback = Feedback::Idle;
                }
            }
            event = signals.recv() => {
                dirty = cache.update(bus, owner, &event?).await?;
            }
            request = service.commands.recv() => {
                let Some(request) = request else { return Ok(()) };
                if let Some(p) = &op {
                    if request.command == Command::Cancel(Module::Bluetooth)
                        && (request.revision == p.revision || request.revision == view.revision)
                    {
                        abort(&mut op, &mut action);
                        feedback = Feedback::Cancelled;
                    }
                } else if request.command != Command::Cancel(Module::Bluetooth) {
                    match Operation::new(&view, settings, request).and_then(|next| {
                        let call = next.action(bus, owner, &cache, settings, &service.tx)?;
                        Ok((next, call))
                    }) {
                        Ok((next, call)) => {
                            feedback = next.goal.feedback();
                            action = call;
                            op = Some(next);
                        }
                        Err(error) => feedback = error,
                    }
                }
            }
            result = action.progress() => {
                match result {
                    Err(error) => {
                        abort(&mut op, &mut action);
                        feedback = error;
                    }
                    Ok(Some(())) => {
                        if let Some(p) = &mut op
                            && let Goal::Edit(edit) = &mut p.goal
                            && edit.checked()
                        {
                            action = p.action(bus, owner, &cache, settings, &service.tx)?;
                        }
                    }
                    Ok(None) => {}
                }
            }
        }
    }
}
