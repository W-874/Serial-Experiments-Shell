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
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use worker::Worker;
use zeroize::{Zeroize, Zeroizing};

const MIB: usize = 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

/// Only the heuristic for bare short numbers. Explicit sensitivity markers
/// and the separate text rules do not depend on this choice.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ShortNumberFilter {
    #[default]
    Strict,
    Otp,
    Off,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub privacy: bool,
    pub history_limit: usize,
    pub max_bytes: usize,
    pub filter_sensitive: bool,
    pub short_number_filter: ShortNumberFilter,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            privacy: false,
            history_limit: 50,
            max_bytes: 16 * MIB,
            filter_sensitive: true,
            short_number_filter: ShortNumberFilter::default(),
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

#[derive(Clone)]
enum Command {
    Select(u64),
    Remove(u64),
    Clear,
    Configure(Settings),
}

struct Snapshot {
    status: Status,
    items: Vec<Item>,
}

// Only the current worker owns the buffer contents. Joining it returns
// history to this slot before another connection may take it.
type Archive = Arc<std::sync::Mutex<Option<history::History>>>;
pub struct Client {
    archive: Archive,
    pub listening: bool,
    pub privacy: bool,
    pub status: Status,
    pub items: Vec<Item>,
    settings: Settings,
    ping: Ping,
    worker: Option<Worker>,
    retry_at: Option<Instant>,
    retry_delay: Duration,
    ready_since: Option<Instant>,
}

impl Client {
    pub fn start(settings: &Settings, ping: Ping) -> Result<Self> {
        settings.validate()?;
        let mut client = Self {
            archive: Arc::default(),
            listening: false,
            privacy: settings.privacy,
            status: Status::Disabled,
            items: Vec::new(),
            settings: settings.clone(),
            ping,
            worker: None,
            retry_at: None,
            retry_delay: Duration::from_secs(1),
            ready_since: None,
        };
        if !client.privacy && client.listen().is_err() {
            client.stop(Status::Unavailable, Instant::now());
        }
        Ok(client)
    }

    pub fn drain(&mut self) -> bool {
        let Some(snapshot) = self.worker.as_ref().and_then(Worker::take) else {
            return false;
        };
        let now = Instant::now();
        if snapshot.status == Status::Ready {
            self.ready_since.get_or_insert(now);
            self.status = Status::Ready;
            self.listening = true;
            self.items = snapshot.items;
        } else {
            self.stop(snapshot.status, now);
        }
        true
    }

    fn listen(&mut self) -> Result<()> {
        self.worker = Some(Worker::start(
            self.settings.clone(),
            self.archive.clone(),
            self.ping.clone(),
        )?);
        self.retry_at = None;
        self.status = Status::Loading;
        Ok(())
    }

    fn stop(&mut self, status: Status, now: Instant) {
        // Join before releasing previews. No transfer, command or snapshot
        // survives the old connection, including during the retry delay.
        self.worker = None;
        self.listening = false;
        self.items.clear();
        self.status = status;
        // A compositor which immediately finishes every device after setup
        // must not reset the backoff on every brief Ready transition.
        if self
            .ready_since
            .take()
            .is_some_and(|start| now.saturating_duration_since(start) >= Duration::from_secs(30))
            || self.privacy
        {
            self.retry_delay = Duration::from_secs(1);
        }
        self.retry_at = (status == Status::Unavailable && !self.privacy).then(|| {
            let at = now + self.retry_delay;
            self.retry_delay = (self.retry_delay * 2).min(Duration::from_secs(60));
            at
        });
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.retry_at
    }

    pub(crate) fn retry(&mut self, now: Instant) -> bool {
        if self.retry_at.is_some_and(|at| at <= now) {
            if self.listen().is_err() {
                self.stop(Status::Unavailable, now);
            }
            return true;
        }
        false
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

    pub(crate) fn configure(&mut self, settings: &Settings, privacy_changed: bool) {
        let pause = if privacy_changed {
            settings.privacy
        } else {
            self.privacy
        };
        self.settings = settings.clone();
        if pause != self.privacy && self.toggle_privacy().is_err() {
            self.stop(Status::Unavailable, Instant::now());
        }
        if let Some(worker) = &self.worker {
            if worker.send(Command::Configure(settings.clone())).is_err() {
                self.stop(Status::Unavailable, Instant::now());
            }
        } else if let Some(h) = self
            .archive
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            h.configure(settings.clone());
        }
    }
    pub fn toggle_privacy(&mut self) -> Result<()> {
        if self.privacy {
            // An explicit resume must not silently unpause on spawn failure.
            self.listen()?;
            self.privacy = false;
        } else {
            self.privacy = true;
            self.stop(Status::Disabled, Instant::now());
        }
        Ok(())
    }
}
