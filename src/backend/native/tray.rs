//! Shared StatusNotifier host. The optional local watcher relinquishes all
//! names with this adapter. Rows and open menus are bound to unique owners.
mod menu;
mod protocol;
#[cfg(test)]
mod tests;
mod watcher;

use super::{
    Bus, Request, Result, Service, Signals,
    bus::{Arg, PROPS},
    radio::{Call, View},
    revision,
};
use crate::backend::{Artwork, Command, Feedback, Status, TrayEntry, TraySnapshot};
use dbus::{Message, MessageType, message::MatchRule};
use menu::Menu;
use std::{collections::BTreeMap, time::Duration};
use tokio::{
    task::{AbortHandle, JoinSet},
    time::{Instant, sleep_until},
};
use watcher::Watcher;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Api {
    Kde,
    Freedesktop,
}

impl Api {
    const BOTH: [Self; 2] = [Self::Kde, Self::Freedesktop];
    fn other(self) -> Self {
        match self {
            Self::Kde => Self::Freedesktop,
            Self::Freedesktop => Self::Kde,
        }
    }
    fn item(self) -> &'static str {
        match self {
            Self::Kde => "org.kde.StatusNotifierItem",
            Self::Freedesktop => "org.freedesktop.StatusNotifierItem",
        }
    }
    fn watcher(self) -> &'static str {
        match self {
            Self::Kde => "org.kde.StatusNotifierWatcher",
            Self::Freedesktop => "org.freedesktop.StatusNotifierWatcher",
        }
    }
    fn host(self) -> &'static str {
        match self {
            Self::Kde => "org.kde.StatusNotifierHost",
            Self::Freedesktop => "org.freedesktop.StatusNotifierHost",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Address {
    owner: String,
    path: String,
    api: Api,
}

#[derive(Clone, PartialEq, Eq)]
struct Target {
    token: u64,
    item: Address,
    menu: Option<String>,
    is_menu: bool,
}

#[derive(Default, PartialEq)]
struct Targets {
    rows: Vec<Target>,
    page: Option<u64>,
}

struct Read {
    key: String,
    token: u64,
    result: Result<(Api, protocol::Item)>,
}

struct Resolved {
    key: String,
    endpoint: Address,
    name: String,
    pixels: Option<Artwork>,
    generation: u64,
}

struct Item {
    endpoint: Address,
    data: Option<protocol::Item>,
    task: Option<AbortHandle>,
    token: u64,
    after: Option<Instant>,
    changed: bool,
    named: Option<Artwork>,
    generation: u64,
    reload_export: bool,
    retry: Option<Instant>,
}

impl Drop for Item {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Item {
    fn new(endpoint: Address) -> Self {
        Self {
            endpoint,
            data: None,
            task: None,
            token: 0,
            after: None,
            changed: false,
            named: None,
            generation: 0,
            reload_export: false,
            retry: None,
        }
    }

    fn refresh(&mut self, key: &str, bus: &Bus, jobs: &mut JoinSet<Read>) {
        if self.task.is_some() {
            self.changed = true;
            return;
        }
        let endpoint = self.endpoint.clone();
        let token = revision();
        let key = key.to_owned();
        let bus = bus.clone();
        let now = Instant::now();
        let at = self.after.unwrap_or(now).max(now);
        self.token = token;
        self.changed = false;
        self.after = Some(at + Duration::from_millis(100));
        self.task = Some(jobs.spawn_local(async move {
            if at > now {
                sleep_until(at).await;
            }
            let result = protocol::read(&bus, &endpoint).await;
            Read { key, token, result }
        }));
    }

    fn accept(&mut self, api: Api, mut data: protocol::Item) {
        if self.data.as_ref().is_none_or(|old| {
            old.display.icon_name != data.display.icon_name
                || old.sources != data.sources
                || old.display.icon != data.display.icon
        }) {
            self.named = None;
            self.retry = None;
        } else if self.reload_export {
            // A client may replace a runtime PNG in place. Keep the previous
            // image visible until the rate-limited refresh has resolved it.
            self.retry = None;
        }
        if self.retry.is_none() {
            self.generation = revision();
        }
        self.reload_export = false;
        // Identical icon bytes should not force damage on every title update.
        if let Some(old) = self
            .data
            .as_ref()
            .and_then(|data| data.display.icon.as_ref())
            && let Some(icon) = &mut data.display.icon
            && icon.0.as_ref() == old.0.as_ref()
        {
            *icon = old.clone();
        }
        data.display.token = self
            .data
            .as_ref()
            .filter(|old| {
                old.menu == data.menu
                    && self.endpoint.api == api
                    && old.display.is_menu == data.display.is_menu
            })
            .map_or_else(revision, |old| old.display.token);
        self.data = Some(data);
        self.endpoint.api = api;
    }
}

struct CommandCall {
    target: Target,
    rpc: Call<'static, ()>,
}

async fn completion(call: &mut Option<CommandCall>) -> Result<()> {
    match call {
        Some(call) => call.rpc.as_mut().await,
        None => std::future::pending().await,
    }
}

struct Tray {
    watcher: Watcher,
    items: BTreeMap<String, Item>,
    jobs: JoinSet<Read>,
    icons: JoinSet<Resolved>,
    view: View<TraySnapshot, Targets>,
    menu: Option<Menu>,
    call: Option<CommandCall>,
    feedback: Feedback,
}

impl Tray {
    fn new(watcher: Watcher) -> Self {
        Self {
            watcher,
            items: BTreeMap::new(),
            jobs: JoinSet::new(),
            icons: JoinSet::new(),
            view: View::new(),
            menu: None,
            call: None,
            feedback: Feedback::Idle,
        }
    }

    fn reconcile(&mut self, bus: &Bus) {
        self.items.retain(|key, item| {
            self.watcher.items.get(key).is_some_and(|address| {
                item.endpoint.owner == address.owner && item.endpoint.path == address.path
            })
        });
        for (key, endpoint) in &self.watcher.items {
            if !self.items.contains_key(key) {
                let mut item = Item::new(endpoint.clone());
                item.refresh(key, bus, &mut self.jobs);
                self.items.insert(key.clone(), item);
            }
        }
    }

    fn update(&mut self, bus: &Bus, read: Read) {
        let Some(item) = self
            .items
            .get_mut(&read.key)
            .filter(|item| item.token == read.token)
        else {
            return;
        };
        item.task = None;
        if let Ok((api, data)) = read.result {
            item.accept(api, data);
        }
        if item.changed {
            item.refresh(&read.key, bus, &mut self.jobs);
        }
    }

    fn refresh(&mut self, bus: &Bus) {
        self.menu = None;
        if self.call.is_none() {
            self.feedback = Feedback::Idle;
        }
        for (key, item) in &mut self.items {
            item.reload_export = true;
            item.refresh(key, bus, &mut self.jobs);
        }
    }

    fn signal(&mut self, bus: &Bus, msg: &Message) {
        let (Some(sender), Some(path), Some(member)) = (msg.sender(), msg.path(), msg.member())
        else {
            return;
        };
        let Some((key, item)) = self.items.iter_mut().find(|(_, item)| {
            sender == item.endpoint.owner.as_str() && path == item.endpoint.path.as_str()
        }) else {
            return;
        };
        let interface = item.endpoint.api.item();
        let changed = msg.interface().as_deref() == Some(PROPS)
            && member == "PropertiesChanged"
            && msg.get1::<&str>() == Some(interface);
        if !changed
            && (msg.interface().as_deref() != Some(interface)
                || !matches!(
                    &*member,
                    "NewTitle"
                        | "NewStatus"
                        | "NewIcon"
                        | "NewToolTip"
                        | "NewAttentionIcon"
                        | "NewOverlayIcon"
                        | "NewMenu"
                ))
        {
            return;
        }
        if matches!(&*member, "NewIcon" | "NewAttentionIcon" | "NewOverlayIcon") {
            item.reload_export = true;
        }
        if member == "NewMenu"
            && self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.target.item == item.endpoint)
        {
            self.menu = None;
        }
        if member == "NewStatus"
            && let Some(status) = msg.get1::<&str>()
            && let Some(data) = &mut item.data
        {
            data.passive = status == "Passive";
            data.display.attention = status == "NeedsAttention";
        }
        item.refresh(key, bus, &mut self.jobs);
    }

    fn resolved(&mut self, result: Resolved) {
        if let Some(item) = self.items.get_mut(&result.key)
            && item.endpoint == result.endpoint
            && item.retry.is_some()
            && let Some(data) = &item.data
            && item.generation == result.generation
            && data.display.icon_name == result.name
        {
            item.named = result.pixels;
        }
    }

    fn publish(&mut self, service: &Service<TraySnapshot>, limit: usize) {
        let mut targets = Targets::default();
        let mut data = TraySnapshot::default();
        for (key, item) in &mut self.items {
            let Some(content) = item.data.as_ref().filter(|content| !content.passive) else {
                item.named = None;
                item.retry = None;
                continue;
            };
            let mut display = content.display.clone();
            if data.items.len() >= limit {
                item.named = None;
                item.retry = None;
            } else if !display.icon_name.is_empty()
                || !content.sources.id.is_empty()
                || content.sources.overlay.is_some()
                || !content.sources.overlay_name.is_empty()
            {
                display.icon = item.named.clone().or_else(|| display.icon.clone());
                // At most one filesystem job and no polling timer. A miss
                // can be retried on the next update after its short TTL.
                if (display.icon.is_none() || item.retry.is_none())
                    && self.icons.is_empty()
                    && item.retry.is_none_or(|at| at <= Instant::now())
                {
                    let key = key.clone();
                    let endpoint = item.endpoint.clone();
                    let name = display.icon_name.clone();
                    item.retry = Some(Instant::now() + crate::icons::RETRY);
                    let sources = content.sources.clone();
                    let pixmap = content.display.icon.clone();
                    let generation = item.generation;
                    self.icons.spawn_blocking(move || {
                        let pixels = sources.resolve(&name, pixmap);
                        Resolved {
                            key,
                            endpoint,
                            name,
                            pixels,
                            generation,
                        }
                    });
                }
            }
            data.items.push(display);
            targets.rows.push(Target {
                token: content.display.token,
                item: item.endpoint.clone(),
                menu: content.menu.clone(),
                is_menu: content.display.is_menu,
            });
        }
        if let Some(menu) = &self.menu {
            if let Some(index) = targets.rows.iter().position(|row| *row == menu.target) {
                data.menu = Some(index);
                data.entries = menu.rows.iter().map(|(_, row)| row.clone()).collect();
                data.can_back = menu.can_back();
                targets.page = Some(menu.revision);
            } else {
                self.menu = None;
                self.feedback = Feedback::Stale;
            }
        }
        if self
            .call
            .as_ref()
            .is_some_and(|call| !targets.rows.contains(&call.target))
        {
            self.call = None;
            self.feedback = Feedback::Stale;
        }
        data.items_revision = if targets.rows == self.view.targets.rows {
            self.view.data.items_revision
        } else {
            revision()
        };
        if self
            .view
            .update(targets, data, Status::Ready, self.feedback)
        {
            service.tx.publish(
                self.view.revision,
                Status::Ready,
                self.view.data.clone(),
                self.feedback,
            );
        }
    }

    fn command(&mut self, bus: &Bus, panel: bool, request: Request) -> Result<Feedback> {
        if request.command == Command::TrayClose {
            self.menu = None;
            return Ok(Feedback::Idle);
        }
        // A menu refresh can race a click on another icon. Only the row
        // actions are positional. Bar actions carry a unique app token.
        if matches!(request.command, Command::TraySelect(_) | Command::TrayBack)
            && request.revision != self.view.revision
        {
            return Err(Feedback::Stale);
        }
        match request.command {
            Command::TrayBack => {
                let menu = self.menu.as_mut().ok_or(Feedback::Stale)?;
                if !menu.can_back() {
                    self.menu = None;
                    return Ok(Feedback::Idle);
                }
                menu.back();
            }
            Command::TraySelect(i) if panel => {
                let menu = self.menu.as_mut().ok_or(Feedback::Stale)?;
                if let Some(rpc) = menu.select(i)? {
                    self.call = Some(CommandCall {
                        target: menu.target.clone(),
                        rpc,
                    });
                    if menu.rows[i].1.checked.is_none() {
                        self.menu = None;
                    }
                }
            }
            Command::TrayActivate(token)
            | Command::TraySecondary(token)
            | Command::TrayMenu(token)
            | Command::TrayScroll(token, _) => {
                let target = self
                    .view
                    .targets
                    .rows
                    .iter()
                    .find(|row| row.token == token)
                    .cloned()
                    .ok_or(Feedback::Stale)?;
                let (method, delta) = match request.command {
                    Command::TraySecondary(_) => ("SecondaryActivate", None),
                    Command::TrayScroll(_, delta) if delta != 0 => {
                        ("Scroll", Some(delta.clamp(-1200, 1200)))
                    }
                    Command::TrayActivate(_) if !target.is_menu => ("Activate", None),
                    Command::TrayMenu(_) | Command::TrayActivate(_) => {
                        if let Some(path) = target.menu.clone() {
                            if !panel {
                                return Err(Feedback::Stale);
                            }
                            self.menu = Some(Menu::new(bus, target, path));
                            return Ok(Feedback::Applying);
                        }
                        ("ContextMenu", None)
                    }
                    _ => return Err(Feedback::Stale),
                };
                let bus = bus.clone();
                let Address { owner, path, api } = target.item.clone();
                let rpc = Box::pin(async move {
                    // Wayland does not expose an absolute desktop cursor.
                    if let Some(delta) = delta {
                        bus.call_timeout(
                            &owner,
                            &path,
                            api.item(),
                            method,
                            (delta, "vertical"),
                            protocol::TIMEOUT,
                        )
                        .await
                    } else {
                        bus.call_timeout(
                            &owner,
                            &path,
                            api.item(),
                            method,
                            (0i32, 0i32),
                            protocol::TIMEOUT,
                        )
                        .await
                    }
                });
                self.call = Some(CommandCall { target, rpc });
            }
            _ => return Err(Feedback::Stale),
        }
        Ok(Feedback::Applying)
    }
}

async fn subscribe(signals: &mut Signals) -> Result<()> {
    for api in Api::BOTH {
        let rule = MatchRule::new().with_type(MessageType::Signal);
        signals.add(rule.with_interface(api.item()), None).await?;
        signals
            .add(
                MatchRule::new_signal(PROPS, "PropertiesChanged"),
                Some(Arg::Exact(api.item())),
            )
            .await?;
    }
    Ok(())
}

pub(super) async fn run(
    service: &mut Service<TraySnapshot>,
    bus: &Bus,
    _owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    bus.connection.set_signal_match_mode(true);
    subscribe(signals).await?;
    let mut settings = *service.settings.borrow_and_update();
    loop {
        if settings.read_only {
            service.tx.publish(
                revision(),
                Status::Disabled,
                TraySnapshot::default(),
                Feedback::Idle,
            );
            if service.settings.changed().await.is_err() {
                return Ok(());
            }
            settings = *service.settings.borrow_and_update();
            continue;
        }
        let mut tray = Tray::new(Watcher::start(bus).await?);
        tray.reconcile(bus);
        loop {
            let limit = if settings.panel && tray.menu.is_none() {
                tray.items.len()
            } else {
                settings.tray_limit
            };
            tray.publish(service, limit);
            tokio::select! {
                biased;
                changed = service.settings.changed() => {
                    if changed.is_err() { return Ok(()); }
                    let next = *service.settings.borrow_and_update();
                    if next.resume != settings.resume {
                        tray.call = None;
                        tray.refresh(bus);
                    } else if !next.panel {
                        tray.menu = None;
                        tray.feedback = Feedback::Idle;
                    }
                    settings = next;
                    if settings.read_only { break; }
                }
                event = tray.watcher.receive() => {
                    if tray.watcher.process(event).await? {
                        service.tx.publish(revision(), Status::Loading, TraySnapshot::default(), Feedback::Idle);
                        break;
                    }
                    tray.reconcile(bus);
                }
                result = tray.jobs.join_next(), if !tray.jobs.is_empty() => {
                    if let Some(Ok(read)) = result { tray.update(bus, read); }
                }
                result = tray.icons.join_next(), if !tray.icons.is_empty() => {
                    if let Some(Ok(read)) = result { tray.resolved(read); }
                }
                event = signals.recv() => match event {
                    Ok(event) => tray.signal(bus, &event),
                    // Burst of item changes. Keep the registry and claimed
                    // names, and coalesce the refresh into one read per item.
                    Err(Feedback::Stale) => {
                        signals.discard_pending();
                        tray.refresh(bus);
                    }
                    Err(error) => return Err(error),
                },
                result = menu::change(&mut tray.menu) => {
                    match result {
                        Ok(true) => tray.feedback = Feedback::Success,
                        Ok(false) => {}
                        Err(error) => { tray.menu = None; tray.feedback = error; }
                    }
                }
                result = completion(&mut tray.call) => {
                    tray.call = None;
                    tray.feedback = result.err().unwrap_or(Feedback::Success);
                }
                request = service.commands.recv(), if tray.call.is_none() => {
                    let Some(request) = request else { return Ok(()) };
                    tray.feedback = tray.command(bus, settings.panel, request).unwrap_or_else(|error| error);
                }
            }
        }
    }
}
