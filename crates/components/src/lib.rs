//! Public, transport-independent contract for the two list components in Phase 1.
//! A session belongs to one extension, not one output. The host owns all styling.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{Duration, Instant};

pub const MAX_FRAME: usize = 16 * 1024;
pub const MAX_ITEMS: usize = 32;
pub const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub v: u8,
    #[serde(rename = "type")]
    pub kind: SnapshotKind,
    pub id: String,
    pub rev: u64,
    pub icon: String,
    pub label: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SnapshotKind {
    Snapshot,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Item {
    Toggle {
        label: String,
        value: bool,
        action: String,
    },
    Device {
        label: String,
        detail: String,
        action: String,
    },
}

impl Item {
    pub fn action(&self) -> &str {
        match self {
            Self::Toggle { action, .. } | Self::Device { action, .. } => action,
        }
    }
    pub fn label(&self) -> &str {
        match self {
            Self::Toggle { label, .. } | Self::Device { label, .. } => label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub v: u8,
    #[serde(rename = "type")]
    kind: &'static str,
    pub id: String,
    pub rev: u64,
    pub request_id: String,
    pub action: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidFrame,
    Stale,
    NotShown,
    Busy,
}

fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)
}

fn identifier(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_:.".contains(&c))
}

impl Snapshot {
    fn parse(bytes: &[u8], id: &str) -> Option<Self> {
        if bytes.len() > MAX_FRAME {
            return None;
        }
        let frame: Self = serde_json::from_slice(bytes).ok()?;
        let mut seen = HashSet::new();
        if frame.v != 1
            || frame.id != id
            || !identifier(&frame.id)
            || frame.rev == 0
            || !identifier(&frame.icon)
            || !valid_text(&frame.label)
            || frame.items.len() > MAX_ITEMS
            || !frame.items.iter().all(|it| {
                valid_text(it.label())
                    && identifier(it.action())
                    && seen.insert(it.action())
                    && !matches!(it, Item::Device { detail, .. } if !valid_text(detail))
            })
        {
            return None;
        }
        Some(frame)
    }
}

#[derive(Debug)]
pub struct Session {
    id: String,
    generation: u64,
    serial: u64,
    last: Option<Snapshot>,
    live: bool,
    pending: Option<(Action, Instant)>,
}

impl Session {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            generation: 1,
            serial: 0,
            last: None,
            live: false,
            pending: None,
        }
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn reconnect(&mut self) -> u64 {
        self.generation += 1;
        self.live = false;
        self.last = None;
        self.cancel();
        self.generation
    }
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.last.as_ref()
    }
    pub fn live(&self) -> bool {
        self.live
    }
    pub fn receive(&mut self, generation: u64, bytes: &[u8]) -> Result<(), Error> {
        if self.generation != generation {
            return Err(Error::Stale);
        }
        let Some(frame) = Snapshot::parse(bytes, &self.id) else {
            self.live = false;
            self.cancel();
            return Err(Error::InvalidFrame);
        };
        if self.last.as_ref().is_some_and(|old| old.rev >= frame.rev) {
            return Err(Error::Stale);
        }
        self.cancel();
        self.last = Some(frame);
        self.live = true;
        Ok(())
    }
    /// Require a token taken from the actual rendered row, even for in-process actions.
    pub fn select(
        &mut self,
        generation: u64,
        rev: u64,
        action: &str,
        now: Instant,
    ) -> Result<Action, Error> {
        let frame = self.last.as_ref().ok_or(Error::Stale)?;
        if !self.live || generation != self.generation || rev != frame.rev {
            return Err(Error::Stale);
        }
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if !frame.items.iter().any(|it| it.action() == action) {
            return Err(Error::NotShown);
        }
        self.serial += 1;
        let request = Action {
            v: 1,
            kind: "action",
            id: self.id.clone(),
            rev,
            request_id: format!("r{}", self.serial),
            action: action.into(),
        };
        self.pending = Some((request.clone(), now + TIMEOUT));
        Ok(request)
    }
    pub fn pending(&self) -> Option<&Action> {
        self.pending.as_ref().map(|(act, _)| act)
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|(_, end)| *end)
    }
    pub fn expire(&mut self, now: Instant) -> bool {
        self.deadline().is_some_and(|end| now >= end) && self.cancel()
    }
    pub fn cancel(&mut self) -> bool {
        self.pending.take().is_some()
    }
    pub fn acknowledge(
        &mut self,
        generation: u64,
        request_id: &str,
        now: Instant,
    ) -> Result<Action, Error> {
        if generation != self.generation
            || self.expire(now)
            || self
                .pending()
                .is_none_or(|act| act.request_id != request_id)
        {
            return Err(Error::Stale);
        }
        Ok(self.pending.take().expect("matching pending request").0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SNAPSHOT: &[u8] = include_bytes!("../../../fixtures/nearby.json");

    fn loaded() -> Session {
        let mut s = Session::new("nearby");
        s.receive(s.generation(), SNAPSHOT).unwrap();
        s
    }
    #[test]
    fn matches_handoff_and_ignores_duplicate_or_cancelled_actions() {
        let mut s = loaded();
        let now = Instant::now();
        let select = |s: &mut Session| s.select(1, 1, "select:p1", now);
        assert_eq!(s.select(1, 1, "select:p3", now), Err(Error::NotShown));
        let request = select(&mut s).unwrap();
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            include_str!("../../../fixtures/action.json").trim()
        );
        assert_eq!(select(&mut s), Err(Error::Busy));
        assert_eq!(s.acknowledge(1, "r2", now), Err(Error::Stale));
        assert!(s.cancel());
        assert_eq!(s.acknowledge(1, "r1", now), Err(Error::Stale));
        let request = select(&mut s).unwrap();
        assert_eq!(s.acknowledge(1, "r2", now), Ok(request));
    }
    #[test]
    fn timeouts_reconnect_and_out_of_order_replies() {
        let mut s = loaded();
        let now = Instant::now();
        s.select(1, 1, "visibility", now).unwrap();
        assert!(!s.expire(now));
        assert_eq!(s.acknowledge(1, "r1", now + TIMEOUT), Err(Error::Stale));
        assert!(s.pending().is_none());
        s.select(1, 1, "visibility", now).unwrap();
        s.reconnect();
        s.receive(2, SNAPSHOT).unwrap();
        assert_eq!(s.receive(1, b"bad"), Err(Error::Stale));
        assert_eq!(s.select(1, 1, "select:p1", now), Err(Error::Stale));
        s.select(2, 1, "select:p1", now).unwrap();
        assert_eq!(s.acknowledge(1, "r2", now), Err(Error::Stale));
        assert_eq!(s.receive(2, SNAPSHOT), Err(Error::Stale));
        assert_eq!(s.pending().unwrap().request_id, "r3");
    }
    #[test]
    fn invalid_frame_keeps_last_display_but_revokes_actions() {
        let mut s = loaded();
        let mut frame = s.snapshot().unwrap().clone();
        let original = frame.clone();
        frame.rev += 1;
        for invalid in [
            vec![0; MAX_FRAME + 1],
            b"{}".to_vec(),
            b"invalid".to_vec(),
            serde_json::to_vec(&Snapshot {
                v: 2,
                ..frame.clone()
            })
            .unwrap(),
            serde_json::to_vec(&Snapshot {
                items: vec![frame.items[0].clone(); MAX_ITEMS + 1],
                ..frame.clone()
            })
            .unwrap(),
            serde_json::to_vec(&Snapshot {
                items: vec![frame.items[0].clone(); 2],
                ..frame.clone()
            })
            .unwrap(),
            String::from_utf8_lossy(SNAPSHOT)
                .replace("select:p1", "exec rm")
                .into_bytes(),
            String::from_utf8_lossy(SNAPSHOT)
                .replace("toggle", "script")
                .into_bytes(),
            String::from_utf8_lossy(SNAPSHOT)
                .replace("nearby", "other")
                .into_bytes(),
        ] {
            assert_eq!(s.receive(1, &invalid), Err(Error::InvalidFrame));
            assert_eq!(s.snapshot(), Some(&original));
            assert_eq!(
                s.select(1, 1, "visibility", Instant::now()),
                Err(Error::Stale)
            );
        }
        s.receive(1, &serde_json::to_vec(&frame).unwrap()).unwrap();
        assert!(s.live());
        assert_eq!(
            s.select(1, 1, "visibility", Instant::now()),
            Err(Error::Stale)
        );
    }
}
