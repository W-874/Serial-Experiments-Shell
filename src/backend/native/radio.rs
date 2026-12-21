//! Shared ObjectManager support for the two system radios. Keep only fields
//! consumed by the adapter. Paths are opaque, process-local command targets.
use super::{
    Bus, Feedback, Result, Status,
    bus::{OBJECTS, PROPS},
    revision,
};
use dbus::{
    Message,
    arg::{PropMap, prop_cast},
};
use std::{
    collections::{BTreeMap, HashMap},
    future::{Future, pending},
    pin::Pin,
};
use tokio::time::{Instant, sleep_until};

pub(super) type Path = dbus::Path<'static>;
pub(super) type Interfaces = HashMap<String, PropMap>;
type Keep = fn(&str, &str) -> bool;

pub(super) struct Objects {
    data: BTreeMap<Path, Interfaces>,
    keep: Keep,
}

impl Objects {
    pub(super) async fn load(bus: &Bus, owner: &str, root: &str, keep: Keep) -> Result<Self> {
        let (objects,): (BTreeMap<Path, Interfaces>,) = bus
            .call(owner, root, OBJECTS, "GetManagedObjects", ())
            .await?;
        Ok(Self::from_objects(objects, keep))
    }

    pub(super) fn from_objects(objects: BTreeMap<Path, Interfaces>, keep: Keep) -> Self {
        let mut cache = Self {
            data: BTreeMap::new(),
            keep,
        };
        for (path, interfaces) in objects {
            cache.add(path, interfaces);
        }
        cache
    }

    fn add(&mut self, path: Path, mut interfaces: Interfaces) -> bool {
        interfaces.retain(|interface, props| {
            props.retain(|key, _| (self.keep)(interface, key));
            if !props.is_empty() && props.capacity() > props.len() * 3 {
                props.shrink_to_fit();
            }
            !props.is_empty()
        });
        if interfaces.is_empty() {
            return false;
        }
        self.data.entry(path).or_default().extend(interfaces);
        true
    }

    pub(super) fn iter(&self, interface: &str) -> impl Iterator<Item = (&Path, &PropMap)> {
        self.data
            .iter()
            .filter_map(move |(path, map)| Some((path, map.get(interface)?)))
    }

    pub(super) fn get(&self, path: &Path, interface: &str) -> Option<&PropMap> {
        self.data.get(path)?.get(interface)
    }

    pub(super) fn property<T: 'static>(
        &self,
        path: &Path,
        interface: &str,
        key: &str,
    ) -> Option<&T> {
        prop_cast(self.get(path, interface)?, key)
    }

    /// The bus supervisor has already checked the unique sender. Never
    /// resurrect an object with a late PropertiesChanged after removal.
    pub(super) async fn update(&mut self, bus: &Bus, owner: &str, msg: &Message) -> Result<bool> {
        match (msg.interface().as_deref(), msg.member().as_deref()) {
            (Some(OBJECTS), Some("InterfacesAdded")) => {
                let (path, data) = msg.read_all().map_err(|_| Feedback::Stale)?;
                Ok(self.add(path, data))
            }
            (Some(OBJECTS), Some("InterfacesRemoved")) => {
                let (path, interfaces): (Path, Vec<String>) =
                    msg.read_all().map_err(|_| Feedback::Stale)?;
                let Some(stored) = self.data.get_mut(&path) else {
                    return Ok(false);
                };
                let count = stored.len();
                for interface in interfaces {
                    stored.remove(&interface);
                }
                let changed = count != stored.len();
                if stored.is_empty() {
                    self.data.remove(&path);
                }
                Ok(changed)
            }
            (Some(PROPS), Some("PropertiesChanged")) => {
                let path = msg.path().ok_or(Feedback::Stale)?.into_static();
                // Unrelated BlueZ transports and NetworkManager IP/statistics
                // objects can emit large or frequent values. Skip their bodies.
                let name = msg.get1::<&str>().ok_or(Feedback::Stale)?;
                let Some(stored) = self.data.get_mut(&path).and_then(|i| i.get_mut(name)) else {
                    return Ok(false);
                };
                let (interface, mut values, invalid): (String, PropMap, Vec<String>) =
                    msg.read_all().map_err(|_| Feedback::Stale)?;
                let keep = |key: &str| (self.keep)(&interface, key);
                if invalid.iter().any(|key| keep(key)) {
                    // Invalidated properties are explicitly no longer usable.
                    // A failed refresh makes the supervisor discard this cache.
                    let (mut all,): (PropMap,) = bus
                        .call(owner, &path, PROPS, "GetAll", (interface.as_str(),))
                        .await?;
                    all.retain(|key, _| keep(key));
                    *stored = all;
                    return Ok(true);
                }
                values.retain(|key, _| keep(key));
                if values.is_empty() {
                    return Ok(false);
                }
                stored.extend(values);
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// Advance a revision only when a displayed command would change meaning.
/// Signal strength and battery updates leave keyboard focus intact.
pub(super) struct View<T, I> {
    pub revision: u64,
    pub data: T,
    pub targets: I,
    status: Status,
    feedback: Feedback,
}

impl<T: Default + PartialEq, I: Default + PartialEq> View<T, I> {
    pub(super) fn new() -> Self {
        Self {
            revision: revision(),
            data: T::default(),
            targets: I::default(),
            status: Status::Loading,
            feedback: Feedback::Idle,
        }
    }

    pub(super) fn update(
        &mut self,
        targets: I,
        data: T,
        status: Status,
        feedback: Feedback,
    ) -> bool {
        if targets != self.targets || status != self.status {
            self.revision = revision();
            self.targets = targets;
        } else if data == self.data && feedback == self.feedback {
            return false;
        }
        self.status = status;
        self.feedback = feedback;
        self.data = data;
        true
    }
}

// Keep the same in-flight future across signals and commands. Dropping it
// unregisters its pending D-Bus reply, including on an owner change.
pub(super) type Call<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + 'a>>;

pub(super) async fn reply<T>(call: &mut Option<Call<'_, T>>) -> Result<T> {
    match call {
        Some(future) => future.await,
        None => pending().await,
    }
}

pub(super) async fn deadline(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => pending().await,
    }
}

#[cfg(test)]
pub(super) mod fixtures {
    use super::*;
    use dbus::arg::{RefArg, Variant};

    pub(in crate::backend::native) fn value(v: impl RefArg + 'static) -> Variant<Box<dyn RefArg>> {
        Variant(Box::new(v))
    }

    /// Round-trip the wire types, including nested variant arrays, before
    /// projecting the snapshot. No bus connection is made by this helper.
    pub(in crate::backend::native) fn objects(
        keep: Keep,
        entries: impl IntoIterator<Item = (&'static str, &'static str, PropMap)>,
    ) -> Objects {
        let mut raw = BTreeMap::<Path, Interfaces>::new();
        for (path, interface, properties) in entries {
            raw.entry(path.into())
                .or_default()
                .insert(interface.into(), properties);
        }
        let msg = Message::new_signal("/", OBJECTS, "Fixture")
            .unwrap()
            .append1(raw);
        let (data,) = msg.read_all().unwrap();
        Objects::from_objects(data, keep)
    }
}
