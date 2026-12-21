//! Cooperate with an existing watcher. Only provide the service if neither
//! watcher name is taken. Every name, registration and callback is scoped
//! to this adapter on the shared session connection.
use super::{Address, Api, Bus, Feedback, Result, revision};
use crate::backend::native::bus::{DBUS, DBUS_PATH, PROPS, method_call};
use dbus::{
    Message,
    arg::{ArgType, Iter, PropMap, ReadAll, TypeMismatchError, Variant},
    channel::{MatchingReceiver, Sender, Token},
    message::MatchRule,
    strings::BusName,
};
use std::collections::BTreeMap;
use tokio::sync::mpsc;

pub(super) const PATH: &str = "/StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const ITEMS: &str = "RegisteredStatusNotifierItems";
const HOSTED: &str = "IsStatusNotifierHostRegistered";
const VERSION: &str = "ProtocolVersion";
const ADDED: &str = "StatusNotifierItemRegistered";
const REMOVED: &str = "StatusNotifierItemUnregistered";
const LIMIT: usize = 64;

struct Name {
    bus: Bus,
    name: String,
    release: bool,
}

impl Name {
    async fn claim(bus: &Bus, name: String) -> Result<Option<Self>> {
        // A cancellation can race the daemon accepting RequestName. Install
        // the cleanup guard first. Never queue or request replacement.
        const DO_NOT_QUEUE: u32 = 4;
        let mut claim = Self {
            bus: bus.clone(),
            name,
            release: true,
        };
        let (code,): (u32,) = bus
            .call(
                DBUS,
                DBUS_PATH,
                DBUS,
                "RequestName",
                (claim.name.as_str(), DO_NOT_QUEUE),
            )
            .await?;
        match code {
            1 => Ok(Some(claim)),
            3 | 4 => {
                claim.release = false;
                Ok(None)
            }
            _ => Err(Feedback::Denied),
        }
    }
}

impl Drop for Name {
    fn drop(&mut self) {
        if self.release {
            self.bus.cleanup(method_call(
                DBUS,
                DBUS_PATH,
                DBUS,
                "ReleaseName",
                (self.name.as_str(),),
            ));
        }
    }
}

fn error(msg: &Message, name: &'static str) -> Message {
    msg.error(&name.into(), c"Tray request declined")
}

struct Listener {
    bus: Bus,
    token: Token,
    incoming: mpsc::Receiver<Message>,
}

impl Listener {
    fn install(bus: &Bus) -> Self {
        let (tx, incoming) = mpsc::channel(32);
        let token = bus.connection.start_receive(
            MatchRule::new_method_call().with_path(PATH),
            Box::new(move |msg, connection| {
                if let Err(full) = tx.try_send(msg) {
                    let msg = full.into_inner();
                    if !msg.get_no_reply() {
                        let _ = connection
                            .send(error(&msg, "org.freedesktop.DBus.Error.LimitsExceeded"));
                    }
                }
                true
            }),
        );
        Self {
            bus: bus.clone(),
            token,
            incoming,
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.bus.connection.stop_receive(self.token);
    }
}

enum Role {
    Local {
        listener: Listener,
        hosts: BTreeMap<String, String>,
    },
    External {
        owner: String,
        api: Api,
    },
}

pub(super) struct Watcher {
    bus: Bus,
    role: Role,
    _names: Vec<Name>,
    pub items: BTreeMap<String, Address>,
}

pub(super) fn registration<'a>(
    value: &'a str,
    sender: Option<&'a str>,
) -> Option<(&'a str, &'a str)> {
    let (name, path) = if value.starts_with('/') {
        (sender?, value)
    } else if let Some(index) = value.find('/') {
        value.split_at(index)
    } else {
        (value, ITEM_PATH)
    };
    if name.len() > 255
        || path.len() > 512
        || value.contains('\0')
        || BusName::new(name).is_err()
        || dbus::Path::new(path).is_err()
        || name == DBUS
    {
        return None;
    }
    Some((name, path))
}

