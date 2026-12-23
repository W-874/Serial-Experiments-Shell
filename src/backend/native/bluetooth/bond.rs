//! Paired-device edits are explicit. Re-read both objects before each write,
//! retaining the unique BlueZ owner and the paths from the confirmed row.
use super::{
    ADAPTER, BluetoothSnapshot, Bus, DEVICE, Feedback, Objects, PROPS, Path, PropMap, Publisher,
    Result, prop_cast,
};
use std::{future::poll_fn, task::Poll};

// These identities stay inside the worker. Do not put them in labels,
// diagnostics or error values. An alias is not a device identifier.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bond {
    adapter: [u8; 6],
    device: [u8; 6],
    random: bool,
    connected: bool,
}

fn address(props: &PropMap) -> Option<[u8; 6]> {
    let text = prop_cast::<String>(props, "Address")?;
    if text.len() != 17 {
        return None;
    }
    let mut bytes = [0; 6];
    let mut parts = text.split(':');
    for byte in &mut bytes {
        let pair = parts.next()?;
        if pair.len() != 2 || !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    (bytes != [0; 6] && bytes != [255; 6]).then_some(bytes)
}

fn powered(controller: &PropMap) -> Option<[u8; 6]> {
    if prop_cast(controller, "Powered") != Some(&true) {
        return None;
    }
    address(controller)
}

impl Bond {
    pub fn paired(
        adapter: &Path,
        controller: &PropMap,
        path: &Path,
        peer: &PropMap,
    ) -> Option<Self> {
        if prop_cast(peer, "Paired") != Some(&true) {
            return None;
        }
        Self::identity(adapter, controller, path, peer)
    }

    // A transient connection during Pair does not change the identity.
    pub(super) fn same_peer(self, other: Self) -> bool {
        self.adapter == other.adapter && self.device == other.device && self.random == other.random
    }

    // A second write after Pair must be bound to the same controller and
    // now-paired peer even if a replacement signal has not arrived yet.
    pub(super) async fn verify_paired(
        self,
        bus: &Bus,
        owner: &str,
        adapter: Path,
        path: Path,
    ) -> Result<()> {
        let (controller, peer) = self.read(bus, owner, &adapter, &path).await?;
        let current = Self::paired(&adapter, &controller, &path, &peer).ok_or(Feedback::Stale)?;
        self.same_peer(current).then_some(()).ok_or(Feedback::Stale)
    }

    async fn read(
        self,
        bus: &Bus,
        owner: &str,
        adapter: &Path,
        path: &Path,
    ) -> Result<(PropMap, PropMap)> {
        let (controller,): (PropMap,) = bus
            .call(owner, adapter, PROPS, "GetAll", (ADAPTER,))
            .await?;
        if powered(&controller) != Some(self.adapter) {
            return Err(Feedback::Stale);
        }
        let (peer,): (PropMap,) = bus.call(owner, path, PROPS, "GetAll", (DEVICE,)).await?;
        Ok((controller, peer))
    }

    pub(super) fn identity(
        adapter: &Path,
        controller: &PropMap,
        path: &Path,
        peer: &PropMap,
    ) -> Option<Self> {
        // Missing or mistyped properties must not imply a safe disconnect.
        if !adapter.starts_with("/org/bluez/")
            || path.rsplit_once('/')?.0 != &**adapter
            || prop_cast(peer, "Adapter") != Some(adapter)
        {
            return None;
        }
        let random = match prop_cast::<String>(peer, "AddressType")?.as_str() {
            "public" => false,
            "random" => true,
            _ => return None,
        };
        let adapter = powered(controller)?;
        let device = address(peer)?;
        (device != adapter).then_some(Self {
            adapter,
            device,
            random,
            connected: *prop_cast(peer, "Connected")?,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Check,
    Write,
    Removed,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Change {
    Remove,
    SetTrust(bool),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Edit {
    bond: Bond,
    change: Change,
    phase: Phase,
}

impl Edit {
    pub fn new(bond: Bond, change: Change) -> Self {
        Self {
            bond,
            change,
            phase: Phase::Check,
        }
    }

    fn matches(&self, adapter: &Path, controller: &PropMap, path: &Path, peer: &PropMap) -> bool {
        Bond::paired(adapter, controller, path, peer) == Some(self.bond)
            && match self.change {
                Change::Remove => !self.bond.connected,
                Change::SetTrust(desired) => prop_cast(peer, "Trusted") == Some(&!desired),
            }
    }

    pub fn before_write(self, started: bool) -> bool {
        self.phase == Phase::Check || self.phase == Phase::Write && !started
    }

    pub fn checked(&mut self) -> bool {
        if self.phase != Phase::Check {
            return false;
        }
        self.phase = Phase::Write;
        true
    }

    pub fn observed(
        &mut self,
        cache: &Objects,
        adapter: &Path,
        path: &Path,
        pending: bool,
        started: bool,
    ) -> Option<Feedback> {
        let Some(controller) = cache.get(adapter, ADAPTER) else {
            return Some(Feedback::Stale);
        };
        if powered(controller) != Some(self.bond.adapter) {
            return Some(Feedback::Stale);
        }
        let peer = cache.get(path, DEVICE);
        if self.before_write(started) {
            return (!peer.is_some_and(|d| self.matches(adapter, controller, path, d)))
                .then_some(Feedback::Stale);
        }
        if let Change::SetTrust(desired) = self.change {
            let Some(peer) = peer else {
                return Some(Feedback::Stale);
            };
            let Some(trusted) = prop_cast::<bool>(peer, "Trusted") else {
                return Some(Feedback::Stale);
            };
            if Bond::paired(adapter, controller, path, peer) != Some(self.bond) {
                return Some(Feedback::Stale);
            }
            return (!pending && *trusted == desired).then_some(Feedback::Success);
        }
        if let Some(peer) = peer {
            // BlueZ can clear Paired before removing Device1. Never attribute
            // the later removal of a replacement object to this request.
            return (self.phase == Phase::Removed
                || Bond::identity(adapter, controller, path, peer) != Some(self.bond))
            .then_some(Feedback::Stale);
        }
        self.phase = Phase::Removed;
        (!pending).then_some(Feedback::Success)
    }

    pub async fn execute(
        self,
        bus: &Bus,
        owner: &str,
        adapter: Path,
        path: Path,
        tx: &Publisher<BluetoothSnapshot>,
    ) -> Result<()> {
        if self.phase == Phase::Check {
            let (controller, peer) = self.bond.read(bus, owner, &adapter, &path).await?;
            if !self.matches(&adapter, &controller, &path, &peer) {
                return Err(Feedback::Stale);
            }
            return Ok(());
        }
        if self.phase != Phase::Write {
            return Err(Feedback::Stale);
        }
        let write = async {
            match self.change {
                Change::Remove => {
                    bus.call(owner, &adapter, ADAPTER, "RemoveDevice", (path,))
                        .await
                }
                Change::SetTrust(desired) => {
                    bus.call(
                        owner,
                        &path,
                        PROPS,
                        "Set",
                        (DEVICE, "Trusted", dbus::arg::Variant(desired)),
                    )
                    .await
                }
            }
        };
        tokio::pin!(write);
        // The UI can retire the subscription before the supervisor sees its
        // watch update. Order the first nonblocking send with Inbox::activate,
        // releasing the lock immediately, before waiting for any reply.
        let mut first = true;
        poll_fn(|cx| {
            if first {
                first = false;
                let active = tx.inbox.lock();
                if active.epochs[tx.kind as usize] != tx.epoch {
                    return Poll::Ready(Err(Feedback::Cancelled));
                }
                return write.as_mut().poll(cx);
            }
            write.as_mut().poll(cx)
        })
        .await
    }
}
