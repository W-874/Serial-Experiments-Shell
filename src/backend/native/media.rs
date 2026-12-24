//! One MPRIS registry per visible hub, shared across outputs. All queries and
//! commands target unique owners. A replacement never receives an old command.
mod protocol;

use super::{
    Bus, Request, Result, Service, Signals,
    bus::{DBUS, DBUS_PATH, PROPS},
    revision,
};
use crate::backend::{Command, Feedback, MediaEmpty, MediaSnapshot, Status, label};
use dbus::Message;
use protocol::{Changes, Identity, Mode, Playback, Update};
use std::{
    collections::BTreeMap,
    future::{Future, pending},
    pin::Pin,
    time::{Duration, Instant},
};
use tokio::task::{AbortHandle, JoinSet};

const ROOT: &str = "org.mpris.MediaPlayer2";
const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";
const MAX_NAMES: usize = 32;
const MIN_READ_INTERVAL: Duration = Duration::from_millis(350);
const STARTUP_RETRIES: [u64; 3] = [350, 500, 1500];

enum Reply {
    Identity {
        owner: String,
        token: u64,
        name: Option<String>,
    },
    Due {
        owner: String,
        token: u64,
    },
    Read {
        owner: String,
        token: u64,
        result: Result<Box<Playback>>,
    },
}

enum Step {
    Waiting,
    Fetch { changes: Box<Changes>, again: bool },
    Invalidated,
}

struct Reading {
    token: u64,
    task: AbortHandle,
    step: Step,
}

impl Reading {
    fn changes(&mut self) -> Option<&mut Changes> {
        match &mut self.step {
            Step::Fetch { changes, .. } => Some(changes),
            _ => None,
        }
    }
}

struct Pending {
    send: Pin<Box<dyn Future<Output = Result<()>>>>,
    command: Command,
    mode: Mode,
    started: bool,
    confirmed: bool,
    latest: Option<Request>,
}

async fn command_reply(command: &mut Option<Pending>) -> Result<()> {
    match command {
        Some(command) => {
            command.started = true;
            command.send.as_mut().await
        }
        None => pending().await,
    }
}

enum Change {
    Ignore,
    Publish,
    Refresh,
}

#[derive(Default)]
struct Player {
    // Several aliases on the same connection export only one MPRIS object.
    names: Vec<String>,
    identity: String,
    identity_task: Option<(u64, AbortHandle)>,
    state: Option<Box<Playback>>,
    error: Option<Feedback>,
    active: Option<Instant>,
    track_revision: u64,
    reading: Option<Reading>,
    next_read: Option<Instant>,
    retries: usize,
}

impl Player {
    fn identify(&mut self, bus: &Bus, owner: &str, jobs: &mut JoinSet<Reply>) {
        // A missing or slow optional label must never delay usable playback.
        let token = revision();
        let bus = bus.clone();
        let owner = owner.to_owned();
        let task = jobs.spawn_local(async move {
            let result: Result<Identity> = bus
                .call(&owner, PATH, PROPS, "Get", (ROOT, "Identity"))
                .await;
            let name = result.ok().map(|name| name.0).filter(|s| !s.is_empty());
            Reply::Identity { owner, token, name }
        });
        self.identity_task = Some((token, task));
    }

    fn refresh(&mut self, bus: &Bus, owner: &str, jobs: &mut JoinSet<Reply>) {
        if let Some(reading) = &mut self.reading {
            // A command completed during an earlier read. Confirm once after
            // it, even if several more commands arrive in the meantime.
            if let Step::Fetch { again, .. } = &mut reading.step {
                *again = true;
            }
            return;
        }
        let token = revision();
        let owner = owner.to_owned();
        let now = Instant::now();
        if let Some(at) = self.next_read
            && at > now
        {
            // Only create a timer in response to demand. No periodic reads
            // remain once the player stops changing.
            let task = jobs.spawn_local(async move {
                tokio::time::sleep_until(at.into()).await;
                Reply::Due { owner, token }
            });
            self.reading = Some(Reading {
                token,
                task,
                step: Step::Waiting,
            });
            return;
        }
        self.next_read = Some(now + MIN_READ_INTERVAL);
        let bus = bus.clone();
        let task = jobs.spawn_local(async move {
            let result = Playback::read(&bus, &owner).await.map(Box::new);
            Reply::Read {
                owner,
                token,
                result,
            }
        });
        let step = Step::Fetch {
            changes: Box::default(),
            again: false,
        };
        self.reading = Some(Reading { token, task, step });
    }

