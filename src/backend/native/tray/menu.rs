//! Read one level on demand. A submenu has its own AboutToShow handshake.
//! Closing the panel drops the read, subscriptions and every cached row.
use super::{Bus, Call, Feedback, Result, Signals, Target, TrayEntry, protocol, revision};
use crate::backend::native::radio::reply;
use dbus::{MessageType, message::MatchRule};
use std::time::Duration;

type Page = (protocol::Layout, Option<Signals>);

pub(super) struct Menu {
    pub target: Target,
    pub rows: Vec<(i32, TrayEntry)>,
    pub revision: u64,
    bus: Bus,
    path: String,
    stack: Vec<i32>,
    signals: Option<Signals>,
    read: Option<Call<'static, Page>>,
    again: bool,
}

impl Menu {
    pub fn new(bus: &Bus, target: Target, path: String) -> Self {
        let mut menu = Self {
            target,
            path,
            bus: bus.clone(),
            stack: vec![0],
            rows: Vec::new(),
            revision: revision(),
            signals: None,
            read: None,
            again: false,
        };
        menu.load(true);
        menu
    }

    fn load(&mut self, showing: bool) {
        let bus = self.bus.clone();
        let owner = self.target.item.owner.clone();
        let path = self.path.clone();
        let parent = self.stack.last().copied().unwrap_or(0);
        let subscribe = self.signals.is_none();
        self.again = false;
        self.revision = revision();
        if showing {
            self.rows.clear();
        }
        self.read = Some(Box::pin(async move {
            let mut watching = None;
            if subscribe {
                let mut signals = Signals::new(&bus);
                signals
                    .add(
                        MatchRule::new()
                            .with_type(MessageType::Signal)
                            .with_interface(protocol::MENU)
                            .with_strict_sender(owner.clone())
                            .with_path(path.clone()),
                        None,
                    )
                    .await?;
                watching = Some(signals);
            }
            if !showing {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let page = protocol::layout(&bus, &owner, &path, parent, showing).await?;
            Ok((page, watching))
        }));
    }

    pub fn can_back(&self) -> bool {
        self.stack.len() > 1
    }

    pub fn back(&mut self) {
        if self.can_back() {
            self.stack.pop();
            self.load(true);
        }
    }

    pub fn select(&mut self, index: usize) -> Result<Option<Call<'static, ()>>> {
        if self.read.is_some() {
            return Err(Feedback::Stale);
        }
        let (id, entry) = self.rows.get(index).ok_or(Feedback::Stale)?;
        if !entry.enabled || entry.separator {
            return Err(Feedback::Denied);
        }
        if entry.submenu {
            if self.stack.len() >= 8 || self.stack.contains(id) {
                return Err(Feedback::Denied);
            }
            self.stack.push(*id);
            self.load(true);
            return Ok(None);
        }
        let (bus, owner, path, id) = (
            self.bus.clone(),
            self.target.item.owner.clone(),
            self.path.clone(),
            *id,
        );
        Ok(Some(Box::pin(async move {
            protocol::click(&bus, &owner, &path, id).await
        })))
    }

    async fn next(&mut self) -> Result<bool> {
        let event = async {
            match &mut self.signals {
                Some(signals) => signals.recv().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            biased;
            result = reply(&mut self.read) => {
                self.read = None;
                let (page, watching) = result?;
                if watching.is_some() { self.signals = watching; }
                if self.again {
                    self.load(false);
                    return Ok(false);
                }
                self.rows = page.rows;
                self.revision = revision();
                Ok(true)
            }
            message = event => {
                // Ask the source for a replacement page even for property-only
                // updates. The delta can add or remove fields or hide a row.
                if matches!(message?.member().as_deref(), Some("LayoutUpdated" | "ItemsPropertiesUpdated")) {
                    if self.read.is_some() { self.again = true; }
                    else { self.load(false); }
                }
                Ok(false)
            }
        }
    }
}

pub(super) async fn change(menu: &mut Option<Menu>) -> Result<bool> {
    match menu {
        Some(menu) => menu.next().await,
        None => std::future::pending().await,
    }
}
