//! The server owns both live requests and inert history. Only the copied
//! display fields enter the UI. Sender identities and action keys stay here.
use super::{
    Command, Feedback, Notice, NoticeUrgency, NotificationConfig, NotificationsSnapshot, Request,
    Result, revision,
};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant, SystemTime},
};

#[derive(Default)]
pub(super) struct Submission {
    pub replace: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub default_action: bool,
    pub transient: bool,
    pub resident: bool,
    pub urgency: NoticeUrgency,
    pub timeout: i32,
}

struct Entry {
    view: Notice,
    sender: String,
    keys: Vec<String>,
    transient: bool,
    resident: bool,
    deadline: Option<(Instant, SystemTime)>,
}

#[derive(Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Reason {
    Expired = 1,
    Dismissed = 2,
    Withdrawn = 3,
    Other = 4,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Event {
    Action(String),
    Closed(Reason),
}

pub(super) struct Store {
    config: NotificationConfig,
    quiet: bool,
    entries: VecDeque<Entry>,
    popup: Option<(u32, Instant)>,
    pub revision: u64,
    pub events: Vec<(String, u32, Event)>,
}

impl Store {
    pub fn new(config: NotificationConfig) -> Self {
        Self {
            config,
            quiet: config.quiet,
            entries: VecDeque::new(),
            popup: None,
            revision: revision(),
            events: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> NotificationsSnapshot {
        NotificationsSnapshot {
            items: self.entries.iter().map(|row| row.view.clone()).collect(),
            quiet: self.quiet,
            popup: self.popup.map(|(id, _)| id),
        }
    }

    pub fn configure(&mut self, config: NotificationConfig, resumed: bool) {
        if config.quiet != self.config.quiet {
            self.quiet = config.quiet;
        }
        self.config = config;
        if resumed || self.quiet || !config.popups {
            self.popup = None;
        }
        if resumed {
            // CLOCK_MONOTONIC pauses during suspend. Rebase on resume only,
            // without letting wall clock adjustments extend a live request.
            let wall = SystemTime::now();
            let now = Instant::now();
            for row in &mut self.entries {
                if let Some((at, end)) = &mut row.deadline {
                    let remaining = end.duration_since(wall).unwrap_or_default();
                    if remaining < at.saturating_duration_since(now) {
                        *at = now + remaining;
                    }
                }
            }
            self.expire(now);
        }
        self.trim();
    }

    fn trim(&mut self) {
        while self.entries.len() > self.config.history_limit {
            let index = self
                .entries
                .iter()
                .rposition(|row| !row.view.active)
                .unwrap_or(self.entries.len() - 1);
            self.remove(index, Reason::Other);
        }
    }

    fn owned(&self, sender: &str, id: u32) -> Option<usize> {
        self.entries
            .iter()
            .position(|row| row.view.id == id && row.view.active && row.sender == sender)
    }

    fn allocate(&self) -> u32 {
        // Preserve monotonic IDs across config changes and bus reconnections.
        static NEXT: AtomicU32 = AtomicU32::new(1);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            if id != 0 && self.entries.iter().all(|row| row.view.id != id) {
                return id;
            }
        }
    }

    pub fn notify(&mut self, sender: String, input: Submission, now: Instant) -> Option<u32> {
        let id = if input.replace == 0 {
            self.allocate()
        } else {
            // A replacement is atomic. Do not close the old ID or accept an
            // action for an earlier revision of the same notification.
            let index = self.owned(&sender, input.replace)?;
            self.entries.remove(index);
            input.replace
        };
        let default = Duration::from_millis(u64::from(self.config.timeout_ms));
        let lifetime = match input.timeout {
            0 => None,
            -1 if input.urgency == NoticeUrgency::Critical || input.resident => None,
            -1 => Some(default),
            millis => Some(Duration::from_millis(millis as u64)),
        };
        let (keys, actions) = input.actions.into_iter().unzip();
        self.entries.push_front(Entry {
            view: Notice {
                id,
                urgency: input.urgency,
                app: input.app,
                summary: input.summary,
                body: input.body,
                time: chrono::Local::now().format("%H:%M").to_string(),
                active: true,
                actions,
                default_action: input.default_action,
            },
            keys,
            sender,
            transient: input.transient,
            resident: input.resident,
            deadline: lifetime.map(|duration| (now + duration, SystemTime::now() + duration)),
        });
        // Popups are short-lived even for non-expiring notices in the hub.
        self.popup = (!self.quiet && self.config.popups)
            .then_some((id, now + lifetime.map_or(default, |d| d.min(default))));
        self.trim();
        self.revision = revision();
        Some(id)
    }

    fn hide(&mut self, id: u32) {
        if self.popup.is_some_and(|(current, _)| current == id) {
            self.popup = None;
        }
    }

    fn remove(&mut self, index: usize, reason: Reason) {
        let Some(mut row) = self.entries.remove(index) else {
            return;
        };
        if row.view.active {
            self.hide(row.view.id);
            let keep = reason == Reason::Expired && !row.transient;
            self.events.push((
                std::mem::take(&mut row.sender),
                row.view.id,
                Event::Closed(reason),
            ));
            if keep {
                row.view.active = false;
                row.view.default_action = false;
                row.view.actions.clear();
                row.keys.clear();
                row.deadline = None;
                self.entries.insert(index, row);
            }
        }
        self.revision = revision();
    }

    pub fn withdraw(&mut self, sender: &str, id: u32) -> Option<()> {
        self.remove(self.owned(sender, id)?, Reason::Withdrawn);
        Some(())
    }

    pub fn clear(&mut self, dismissed: bool) {
        while !self.entries.is_empty() {
            self.remove(
                0,
                if dismissed {
                    Reason::Dismissed
                } else {
                    Reason::Other
                },
            );
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.entries
            .iter()
            .filter_map(|row| row.deadline.map(|(at, _)| at))
            .chain(self.popup.map(|(_, at)| at))
            .min()
    }

    pub fn expire(&mut self, now: Instant) {
        if self.popup.is_some_and(|(_, at)| at <= now) {
            self.popup = None;
        }
        for index in (0..self.entries.len()).rev() {
            if self.entries[index]
                .deadline
                .is_some_and(|(at, _)| at <= now)
            {
                self.remove(index, Reason::Expired);
            }
        }
    }

    pub fn command(&mut self, request: Request) -> Result<()> {
        if request.revision != self.revision {
            return Err(Feedback::Stale);
        }
        match request.command {
            Command::Quiet => {
                self.quiet = !self.quiet;
                self.popup = None;
            }
            Command::Clear => self.clear(true),
            Command::Dismiss(index) if index < self.entries.len() => {
                self.remove(index, Reason::Dismissed);
            }
            Command::InvokeNotice(index, action) => {
                let row = self
                    .entries
                    .get(index)
                    .filter(|row| row.view.active)
                    .ok_or(Feedback::Stale)?;
                let key = match action {
                    None if row.view.default_action => "default".into(),
                    None => return Err(Feedback::Stale),
                    Some(index) => row.keys.get(index).ok_or(Feedback::Stale)?.clone(),
                };
                self.events
                    .push((row.sender.clone(), row.view.id, Event::Action(key)));
                if row.resident {
                    self.hide(row.view.id);
                } else {
                    self.remove(index, Reason::Dismissed);
                }
            }
            _ => return Err(Feedback::Stale),
        }
        Ok(())
    }
}