    fn take_step(&mut self, token: u64) -> Option<Step> {
        if self.reading.as_ref()?.token != token {
            return None;
        }
        self.reading.take().map(|r| r.step)
    }

    fn seeked(&mut self, us: i64) {
        let now = Instant::now();
        if let Some(state) = &mut self.state {
            state.seeked(us, now);
        }
        if let Some(changes) = self.reading.as_mut().and_then(Reading::changes) {
            changes.seeked(us, now);
        }
    }

    // Apply signals without polling. Re-calibrate the timeline on track or
    // playback changes, and re-read values a service explicitly invalidated.
    fn change(&mut self, update: Update) -> Change {
        if update.invalid {
            if let Some(reading) = &mut self.reading
                && matches!(reading.step, Step::Fetch { .. })
            {
                // A pending GetAll may still contain withdrawn metadata.
                // Only a new read after this invalidation is authoritative.
                reading.step = Step::Invalidated;
            }
            self.state = None;
            self.track_revision = revision();
            return Change::Refresh;
        }
        if !update.changed {
            if let Some(us) = update.position {
                self.seeked(us);
                return Change::Publish;
            }
            return Change::Ignore;
        }
        let now = Instant::now();
        if let Some(changes) = self.reading.as_mut().and_then(Reading::changes) {
            changes.record(&update, self.state.as_deref(), now);
        }
        let Some(state) = self.state.as_mut() else {
            return if self.reading.is_some() {
                Change::Ignore
            } else {
                Change::Refresh
            };
        };
        let old = state.mode;
        let missing_position = update.position.is_none();
        let replaced = state.update(update, now);
        if replaced {
            self.track_revision = revision();
        }
        if (state.mode == Mode::Playing || old == Mode::Playing) && (replaced || state.mode != old)
        {
            self.active = Some(now);
        }
        if self.reading.is_none()
            && (replaced || old != state.mode)
            && missing_position
            && state.has_track()
        {
            Change::Refresh
        } else {
            Change::Publish
        }
    }

    fn complete(&mut self, result: Result<Box<Playback>>, changes: Changes) -> bool {
        match result {
            Err(error) => {
                // Some players acquire their name before exporting the object.
                if self.state.is_none()
                    && matches!(error, Feedback::Failed | Feedback::Stale)
                    && let Some(ms) = STARTUP_RETRIES.get(self.retries)
                {
                    self.next_read = Some(Instant::now() + Duration::from_millis(*ms));
                    self.retries += 1;
                    return true;
                }
                self.state = None;
                self.error = Some(error);
                false
            }
            Ok(mut state) => {
                let calibrate = changes.apply(&mut state);
                // A player may announce CanSeek before its decoder supplies
                // the duration or track ID. Publish playback immediately and
                // allow one rate-limited follow-up, even for a live stream.
                let opening = self.state.is_none() && state.missing_seek_metadata();
                if let Some(old) = &self.state {
                    let replaced = !old.same_track(&state);
                    if replaced {
                        self.track_revision = revision();
                    }
                    if state.mode == Mode::Playing && (replaced || old.mode != state.mode) {
                        self.active = Some(Instant::now());
                    }
                }
                self.state = Some(state);
                self.error = None;
                self.retries = 0;
                calibrate || opening
            }
        }
    }
}

#[derive(Default)]
struct Registry {
    players: BTreeMap<String, Player>,
    pinned: Option<String>,
    last_player_exited: bool,
    target: Option<u64>,
    revision: u64,
    feedback: Feedback,
    pending: Option<Pending>,
    // Dropping the set aborts all outstanding bus calls on close or resume.
    jobs: JoinSet<Reply>,
}

impl Registry {
    async fn discover(&mut self, bus: &Bus) -> Result<()> {
        // The supervisor has already installed all three matches. Changes
        // racing this initial list will be processed in bus order afterwards.
        let (names,): (Vec<String>,) = bus.call(DBUS, DBUS_PATH, DBUS, "ListNames", ()).await?;
        for name in names
            .into_iter()
            .filter(|n| n.starts_with(PREFIX))
            .take(MAX_NAMES)
        {
            if let Some(owner) = bus.owner(&name).await? {
                self.register(bus, name, owner, None);
            }
        }
        Ok(())
    }

