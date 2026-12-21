//! Opt-in Wayland clipboard history. The UI receives bounded previews and
//! opaque IDs. Only the capture worker holds the original transfer buffers.
mod history;
#[cfg(test)]
mod tests;
mod transfer;
mod wayland;
mod worker;

use crate::backend::{Artwork, Status};
use serde::Deserialize;
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::sync::Arc;
use worker::Worker;
use zeroize::{Zeroize, Zeroizing};

const MIB: usize = 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub privacy: bool,
    pub history_limit: usize,
    pub max_bytes: usize,
    pub filter_sensitive: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            privacy: false,
            history_limit: 50,
            max_bytes: 16 * MIB,
            filter_sensitive: true,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        if !(1..=200).contains(&self.history_limit) {
            return Err("clipboard.historyLimit must be 1..200");
        }
        if !(65536..=64 * MIB).contains(&self.max_bytes) {
            return Err("clipboard.maxBytes must be 65536..67108864");
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Item {
    pub id: u64,
    pub label: String,
    pub thumbnail: Option<Artwork>,
    search: Arc<Zeroizing<String>>,
}

impl Item {
    pub fn matches(&self, query: &str) -> bool {
        let needle = Zeroizing::new(
            query
                .chars()
                .take(256)
                .flat_map(char::to_lowercase)
                .collect::<String>(),
        );
        self.search.contains(needle.trim())
    }
}

impl Drop for Item {
    fn drop(&mut self) {
        self.label.zeroize();
    }
}

#[derive(Clone, Copy)]
enum Command {
    Select(u64),
    Remove(u64),
    Clear,
}

struct Snapshot {
    status: Status,
    items: Vec<Item>,
}

pub struct Client {
    pub listening: bool,
    pub privacy: bool,
    pub status: Status,
    pub items: Vec<Item>,
    settings: Settings,
    ping: Ping,
    worker: Option<Worker>,
}

impl Client {
    pub fn start(settings: &Settings, ping: Ping) -> Result<Self> {
        settings.validate()?;
        let mut client = Self {
            listening: false,
            privacy: true,
            status: Status::Disabled,
            items: Vec::new(),
            settings: settings.clone(),
            ping,
            worker: None,
        };
        if !settings.privacy {
            client.toggle_privacy()?;
        }
        Ok(client)
    }

    pub fn drain(&mut self) -> bool {
        let Some(snapshot) = self.worker.as_ref().and_then(Worker::take) else {
            return false;
        };
        self.status = snapshot.status;
        self.listening = snapshot.status == Status::Ready;
        self.items = snapshot.items;
        true
    }

    fn send(&self, command: Command) -> Result<()> {
        if !self.listening {
            return Err("剪贴板未启用");
        }
        if let Command::Select(id) | Command::Remove(id) = command
            && !self.items.iter().any(|item| item.id == id)
        {
            return Err("条目已失效");
        }
        self.worker.as_ref().ok_or("剪贴板未启用")?.send(command)
    }

    pub fn select(&mut self, id: u64) -> Result<()> {
        self.send(Command::Select(id))
    }

    pub fn remove(&mut self, id: u64) -> Result<()> {
        self.send(Command::Remove(id))
    }

    pub fn clear(&mut self) -> Result<()> {
        self.send(Command::Clear)
    }

    pub fn toggle_privacy(&mut self) -> Result<()> {
        if self.privacy {
            self.worker = Some(Worker::start(self.settings.clone(), self.ping.clone())?);
            self.status = Status::Loading;
            self.privacy = false;
        } else {
            // Stop capture before dropping the UI's final copy of the rows.
            self.worker = None;
            self.listening = false;
            self.items.clear();
            self.status = Status::Disabled;
            self.privacy = true;
        }
        Ok(())
    }
}