// Qt exports an item on a second bus connection owned by the registering
// process. A path-only registration always belongs to the actual caller.
async fn resolve(bus: &Bus, name: &str, caller: Option<&str>) -> Result<String> {
    let owner = bus.owner(name).await?.ok_or(Feedback::Stale)?;
    if bus.connection.unique_name() == owner.as_str() {
        return Err(Feedback::Denied);
    }
    if let Some(sender) = caller
        && sender != owner
    {
        let (first,): (u32,) = bus
            .call(
                DBUS,
                DBUS_PATH,
                DBUS,
                "GetConnectionUnixProcessID",
                (sender,),
            )
            .await?;
        let (other,): (u32,) = bus
            .call(
                DBUS,
                DBUS_PATH,
                DBUS,
                "GetConnectionUnixProcessID",
                (&owner,),
            )
            .await?;
        if first == 0 || first != other {
            return Err(Feedback::Denied);
        }
    }
    Ok(owner)
}

struct Listing(Option<Vec<String>>);

impl ReadAll for Listing {
    fn read(args: &mut Iter<'_>) -> std::result::Result<Self, TypeMismatchError> {
        fn list(args: &mut Iter<'_>) -> Option<Vec<String>> {
            let mut value = args.recurse(ArgType::Variant)?;
            let mut entries = value.recurse(ArgType::Array)?;
            if value.signature() != "as" {
                return None;
            }
            let mut items = Vec::new();
            for _ in 0..LIMIT {
                if entries.arg_type() == ArgType::Invalid {
                    break;
                }
                let raw = entries.read::<&str>().ok()?;
                if raw.len() <= 768 {
                    items.push(raw.to_owned());
                }
            }
            Some(items)
        }
        Ok(Self(list(args)))
    }
}

impl Watcher {
    pub async fn start(bus: &Bus) -> Result<Self> {
        let mut names = Vec::new();
        let mut remote = None;
        for api in Api::BOTH {
            if let Some(owner) = bus.owner(api.watcher()).await? {
                remote = Some((api, owner));
                break;
            }
        }
        // Install before advertising so registrations triggered by
        // NameOwnerChanged already have a handler.
        let mut listener = remote.is_none().then(|| Listener::install(bus));
        if remote.is_none() {
            for api in Api::BOTH {
                if let Some(claim) = Name::claim(bus, api.watcher().into()).await? {
                    names.push(claim);
                } else {
                    // A watcher won the race. Avoid splitting its registry.
                    names.clear();
                    listener = None;
                    remote = Some((api, bus.owner(api.watcher()).await?.ok_or(Feedback::Stale)?));
                    break;
                }
            }
        }
        let api = remote.as_ref().map_or(Api::Kde, |(api, _)| *api);
        let host = format!("{}-{}-{}", api.host(), std::process::id(), revision());
        names.push(
            Name::claim(bus, host.clone())
                .await?
                .ok_or(Feedback::Denied)?,
        );
        let role = if let Some((api, owner)) = remote {
            bus.call::<()>(
                &owner,
                PATH,
                api.watcher(),
                "RegisterStatusNotifierHost",
                (host,),
            )
            .await?;
            Role::External { owner, api }
        } else {
            Role::Local {
                listener: listener.ok_or(Feedback::Stale)?,
                hosts: BTreeMap::new(),
            }
        };
        let mut this = Self {
            bus: bus.clone(),
            role,
            _names: names,
            items: BTreeMap::new(),
        };
        if let Role::External { owner, api } = &this.role {
            let Listing(list) = bus
                .call(owner, PATH, PROPS, "Get", (api.watcher(), ITEMS))
                .await?;
            let api = *api;
            for item in list.ok_or(Feedback::Failed)? {
                // A client may have exited while the snapshot was in flight.
                let _ = this.add(&item, None, api).await;
            }
        } else {
            this.signal("StatusNotifierHostRegistered", None);
        }
        Ok(this)
    }

