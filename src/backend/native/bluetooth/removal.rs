//! Removing a bond is irreversible. Re-read both objects before the write,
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
    pub fn eligible(
        adapter: &Path,
        controller: &PropMap,
        path: &Path,
        peer: &PropMap,
    ) -> Option<Self> {
        if prop_cast(peer, "Paired") != Some(&true) {
            return None;
        }
        Self::disconnected(adapter, controller, path, peer)
    }

    fn disconnected(
        adapter: &Path,
        controller: &PropMap,
        path: &Path,
        peer: &PropMap,
    ) -> Option<Self> {
        // Missing or mistyped properties must not imply a safe disconnect.
        if !adapter.starts_with("/org/bluez/")
            || path.rsplit_once('/')?.0 != &**adapter
            || prop_cast(peer, "Adapter") != Some(adapter)
            || prop_cast(peer, "Connected") != Some(&false)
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
pub(super) struct Removal {
    bond: Bond,
    phase: Phase,
}

impl Removal {
    pub fn new(bond: Bond) -> Self {
        Self {
            bond,
            phase: Phase::Check,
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
            let current = peer.and_then(|d| Bond::eligible(adapter, controller, path, d));
            return (current != Some(self.bond)).then_some(Feedback::Stale);
        }
        if let Some(peer) = peer {
            // BlueZ can clear Paired before removing Device1. Never attribute
            // the later removal of a replacement object to this request.
            return (self.phase == Phase::Removed
                || Bond::disconnected(adapter, controller, path, peer) != Some(self.bond))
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
            let (controller,): (PropMap,) = bus
                .call(owner, &adapter, PROPS, "GetAll", (ADAPTER,))
                .await?;
            if powered(&controller) != Some(self.bond.adapter) {
                return Err(Feedback::Stale);
            }
            let (peer,): (PropMap,) = bus.call(owner, &path, PROPS, "GetAll", (DEVICE,)).await?;
            if Bond::eligible(&adapter, &controller, &path, &peer) != Some(self.bond) {
                return Err(Feedback::Stale);
            }
            return Ok(());
        }
        if self.phase != Phase::Write {
            return Err(Feedback::Stale);
        }
        let write = bus.call(owner, &adapter, ADAPTER, "RemoveDevice", (path,));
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
