//! The server owns both live requests and inert history. Only the copied
//! display fields enter the UI. Sender identities and action keys stay here.
use super::{
    Command, Feedback, Notice, NoticeUrgency, NotificationConfig, NotificationsSnapshot, Request,
    Result, revision,
};
use crate::launcher::NoticeApp;
use std::sync::Arc;
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant, SystemTime},
};

#[derive(Default)]
pub(super) struct Submission {
    pub replace: u32,
    pub icon_name: String,
    pub desktop_id: Option<String>,
    pub art: Option<crate::backend::Artwork>,
    pub progress: Option<u8>,
    pub action_icons: bool,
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

// Bound all retained data even if a sender never withdraws its requests.
// A user's history limit separately bounds *expired* entries.
pub(super) const MAX_ENTRIES: usize = 200;

struct Entry {
    view: Notice,
    desktop_id: Option<String>,
    app: Option<Arc<NoticeApp>>,
    held_for_actions: bool,
    resolved: bool,
    unread: bool,
    sender: String,
    keys: Vec<String>,
    transient: bool,
    resident: bool,
    paused: Option<Instant>,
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
    Activation(String),
    Closed(Reason),
}

pub(super) struct Store {
    config: NotificationConfig,
    quiet: bool,
    viewing: bool,
    entries: VecDeque<Entry>,
    popups: VecDeque<(u32, Instant)>,
    pub revision: u64,
    pub events: Vec<(String, u32, Event)>,
}

impl Store {
    pub fn new(config: NotificationConfig) -> Self {
        Self {
            config,
            quiet: config.quiet,
            viewing: false,
            entries: VecDeque::new(),
            popups: VecDeque::new(),
            revision: revision(),
            events: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> NotificationsSnapshot {
        NotificationsSnapshot {
            items: self.entries.iter().map(|row| row.view.clone()).collect(),
            quiet: self.quiet,
            unread: self.entries.iter().filter(|row| row.unread).count(),
            popups: self
                .popups
                .iter()
                .take(self.config.max_visible)
                .map(|p| p.0)
                .collect(),
        }
    }

    // A control-center button, an IPC reader and an actual history view
    // all subscribe to notifications. Only the last one marks them read.
    pub fn viewing(&mut self, viewing: bool) {
        self.viewing = viewing;
        if viewing {
            self.popups.clear();
            for row in &mut self.entries {
                row.unread = false;
            }
            self.balance(Instant::now());
        }
    }

    pub fn configure(&mut self, config: NotificationConfig, resumed: bool) {
        if config.quiet != self.config.quiet {
            self.quiet = config.quiet;
        }
        self.config = config;
        self.balance(Instant::now());
        if resumed || self.quiet || !config.popups {
            self.popups.clear();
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
        self.trim(Instant::now());
    }

    fn trim(&mut self, now: Instant) {
        let before = self.entries.len();
        let mut remaining = self.config.history_limit;
        self.entries.retain(|row| {
            if row.view.active {
                return true;
            }
            if remaining == 0 {
                return false;
            }
            remaining -= 1;
            true
        });
        if before != self.entries.len() {
            self.revision = revision();
        }
        if self.entries.len() > MAX_ENTRIES {
            let index = self
                .entries
                .iter()
                .rposition(|row| !row.view.active)
                .unwrap_or(self.entries.len() - 1);
            self.remove(index, Reason::Other);
        }
        self.balance(now);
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
        let mut position = 0;
        let id = if input.replace == 0 {
            self.allocate()
        } else {
            // A replacement is atomic. Do not close the old ID or accept an
            // action for an earlier revision of the same notification.
            let index = self.owned(&sender, input.replace)?;
            position = index;
            self.entries.remove(index);
            input.replace
        };
        let default = Duration::from_millis(u64::from(self.config.timeout_ms));
        // The popup deadline limits screen time. Keep a live action in
        // history unless its sender requested expiry or a transient card.
        let held_for_actions = input.timeout == -1
            && !input.transient
            && !input.resident
            && input.urgency != NoticeUrgency::Critical
            && (input.default_action || !input.actions.is_empty());
        let lifetime = match input.timeout {
            0 => None,
            -1 if input.urgency == NoticeUrgency::Critical
                || input.resident
                || held_for_actions =>
            {
                None
            }
            -1 => Some(default),
            millis => Some(Duration::from_millis(millis as u64)),
        };
        let action_icons = if input.action_icons {
            input
                .actions
                .iter()
                .map(|(k, _)| crate::icons::theme_name(k).unwrap_or_default().to_owned())
                .collect()
        } else {
            vec![]
        };
        let (keys, actions) = input.actions.into_iter().unzip();
        self.entries.insert(
            position,
            Entry {
                paused: None,
                held_for_actions,
                resolved: false,
                desktop_id: input.desktop_id,
                app: None,
                unread: !self.viewing,
                view: Notice {
                    art: input.art,
                    action_art: vec![],
                    id,
                    generation: revision() as usize,
                    icon_name: input.icon_name,
                    action_icons,
                    progress: input.progress,
                    urgency: input.urgency,
                    app: input.app,
                    summary: input.summary,
                    body: input.body,
                    time: chrono::Local::now().format("%H:%M").to_string(),
                    active: true,
                    actions,
                    default_action: input.default_action,
                    can_open_app: false,
                },
                keys,
                sender,
                transient: input.transient,
                resident: input.resident,
                deadline: lifetime.map(|duration| (now + duration, SystemTime::now() + duration)),
            },
        );
        // Popups are short-lived even for non-expiring notices in the hub.
        if !self.viewing && !self.quiet && self.config.popups {
            let end = now + lifetime.map_or(default, |d| d.min(default));
            if let Some(p) = self.popups.iter_mut().find(|p| p.0 == id) {
                p.1 = end
            } else {
                self.popups.push_back((id, end));
            }
        }
        self.trim(now);
        self.revision = revision();
        Some(id)
    }

    fn hide(&mut self, id: u32) {
        self.popups.retain(|p| p.0 != id);
    }

    // Deadlines stay relative to the time the user could actually see the card.
    fn balance(&mut self, now: Instant) {
        let slots = self
            .config
            .max_visible
            .min(self.config.slots.unwrap_or(usize::MAX));
        for row in &mut self.entries {
            let index = self.popups.iter().position(|p| p.0 == row.view.id);
            let pause = index.is_some_and(|i| i >= slots)
                || self.config.hovered == Some(row.view.generation);
            if pause {
                row.paused.get_or_insert(now);
            } else if let Some(at) = row.paused.take() {
                let elapsed = now.saturating_duration_since(at);
                if let Some((due, wall)) = &mut row.deadline {
                    *due += elapsed;
                    *wall += elapsed;
                }
                if let Some(i) = index {
                    self.popups[i].1 += elapsed;
                }
            }
        }
    }

    // Only one lookup runs at a time. A replacement or expiry while it
    // runs changes generation, so the next pass can retry the new card.
    pub fn next_lookup(&self) -> Option<(usize, Vec<String>, Option<String>)> {
        let row = self.entries.iter().find(|r| {
            !r.resolved
                && (r.desktop_id.is_some()
                    || !r.view.icon_name.is_empty()
                    || !r.view.action_icons.is_empty())
        })?;
        let names = std::iter::once(row.view.icon_name.clone())
            .chain(row.view.action_icons.iter().cloned())
            .collect();
        Some((row.view.generation, names, row.desktop_id.clone()))
    }

    pub fn app(&self, generation: usize) -> Option<Arc<NoticeApp>> {
        self.entries
            .iter()
            .find(|r| r.view.generation == generation)?
            .app
            .clone()
    }

    pub fn opened(&mut self, generation: usize) {
        if let Some(row) = self
            .entries
            .iter_mut()
            .find(|r| r.view.generation == generation)
        {
            row.unread = false;
            let id = row.view.id;
            self.hide(id);
            self.balance(Instant::now());
        }
    }

    pub fn resolved(
        &mut self,
        generation: usize,
        images: Vec<Option<crate::backend::Artwork>>,
        app: Option<NoticeApp>,
    ) -> bool {
        if let Some(row) = self
            .entries
            .iter_mut()
            .find(|r| r.view.generation == generation)
        {
            row.resolved = true;
            if row.desktop_id.take().is_some() {
                row.app = app.map(Arc::new);
                row.view.can_open_app = row.app.is_some();
                if row.view.can_open_app {
                    self.revision = revision();
                }
            }
            let mut icons = images.into_iter();
            if row.view.art.is_none() {
                row.view.art = icons.next().flatten()
            } else {
                icons.next();
            }
            row.view.action_art = icons.collect();
            return true;
        }
        false
    }
    pub fn departed(&mut self, sender: &str) -> bool {
        let mut changed = false;
        for row in &mut self.entries {
            if row.sender == sender && (row.view.default_action || !row.keys.is_empty()) {
                if row.held_for_actions {
                    let timeout = Duration::from_millis(self.config.timeout_ms.into());
                    row.deadline = Some((Instant::now() + timeout, SystemTime::now() + timeout));
                    row.held_for_actions = false;
                }
                row.keys.clear();
                row.view.default_action = false;
                row.view.actions.clear();
                row.view.action_icons.clear();
                row.view.action_art.clear();
                row.view.generation = revision() as usize;
                changed = true;
            }
        }
        if changed {
            self.revision = revision();
        }
        changed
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
                row.view.generation = revision() as usize;
                row.view.action_icons.clear();
                row.view.action_art.clear();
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
        self.balance(Instant::now());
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
            .filter(|row| row.paused.is_none())
            .filter_map(|row| {
                let popup = self.popups.iter().find(|p| p.0 == row.view.id).map(|p| p.1);
                popup.into_iter().chain(row.deadline.map(|d| d.0)).min()
            })
            .min()
    }

    pub fn expire(&mut self, now: Instant) {
        self.popups.retain(|(id, end)| {
            *end > now
                || self
                    .entries
                    .iter()
                    .any(|r| r.view.id == *id && r.paused.is_some())
        });
        for index in (0..self.entries.len()).rev() {
            if self.entries[index].paused.is_none()
                && self.entries[index]
                    .deadline
                    .is_some_and(|(at, _)| at <= now)
            {
                self.remove(index, Reason::Expired);
            }
        }
        self.trim(now);
    }

    pub fn command(&mut self, request: Request) -> Result<()> {
        let index = |token| {
            self.entries
                .iter()
                .position(|row| row.view.generation == token)
                .ok_or(Feedback::Stale)
        };
        match request.command {
            Command::Quiet | Command::Clear if request.revision != self.revision => {
                return Err(Feedback::Stale);
            }
            Command::Quiet => {
                self.quiet = !self.quiet;
                self.popups.clear();
            }
            Command::Clear => self.clear(true),
            Command::Dismiss(token) => {
                let index = index(token)?;
                self.remove(index, Reason::Dismissed);
            }
            Command::InvokeNotice(token, action) => {
                let index = index(token)?;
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
        self.balance(Instant::now());
        Ok(())
    }
}