    async fn add(&mut self, raw: &str, sender: Option<&str>, api: Api) -> Result<()> {
        let (service, path) = registration(raw, sender).ok_or(Feedback::Denied)?;
        let key = format!("{service}{path}");
        if self.items.len() >= LIMIT && !self.items.contains_key(&key) {
            return Err(Feedback::Denied);
        }
        let owner = resolve(&self.bus, service, sender).await?;
        if self
            .items
            .values()
            .any(|a| a.owner == owner && a.path == path)
        {
            return Ok(());
        }
        self.items.insert(
            key.clone(),
            Address {
                owner,
                path: path.into(),
                api,
            },
        );
        self.signal(ADDED, Some(&key));
        Ok(())
    }

    fn signal(&self, member: &str, item: Option<&str>) {
        if !matches!(self.role, Role::Local { .. }) {
            return;
        }
        for api in Api::BOTH {
            let Ok(mut signal) = Message::new_signal(PATH, api.watcher(), member) else {
                continue;
            };
            if let Some(key) = item {
                signal = signal.append1(key);
            }
            let _ = self.bus.connection.send(signal);
            if item.is_some()
                && let Ok(changed) = Message::new_signal(PATH, PROPS, "PropertiesChanged")
            {
                let fields =
                    BTreeMap::from([(ITEMS, Variant(self.items.keys().collect::<Vec<_>>()))]);
                let _ = self.bus.connection.send(changed.append3(
                    api.watcher(),
                    fields,
                    Vec::<String>::new(),
                ));
            }
        }
    }

    fn remove(&mut self, name: &str, old: Option<&str>) {
        let mut removed = Vec::new();
        self.items.retain(|key, endpoint| {
            let matches = key == name
                || key
                    .split_once('/')
                    .is_some_and(|(service, _)| service == name)
                || endpoint.owner == name;
            if matches && old.is_none_or(|old| old == endpoint.owner) {
                removed.push(key.clone());
                false
            } else {
                true
            }
        });
        for key in removed {
            self.signal(REMOVED, Some(&key));
        }
    }

    /// Returns true when this watcher generation has ended.
    pub async fn event(&mut self, msg: &Message) -> bool {
        if msg.interface().as_deref() == Some(DBUS)
            && msg.member().as_deref() == Some("NameOwnerChanged")
            && msg.sender().as_deref() == Some(DBUS)
        {
            let (Some(name), Some(old), Some(new)) = msg.get3::<&str, &str, &str>() else {
                return false;
            };
            if old.is_empty() || old == new {
                return false;
            }
            if self._names.iter().any(|n| n.name == name)
                && self.bus.connection.unique_name() == old
            {
                return true;
            }
            if let Role::External { owner, api } = &self.role
                && old == owner
                && name == api.watcher()
            {
                return true;
            }
            if let Role::Local { hosts, .. } = &mut self.role {
                let before = hosts.len();
                hosts.retain(|key, owner| {
                    !((name == key || name == owner.as_str()) && old == owner.as_str())
                });
                if hosts.len() != before {
                    self.signal("StatusNotifierHostUnregistered", None);
                }
            }
            self.remove(name, Some(old));
            return false;
        }
        if let Role::External { owner, api } = &self.role
            && msg.sender().as_deref() == Some(owner.as_str())
            && msg.path().as_deref() == Some(PATH)
            && msg.interface().as_deref() == Some(api.watcher())
            && let Some(name) = msg.get1::<&str>()
        {
            match msg.member().as_deref() {
                Some(ADDED) => {
                    let _ = self.add(name, None, *api).await;
                }
                Some(REMOVED) => self.remove(name, None),
                _ => {}
            }
        }
        false
    }

    pub async fn receive(&mut self) -> Message {
        match &mut self.role {
            Role::Local { listener, .. } => match listener.incoming.recv().await {
                Some(msg) => msg,
                None => std::future::pending().await,
            },
            Role::External { .. } => std::future::pending().await,
        }
    }