    fn register(&mut self, bus: &Bus, name: String, owner: String, active: Option<Instant>) {
        if !owner.starts_with(':')
            || self.players.values().map(|p| p.names.len()).sum::<usize>() >= MAX_NAMES
            || self.players.values().any(|p| p.names.contains(&name))
        {
            return;
        }
        if let Some(p) = self.players.get_mut(&owner) {
            p.names.push(name);
            return;
        }
        let mut player = Player {
            identity: label(name.trim_start_matches(PREFIX)),
            names: vec![name],
            active,
            track_revision: revision(),
            ..Default::default()
        };
        player.identify(bus, &owner, &mut self.jobs);
        player.refresh(bus, &owner, &mut self.jobs);
        self.players.insert(owner, player);
    }

    fn remove(&mut self, name: &str, owner: &str) {
        let Some(p) = self.players.get_mut(owner) else {
            return;
        };
        p.names.retain(|n| n != name);
        if !p.names.is_empty() {
            return;
        }
        if let Some(reading) = p.reading.take() {
            reading.task.abort();
        }
        if let Some((_, task)) = p.identity_task.take() {
            task.abort();
        }
        self.players.remove(owner);
        self.last_player_exited = self.players.is_empty();
        if self.pinned.as_deref() == Some(owner) {
            self.pinned = None;
        }
    }

    fn signal(&mut self, bus: &Bus, msg: Message) -> bool {
        let (Some(sender), Some(path), Some(iface), Some(member)) =
            (msg.sender(), msg.path(), msg.interface(), msg.member())
        else {
            return false;
        };
        if (&*sender, &*path, &*iface, &*member) == (DBUS, DBUS_PATH, DBUS, "NameOwnerChanged") {
            if let Ok((name, old, new)) = msg.read3::<String, String, String>()
                && name.starts_with(PREFIX)
            {
                self.remove(&name, &old);
                self.register(bus, name, new, Some(Instant::now()));
                return true;
            }
            return false;
        }
        let Some(p) = self.players.get_mut(&*sender) else {
            return false;
        };
        match (&*path, &*iface, &*member) {
            (PATH, PLAYER, "Seeked") => {
                if let Ok(us) = msg.read1::<i64>() {
                    p.seeked(us);
                    if self.target == Some(p.track_revision)
                        && let Some(pending) = &mut self.pending
                        && pending.started
                        && matches!(pending.command, Command::Seek(_))
                    {
                        pending.confirmed = true;
                    }
                    return true;
                }
            }
            (PATH, PROPS, "PropertiesChanged") => {
                if let Some(update) = Update::from_signal(&msg) {
                    match p.change(update) {
                        Change::Ignore => return false,
                        Change::Publish => (),
                        Change::Refresh => p.refresh(bus, &sender, &mut self.jobs),
                    }
                    return true;
                }
            }
            _ => (),
        }
        false
    }

    fn candidates(&self) -> impl Iterator<Item = (&str, &Player, &Playback)> {
        self.players.iter().filter_map(|(owner, player)| {
            let state = player.state.as_deref()?;
            state.has_track().then_some((owner.as_str(), player, state))
        })
    }

    fn selected(&self) -> Option<(&str, &Player, &Playback)> {
        self.candidates().max_by_key(|(owner, p, state)| {
            (Some(*owner) == self.pinned.as_deref(), state.mode, p.active)
        })
    }

    fn cycle(&mut self) {
        let Some((current, ..)) = self.selected() else {
            return;
        };
        let next = self
            .candidates()
            .map(|(owner, ..)| owner)
            .find(|&owner| owner > current)
            .or_else(|| self.candidates().next().map(|(owner, ..)| owner));
        if let Some(next) = next
            && next != current
        {
            self.pinned = Some(next.to_owned());
        }
    }

    fn snapshot(&mut self, read_only: bool) -> (Status, MediaSnapshot, Feedback) {
        // A confirmed stop without a track releases the selection. A
        // metadata reread is transient and should not forget the choice.
        if self
            .pinned
            .as_ref()
            .and_then(|id| self.players.get(id))
            .is_some_and(|p| p.error.is_some() || p.state.as_ref().is_some_and(|s| !s.has_track()))
        {
            self.pinned = None;
        }
        let count = self.candidates().count();
        // A track revision is unique across owners and acquisitions. Roster
        // changes alone must not cancel a drag or reload the selected cover.
        let target = self.selected().map(|(_, p, _)| p.track_revision);
        if self.revision == 0 || target != self.target {
            self.revision = revision();
            self.target = target;
            self.feedback = Feedback::Idle;
            self.pending = None;
        }
        if let Some((_, p, state)) = self.selected() {
            let mode = state.mode;
            let revoked = self.pending.as_ref().is_some_and(|pending| {
                read_only || (!pending.started && state.action(pending.command, read_only).is_err())
            });
            let mut data = state.snapshot(&p.identity, count, read_only);
            data.pinned = self.pinned.is_some();
            if revoked {
                self.pending = None;
                self.feedback = Feedback::Denied;
            } else if let Some(pending) = &mut self.pending
                && pending.command == Command::PlayPause
                && pending.mode != mode
            {
                if pending.started {
                    // The change already triggered any necessary position
                    // calibration. Avoid a second GetAll on acknowledgement.
                    pending.confirmed = true;
                } else {
                    self.pending = None;
                    self.feedback = Feedback::Stale;
                }
            }
            return (Status::Ready, data, self.feedback);
        }
        let (status, feedback) = if self.players.values().any(|p| p.reading.is_some()) {
            (Status::Loading, Feedback::Idle)
        } else if let Some(error) = self.players.values().find_map(|p| p.error) {
            (Status::Error, error)
        } else {
            (Status::Unavailable, Feedback::Idle)
        };
        let empty = (status == Status::Unavailable).then_some(if !self.players.is_empty() {
            MediaEmpty::Idle
        } else if self.last_player_exited {
            MediaEmpty::Exited
        } else {
            MediaEmpty::NoPlayer
        });
        (
            status,
            MediaSnapshot {
                empty,
                ..Default::default()
            },
            feedback,
        )
    }

    fn command(&mut self, bus: &Bus, req: Request, read_only: bool) {
        if req.revision != self.revision {
            if self.pending.is_none() {
                self.feedback = Feedback::Stale;
            }
            return;
        }
        match req.command {
            Command::CyclePlayer => return self.cycle(),
            Command::AutoPlayer => {
                self.pinned = None;
                return;
            }
            _ => {}
        }
        if req.command == Command::Cancel(crate::config::Module::Media) {
            if self.pending.take().is_some() {
                self.feedback = Feedback::Cancelled;
            }
            return;
        }
        if let Some(pending) = &mut self.pending {
            if matches!(
                (pending.command, req.command),
                (Command::Seek(_), Command::Seek(_))
            ) {
                pending.latest = Some(req);
            }
            return;
        }
        let Some((owner, _, state)) = self.selected() else {
            return;
        };
        let action = match state.action(req.command, read_only) {
            Ok(action) => action,
            Err(error) => {
                self.feedback = error;
                return;
            }
        };
        let owner = owner.to_owned();
        let mode = state.mode;
        let bus = bus.clone();
        let seek = matches!(req.command, Command::Seek(_));
        // Poll writes in the same biased select as ownership and track
        // changes. Dropping this future cancels a queued send as well as
        // the reply waiter. No independent write task can outlive the target.
        let send = Box::pin(async move {
            let result = action.send(&bus, &owner).await;
            // Bound drag traffic even if a local service acks immediately.
            // New positions coalesce into the most recent request.
            if seek && result.is_ok() {
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
            result
        });
        self.pending = Some(Pending {
            send,
            command: req.command,
            mode,
            started: false,
            confirmed: false,
            latest: None,
        });
        self.feedback = Feedback::Applying;
    }

    fn reply(&mut self, bus: &Bus, result: Reply) {
        match result {
            Reply::Identity { owner, token, name } => {
                let Some(p) = self.players.get_mut(&owner) else {
                    return;
                };
                if p.identity_task.as_ref().is_some_and(|(id, _)| *id == token) {
                    p.identity_task = None;
                    if let Some(name) = name {
                        p.identity = name;
                    }
                }
            }
            Reply::Due { owner, token } => {
                if let Some(p) = self.players.get_mut(&owner)
                    && let Some(Step::Waiting) = p.take_step(token)
                {
                    p.refresh(bus, &owner, &mut self.jobs);
                }
            }
            Reply::Read {
                owner,
                token,
                result,
            } => {
                let Some(p) = self.players.get_mut(&owner) else {
                    return;
                };
                let refresh = match p.take_step(token) {
                    Some(Step::Invalidated) => true,
                    Some(Step::Fetch { changes, again }) => p.complete(result, *changes) || again,
                    _ => return,
                };
                if refresh {
                    p.refresh(bus, &owner, &mut self.jobs);
                }
            }
        }
    }

    fn sent(&mut self, bus: &Bus, result: Result<()>, read_only: bool) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if let Err(error) = result {
            self.feedback = error;
        } else if let Some(req) = pending.latest {
            self.command(bus, req, read_only);
        } else {
            self.feedback = Feedback::Success;
            // No optimistic mutation. Some services don't signal a no-op
            // or a seek. Obtain one authoritative confirmation in that case.
            if !pending.confirmed
                && let Some(owner) = self.selected().map(|(o, ..)| o.to_owned())
                && let Some(p) = self.players.get_mut(&owner)
            {
                p.refresh(bus, &owner, &mut self.jobs);
            }
        }
    }
}