    pub async fn answer(&mut self, msg: Message) {
        let reply = self
            .method(&msg)
            .await
            .unwrap_or_else(|| error(&msg, "org.freedesktop.DBus.Error.InvalidArgs"));
        if !msg.get_no_reply() {
            let _ = self.bus.connection.send(reply);
        }
    }

    async fn method(&mut self, msg: &Message) -> Option<Message> {
        let sender = msg.sender()?;
        let dest = msg.destination()?;
        if !sender.starts_with(':')
            || !(dest == self.bus.connection.unique_name()
                || Api::BOTH.iter().any(|api| dest == api.watcher()))
        {
            return None;
        }
        let interface = msg.interface()?;
        let member = msg.member()?;
        let reply = || msg.method_return();
        match (&*interface, &*member) {
            ("org.freedesktop.DBus.Introspectable", "Introspect") => {
                return Some(reply().append1(introspection()));
            }
            (PROPS, "Get" | "GetAll") => {
                let (iface, key) = msg.get2::<&str, &str>();
                if !Api::BOTH.iter().any(|api| Some(api.watcher()) == iface) {
                    return None;
                }
                let mut fields = PropMap::new();
                fields.insert(
                    ITEMS.into(),
                    Variant(Box::new(self.items.keys().cloned().collect::<Vec<_>>())),
                );
                fields.insert(HOSTED.into(), Variant(Box::new(true)));
                fields.insert(VERSION.into(), Variant(Box::new(0i32)));
                return if member == "Get" {
                    Some(reply().append1(fields.remove(key?)?))
                } else {
                    Some(reply().append1(fields))
                };
            }
            _ => {}
        }
        let api = Api::BOTH
            .into_iter()
            .find(|api| interface == api.watcher())?;
        let mut args = msg.iter_init();
        let raw = args.read::<&str>().ok()?;
        if args.arg_type() != ArgType::Invalid {
            return None;
        }
        match &*member {
            "RegisterStatusNotifierItem" => self.add(raw, Some(&sender), api).await.ok()?,
            "RegisterStatusNotifierHost" => {
                if raw.len() > 255 || BusName::new(raw).is_err() {
                    return None;
                }
                let owner = resolve(&self.bus, raw, Some(&sender)).await.ok()?;
                let Role::Local { hosts, .. } = &mut self.role else {
                    return None;
                };
                if hosts.len() >= LIMIT && !hosts.contains_key(raw) {
                    return None;
                }
                if hosts.insert(raw.to_owned(), owner).is_none() {
                    self.signal("StatusNotifierHostRegistered", None);
                }
            }
            _ => return Some(error(msg, "org.freedesktop.DBus.Error.UnknownMethod")),
        }
        Some(reply())
    }
}

fn introspection() -> String {
    let mut xml = String::from(
        r#"<node>
<interface name="org.freedesktop.DBus.Introspectable"><method name="Introspect"><arg type="s" direction="out"/></method></interface>
<interface name="org.freedesktop.DBus.Properties">
<method name="Get"><arg type="s"/><arg type="s"/><arg type="v" direction="out"/></method>
<method name="GetAll"><arg type="s"/><arg type="a{sv}" direction="out"/></method>
<signal name="PropertiesChanged"><arg type="s"/><arg type="a{sv}"/><arg type="as"/></signal>
</interface>"#,
    );
    for api in Api::BOTH {
        xml.push_str(&format!(
            r#"<interface name="{}">
<method name="RegisterStatusNotifierItem"><arg type="s"/></method>
<method name="RegisterStatusNotifierHost"><arg type="s"/></method>
<property name="{ITEMS}" type="as" access="read"/>
<property name="{HOSTED}" type="b" access="read"/>
<property name="{VERSION}" type="i" access="read"/>
<signal name="{ADDED}"><arg type="s"/></signal><signal name="{REMOVED}"><arg type="s"/></signal>
<signal name="StatusNotifierHostRegistered"/><signal name="StatusNotifierHostUnregistered"/>
</interface>"#,
            api.watcher()
        ));
    }
    xml.push_str("</node>");
    xml
}