pub(super) async fn run(
    service: &mut Service<MediaSnapshot>,
    bus: &Bus,
    _owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let mut settings = *service.settings.borrow_and_update();
    let mut registry = Registry::default();
    registry.discover(bus).await?;
    let mut publish = true;
    let mut shortcut: Option<(u64, String)> = None;
    let mut reply = None;
    loop {
        if publish {
            let skipping = registry
                .pending
                .as_ref()
                .is_some_and(|p| p.started && matches!(p.command, Command::Skip(_)));
            let (status, snapshot, feedback) = registry.snapshot(settings.read_only);
            if registry.pending.is_none()
                && let Some((id, owner)) = shortcut.take()
            {
                // Some players send the new track before replying to Next.
                // Only accept that change from the same selected owner.
                let changed =
                    skipping && registry.selected().is_some_and(|(name, ..)| name == owner);
                reply = Some((
                    id,
                    match feedback {
                        Feedback::Idle if changed => Feedback::Success,
                        Feedback::Idle => Feedback::Stale,
                        f => f,
                    },
                ));
            }
            service
                .tx
                .publish_reply(registry.revision, status, snapshot, feedback, reply.take());
        }
        publish = true;
        tokio::select! {
            // Drain already queued invalidations before accepting a request
            // originating from the previous frame.
            biased;
            changed = service.settings.changed() => {
                if changed.is_err() {
                    return Ok(());
                }
                settings = *service.settings.borrow_and_update();
            }
            msg = signals.recv() => publish = registry.signal(bus, msg?),
            Some(reply) = registry.jobs.join_next(), if !registry.jobs.is_empty() => match reply {
                Ok(result) => registry.reply(bus, result),
                Err(error) if error.is_cancelled() => (),
                Err(_) => return Err(Feedback::Failed),
            },
            result = command_reply(&mut registry.pending) => registry.sent(bus, result, settings.read_only),
            request = service.commands.recv() => match request {
                Some(req) if req.ticket != 0 => {
                    if registry.pending.is_none() && registry.revision == req.revision
                        && let Some((owner, ..)) = registry.selected() {
                        shortcut = Some((req.ticket, owner.to_owned()));
                        registry.command(bus, req, settings.read_only);
                    } else {
                        reply = Some((req.ticket, Feedback::Stale));
                    }
                }
                Some(req) => registry.command(bus, req, settings.read_only),
                None => return Ok(()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::{PropMap, RefArg, Variant};

    fn status(mode: &str) -> Update {
        let props: PropMap = [(
            "PlaybackStatus".into(),
            Variant(Box::new(mode.to_owned()) as Box<dyn RefArg>),
        )]
        .into();
        let msg = Message::new_signal(PATH, PROPS, "PropertiesChanged")
            .unwrap()
            .append3(PLAYER, props, Vec::<String>::new());
        Update::from_signal(&msg).unwrap()
    }

    fn player(identity: &str, mode: &str) -> Player {
        let mut state = Playback::default();
        state.update(status(mode), Instant::now());
        Player {
            names: vec![format!("{PREFIX}{identity}")],
            identity: identity.to_owned(),
            state: Some(Box::new(state)),
            track_revision: revision(),
            ..Default::default()
        }
    }

    #[test]
    fn auto_selection_then_explicit_choice_until_its_owner_disappears() {
        let mut registry = Registry::default();
        assert_eq!(registry.snapshot(false).0, Status::Unavailable);
        registry
            .players
            .insert(":1.2".into(), player("music", "Playing"));
        registry
            .players
            .insert(":1.3".into(), player("web", "Paused"));
        let (_, data, _) = registry.snapshot(false);
        let first_revision = registry.revision;
        assert_eq!(data.player, "music");
        assert_eq!(data.players, 2);
        let web = registry.players.get_mut(":1.3").unwrap();
        assert!(matches!(web.change(status("Playing")), Change::Refresh));
        assert_eq!(registry.snapshot(false).1.player, "web");
        assert_ne!(registry.revision, first_revision);
        registry.cycle();
        assert_eq!(registry.snapshot(true).1.player, "music");
        assert_ne!(registry.revision, first_revision);
        registry.players.get_mut(":1.3").unwrap().active = Some(Instant::now());
        assert_eq!(registry.snapshot(true).1.player, "music");
        registry.remove("org.mpris.MediaPlayer2.music", ":1.2");
        assert_eq!(registry.snapshot(true).1.player, "web");
        assert!(registry.pinned.is_none());
    }

    #[test]
    fn discovery_reports_absence_idle_and_exit_separately() {
        let mut registry = Registry::default();
        assert_eq!(registry.snapshot(false).1.empty, Some(MediaEmpty::NoPlayer));
        registry
            .players
            .insert(":1.1".into(), player("web", "Stopped"));
        assert_eq!(registry.snapshot(false).1.empty, Some(MediaEmpty::Idle));
        registry.remove("org.mpris.MediaPlayer2.web", ":1.1");
        assert_eq!(registry.snapshot(false).1.empty, Some(MediaEmpty::Exited));
        // No observation yet, or disconnected from the session bus.
        assert_eq!(MediaSnapshot::default().empty, None);
    }

    #[test]
    fn confirmed_track_loss_releases_a_pin_while_pausing_preserves_it() {
        let mut registry = Registry::default();
        registry
            .players
            .insert(":1.2".into(), player("music", "Playing"));
        registry
            .players
            .insert(":1.3".into(), player("web", "Paused"));
        registry.cycle();
        let pinned = registry.snapshot(false).1;
        assert!(pinned.pinned);
        assert_eq!(pinned.player, "web");
        registry
            .players
            .get_mut(":1.3")
            .unwrap()
            .change(status("Stopped"));
        let fallback = registry.snapshot(false).1;
        assert!(!fallback.pinned);
        assert_eq!(fallback.player, "music");
        assert!(registry.pinned.is_none());
    }

    #[test]
    fn one_alias_loss_preserves_target_and_errors_are_not_fallback_data() {
        let mut registry = Registry::default();
        let mut p = player("web", "Playing");
        p.names.push("org.mpris.MediaPlayer2.web.instance99".into());
        registry.players.insert(":1.1".into(), p);
        assert_eq!(registry.snapshot(false).1.players, 1);
        let first = registry.revision;
        registry.remove("org.mpris.MediaPlayer2.web", ":1.1");
        registry.players.get_mut(":1.1").unwrap().seeked(5_000_000);
        assert!(registry.snapshot(false).1.track.is_some());
        assert_eq!(registry.revision, first);
        let p = registry.players.get_mut(":1.1").unwrap();
        p.complete(Err(Feedback::Denied), Changes::default());
        assert_eq!(
            registry.snapshot(false),
            (Status::Error, MediaSnapshot::default(), Feedback::Denied)
        );
        assert_ne!(registry.revision, first);
    }

    #[test]
    fn queued_seek_belongs_to_selected_track_independently_of_player_count() {
        let mut registry = Registry::default();
        registry
            .players
            .insert(":1.1".into(), player("music", "Playing"));
        registry.snapshot(false);
        let first = registry.revision;
        let latest = Request {
            ticket: 0,
            command: Command::Seek(75),
            revision: first,
        };
        registry.pending = Some(Pending {
            send: Box::pin(pending()),
            command: Command::Seek(20),
            mode: Mode::Playing,
            started: true,
            confirmed: false,
            latest: Some(latest),
        });
        registry.feedback = Feedback::Applying;
        registry
            .players
            .insert(":1.2".into(), player("browser", "Paused"));
        assert_eq!(registry.snapshot(false).1.players, 2);
        registry.remove("org.mpris.MediaPlayer2.browser", ":1.2");
        assert_eq!(registry.snapshot(false).1.players, 1);
        assert_eq!(registry.revision, first);
        assert_eq!(registry.pending.as_ref().unwrap().latest, Some(latest));
        assert_eq!(registry.feedback, Feedback::Applying);
        registry.players.get_mut(":1.1").unwrap().track_revision = revision();
        assert_eq!(registry.snapshot(false).2, Feedback::Idle);
        assert_ne!(registry.revision, first);
        assert!(registry.pending.is_none());
    }
}
