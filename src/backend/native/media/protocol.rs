//! Translate a bounded subset of MPRIS 2.2. Keep the protocol's microseconds
//! and object paths here. Only plain text, a local path and capabilities go to
//! the view.
use super::{Bus, Command, Feedback, MediaSnapshot, PATH, PLAYER, PROPS, Result};
use crate::backend::{Track, label};
use dbus::{
    Message, Path,
    arg::{Array, Dict, Iter, ReadAll, TypeMismatchError, Variant},
};
use std::{
    ffi::OsString,
    os::unix::ffi::OsStringExt,
    path::{Component, PathBuf},
    time::Instant,
};

const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
const SECOND: u64 = 1_000_000;
type Properties<'a> = Dict<'a, &'a str, Variant<Iter<'a>>, Iter<'a>>;
type Strings<'a> = Array<'a, &'a str, Iter<'a>>;

// No URL resolver, filesystem access or shell expansion. The image loader
// separately checks the type and size of the open file and bounds decoding.
fn local_art(url: &str) -> Option<PathBuf> {
    if url.len() > 3 * 4096 {
        return None;
    }
    let (scheme, mut path) = url.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("file") || path.contains(['?', '#']) {
        return None;
    }
    if let Some(rest) = path.strip_prefix("//") {
        let slash = rest.find('/')?;
        let host = &rest[..slash];
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return None;
        }
        path = &rest[slash..];
    }
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = path.bytes();
    let mut decoded = Vec::with_capacity(path.len().min(4096));
    while let Some(b) = bytes.next() {
        let b = if b == b'%' {
            let hi = char::from(bytes.next()?).to_digit(16)?;
            let lo = char::from(bytes.next()?).to_digit(16)?;
            ((hi << 4) | lo) as u8
        } else {
            b
        };
        if b.is_ascii_control() || decoded.len() >= 4095 {
            return None;
        }
        decoded.push(b);
    }
    if decoded.starts_with(b"//") {
        return None;
    }
    let file = PathBuf::from(OsString::from_vec(decoded));
    if file.file_name().is_none()
        || file.components().any(|part| part == Component::ParentDir)
        || ["/proc", "/sys", "/dev"]
            .iter()
            .any(|p| file.starts_with(p))
    {
        return None;
    }
    Some(file)
}

pub(super) struct Identity(pub String);

impl ReadAll for Identity {
    fn read(iter: &mut Iter<'_>) -> std::result::Result<Self, TypeMismatchError> {
        let Variant(mut value) = iter.read::<Variant<Iter<'_>>>()?;
        Ok(Self(label(value.get::<&str>().unwrap_or_default())))
    }
}

#[derive(Clone, Default)]
struct Metadata {
    id: Option<Path<'static>>,
    title: String,
    artist: String,
    album: String,
    length: u64,
    art: Option<PathBuf>,
}

impl Metadata {
    // Iterate directly over the wire values. In particular, don't copy a
    // potentially huge data: URI or arbitrary extra fields into a PropMap.
    fn read(map: Properties<'_>) -> Self {
        let mut meta = Self::default();
        for (key, Variant(mut value)) in map.take(128) {
            match key {
                "mpris:trackid" => {
                    // Some players use a string. Validate it before ever
                    // sending it as an object path.
                    meta.id = value
                        .get::<Path<'static>>()
                        .or_else(|| {
                            let s: &str = value.get()?;
                            if s.len() > 4096 {
                                return None;
                            }
                            Path::new(s).ok()
                        })
                        .filter(|id| id.len() <= 4096 && &**id != NO_TRACK);
                }
                "mpris:length" => meta.length = value.get::<i64>().unwrap_or(0).max(0) as u64,
                "mpris:artUrl" => meta.art = value.get::<&str>().and_then(local_art),
                "xesam:title" => meta.title = label(value.get().unwrap_or_default()),
                "xesam:album" => meta.album = label(value.get().unwrap_or_default()),
                "xesam:artist" => {
                    meta.artist = match value.get::<Strings<'_>>() {
                        Some(names) => label(
                            &names
                                .take(16)
                                .map(label)
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(", "),
                        ),
                        None => label(value.get().unwrap_or_default()),
                    };
                }
                _ => (),
            }
        }
        meta
    }

    fn same_track(&self, other: &Self) -> bool {
        // Browsers can reuse one ID across several tracks. A late cover or
        // duration update alone must not invalidate a gesture.
        self.id == other.id
            && self.title == other.title
            && self.artist == other.artist
            && self.album == other.album
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mode {
    #[default]
    Stopped,
    Paused,
    Playing,
}

#[derive(Default)]
pub(super) struct Update {
    pub invalid: bool,
    pub changed: bool,
    pub position: Option<i64>,
    mode: Option<Mode>,
    rate: Option<i32>,
    meta: Option<Metadata>,
    control: Option<bool>,
    play: Option<bool>,
    pause: Option<bool>,
    previous: Option<bool>,
    next: Option<bool>,
    seek: Option<bool>,
}

impl ReadAll for Update {
    fn read(iter: &mut Iter<'_>) -> std::result::Result<Self, TypeMismatchError> {
        let mut update = Self::default();
        for (key, Variant(mut value)) in iter.read::<Properties<'_>>()?.take(64) {
            match key {
                "Position" => {
                    update.position = Some(value.get().unwrap_or(-1));
                    continue;
                }
                "PlaybackStatus" => {
                    update.mode = match value.get::<&str>() {
                        Some("Playing") => Some(Mode::Playing),
                        Some("Paused") => Some(Mode::Paused),
                        Some("Stopped") => Some(Mode::Stopped),
                        _ => None,
                    };
                    update.invalid |= update.mode.is_none();
                }
                "Rate" => {
                    let rate = value.get::<f64>().unwrap_or(1.0);
                    let milli = (rate * 1000.0).round() as i32;
                    update.rate = Some(if rate.is_finite() && milli != 0 {
                        milli
                    } else {
                        1000
                    });
                }
                "Metadata" => {
                    update.meta = Some(value.get().map(Metadata::read).unwrap_or_default())
                }
                "CanControl" => update.control = Some(value.get().unwrap_or(false)),
                "CanPlay" => update.play = Some(value.get().unwrap_or(false)),
                "CanPause" => update.pause = Some(value.get().unwrap_or(false)),
                "CanGoPrevious" => update.previous = Some(value.get().unwrap_or(false)),
                "CanGoNext" => update.next = Some(value.get().unwrap_or(false)),
                "CanSeek" => update.seek = Some(value.get().unwrap_or(false)),
                _ => continue,
            }
            update.changed = true;
        }
        Ok(update)
    }
}

impl Update {
    pub fn from_signal(msg: &Message) -> Option<Self> {
        let mut iter = msg.iter_init();
        if iter.read::<&str>().ok()? != PLAYER {
            return None;
        }
        let mut update = Self::read(&mut iter).ok()?;
        update.invalid |= iter.read::<Strings<'_>>().ok()?.take(64).any(|k| {
            matches!(
                k,
                "Position"
                    | "PlaybackStatus"
                    | "Rate"
                    | "Metadata"
                    | "CanControl"
                    | "CanPlay"
                    | "CanPause"
                    | "CanGoPrevious"
                    | "CanGoNext"
                    | "CanSeek"
            )
        });
        Some(update)
    }
}

/// One bounded overlay per active GetAll. A player may emit updates faster
/// than it answers queries. Retain the newest value of each field, including
/// explicit empty metadata, without restarting the query on every signal.
#[derive(Default)]
pub(super) struct Changes {
    fields: Update,
    position: Option<(i64, Instant)>,
    recalibrate: bool,
}

impl Changes {
    pub fn seeked(&mut self, us: i64, at: Instant) {
        self.position = Some((us, at));
        self.recalibrate = false;
    }

    pub fn record(&mut self, delta: &Update, current: Option<&Playback>, now: Instant) {
        let fields = &mut self.fields;
        fields.changed = true;
        if let Some(meta) = &delta.meta {
            // Preserve a seek across a late cover on the same track. Never
            // apply an earlier track's seek to a newly announced item.
            let previous = fields.meta.as_ref().or_else(|| current.map(|s| &s.meta));
            if previous.is_none_or(|last| !last.same_track(meta)) {
                self.recalibrate |= previous.is_some() || self.position.is_some();
                self.position = None;
            }
            fields.meta = Some(meta.clone());
        }
        if let Some(mode) = delta.mode {
            let previous = fields.mode.or_else(|| current.map(|s| s.mode));
            self.recalibrate |= previous.is_some_and(|old| old != mode);
            fields.mode = Some(mode);
        }
        fields.rate = delta.rate.or(fields.rate);
        fields.control = delta.control.or(fields.control);
        fields.play = delta.play.or(fields.play);
        fields.pause = delta.pause.or(fields.pause);
        fields.previous = delta.previous.or(fields.previous);
        fields.next = delta.next.or(fields.next);
        fields.seek = delta.seek.or(fields.seek);
        if let Some(us) = delta.position {
            self.seeked(us, now);
        }
    }

    /// Return whether the merged track or playback state needs a new time
    /// anchor. The merged snapshot is usable while that read is pending.
    pub fn apply(self, state: &mut Playback) -> bool {
        let before = state.mode;
        let replaced = self.fields.changed && state.update(self.fields, Instant::now());
        if let Some((us, at)) = self.position {
            state.seeked(us, at);
            return self.recalibrate && state.has_track();
        }
        (self.recalibrate || replaced || state.mode != before) && state.has_track()
    }
}

#[derive(Default)]
pub(super) struct Playback {
    meta: Metadata,
    pub mode: Mode,
    position: u64,
    anchor: Option<Instant>,
    rate: i32,
    control: bool,
    play: bool,
    pause: bool,
    previous: bool,
    next: bool,
    seek: bool,
}

impl Playback {
    pub fn has_track(&self) -> bool {
        self.mode != Mode::Stopped || self.meta.id.is_some() || !self.meta.title.is_empty()
    }

    pub fn missing_seek_metadata(&self) -> bool {
        self.has_track()
            && self.control
            && self.seek
            && (self.meta.id.is_none() || self.meta.length == 0)
    }

    pub fn same_track(&self, other: &Self) -> bool {
        self.meta.same_track(&other.meta) && self.has_track() == other.has_track()
    }

    fn bounded(&self, position: u64) -> u64 {
        match self.meta.length {
            0 => position,
            limit => position.min(limit),
        }
    }

    fn position_at(&self, now: Instant) -> u64 {
        let Some(at) = self.anchor.filter(|_| self.mode == Mode::Playing) else {
            return self.bounded(self.position);
        };
        let elapsed = now.saturating_duration_since(at).as_micros() as i128;
        let delta = elapsed * i128::from(self.rate) / 1000;
        self.bounded((i128::from(self.position) + delta).clamp(0, i128::from(i64::MAX)) as u64)
    }

    pub fn seeked(&mut self, position: i64, now: Instant) {
        self.anchor = (position >= 0).then_some(now);
        self.position = self.bounded(position.max(0) as u64);
    }

    // Apply deltas in place. MPRIS deliberately does not emit ordinary
    // Position changes. Freeze at the old rate before a rate or mode change.
    pub fn update(&mut self, update: Update, now: Instant) -> bool {
        let old_track = self.has_track();
        let mut replaced = false;
        if update.mode.is_some() || update.rate.is_some() {
            self.position = self.position_at(now);
            self.anchor = self.anchor.map(|_| now);
        }
        self.mode = update.mode.unwrap_or(self.mode);
        self.rate = update.rate.unwrap_or(self.rate);
        if let Some(meta) = update.meta {
            replaced = !self.meta.same_track(&meta);
            self.meta = meta;
        }
        replaced |= old_track != self.has_track();
        if replaced || self.mode == Mode::Stopped {
            self.position = 0;
            self.anchor = None;
        }
        if let Some(us) = update.position {
            self.seeked(us, now);
        }
        self.control = update.control.unwrap_or(self.control);
        self.play = update.play.unwrap_or(self.play);
        self.pause = update.pause.unwrap_or(self.pause);
        self.previous = update.previous.unwrap_or(self.previous);
        self.next = update.next.unwrap_or(self.next);
        self.seek = update.seek.unwrap_or(self.seek);
        replaced
    }

    pub async fn read(bus: &Bus, owner: &str) -> Result<Self> {
        let update: Update = bus.call(owner, PATH, PROPS, "GetAll", (PLAYER,)).await?;
        if update.invalid || update.mode.is_none() {
            return Err(Feedback::Failed);
        }
        let missing_position = update.position.is_none();
        let mut state = Self {
            rate: 1000,
            ..Self::default()
        };
        state.update(update, Instant::now());
        if state.has_track() && missing_position {
            let position: Result<(Variant<i64>,)> = bus
                .call(owner, PATH, PROPS, "Get", (PLAYER, "Position"))
                .await;
            if let Ok((Variant(us),)) = position {
                state.seeked(us, Instant::now());
            }
        }
        Ok(state)
    }

    pub fn snapshot(&self, player: &str, count: usize, read_only: bool) -> MediaSnapshot {
        let now = Instant::now();
        let us = self.position_at(now);
        let seconds = |v: u64| (v / SECOND).min(u64::from(u32::MAX)) as u32;
        let playing = self.mode == Mode::Playing;
        let enabled = self.control && !read_only && self.has_track();
        MediaSnapshot {
            stepped: false,
            track: self.has_track().then(|| Track {
                name: if self.meta.title.is_empty() {
                    player.to_owned()
                } else {
                    self.meta.title.clone()
                },
                artist: self.meta.artist.clone(),
                position: seconds(us),
                duration: seconds(self.meta.length).max(u32::from(self.meta.length > 0)),
                playing,
            }),
            player: player.to_owned(),
            players: count,
            pinned: false,
            empty: None,
            album: self.meta.album.clone(),
            art: self.meta.art.clone(),
            can_toggle: enabled && if playing { self.pause } else { self.play },
            can_previous: enabled && self.previous,
            can_next: enabled && self.next,
            can_seek: enabled && self.seek && self.meta.id.is_some() && self.meta.length > 0,
            anchor: self.anchor.map(|at| if playing { now } else { at }),
            position_us: us,
            rate_milli: self.rate,
        }
    }

    pub fn action(&self, command: Command, read_only: bool) -> Result<Action> {
        if !self.control || read_only || !self.has_track() {
            return Err(Feedback::Denied);
        }
        match command {
            Command::PlayPause if self.mode == Mode::Playing && self.pause => Ok(Action::Pause),
            Command::PlayPause if self.mode != Mode::Playing && self.play => Ok(Action::Play),
            Command::Skip(-1) if self.previous => Ok(Action::Previous),
            Command::Skip(1) if self.next => Ok(Action::Next),
            Command::Seek(percent) if self.seek && self.meta.length > 0 => {
                let id = self.meta.id.clone().ok_or(Feedback::Stale)?;
                let target = u128::from(self.meta.length) * u128::from(percent.min(100)) / 100;
                Ok(Action::Locate(id, target as i64))
            }
            _ => Err(Feedback::Denied),
        }
    }
}

pub(super) enum Action {
    Pause,
    Play,
    Previous,
    Next,
    Locate(Path<'static>, i64),
}

impl Action {
    pub async fn send(self, bus: &Bus, owner: &str) -> Result<()> {
        let method = match self {
            Self::Pause => "Pause",
            Self::Play => "Play",
            Self::Next => "Next",
            Self::Previous => "Previous",
            // Relative Seek can jump to the next item after a track change.
            // SetPosition carries the observed track ID so the player can
            // reject a stale seek without changing tracks.
            Self::Locate(id, us) => {
                return bus.call(owner, PATH, PLAYER, "SetPosition", (id, us)).await;
            }
        };
        bus.call(owner, PATH, PLAYER, method, ()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::{PropMap, RefArg};
    use std::time::Duration;

    fn v(value: impl RefArg + 'static) -> Variant<Box<dyn RefArg>> {
        Variant(Box::new(value))
    }

    fn track() -> PropMap {
        [
            (
                "mpris:trackid".into(),
                v(Path::new("/test/track/1").unwrap()),
            ),
            ("mpris:length".into(), v(201_123_456_i64)),
            ("xesam:title".into(), v("测试\nメディア 🔈".to_owned())),
            (
                "xesam:artist".into(),
                v(vec!["Alice".to_owned(), "林".to_owned()]),
            ),
            ("xesam:album".into(), v("测试".to_owned())),
            (
                "mpris:artUrl".into(),
                v("file:///tmp/album%20art.png".to_owned()),
            ),
        ]
        .into()
    }

    fn delta(props: PropMap) -> Update {
        let msg = Message::new_signal(PATH, PROPS, "PropertiesChanged")
            .unwrap()
            .append1(props);
        msg.read_all().unwrap()
    }

    #[test]
    fn delayed_identity_and_property_streams_retain_only_bounded_labels() {
        let msg = Message::new_signal(PATH, PROPS, "PropertiesChanged")
            .unwrap()
            .append1(Variant("音".repeat(8192)));
        let identity: Identity = msg.read_all().unwrap();
        assert_eq!(identity.0.chars().count(), 512);

        let now = Instant::now();
        let mut playback = Playback::default();
        playback.update(
            delta(
                [
                    ("PlaybackStatus".into(), v("Playing".to_owned())),
                    ("Metadata".into(), v(track())),
                    ("CanControl".into(), v(true)),
                    ("CanSeek".into(), v(true)),
                ]
                .into(),
            ),
            now,
        );
        let mut changes = Changes::default();
        for i in 0..100 {
            changes.record(
                &delta([("CanSeek".into(), v(i % 2 == 0))].into()),
                None,
                now,
            );
        }
        changes.record(
            &delta([("PlaybackStatus".into(), v("Paused".to_owned()))].into()),
            None,
            now,
        );
        changes.seeked(3_000_000, now);
        assert!(!changes.apply(&mut playback));
        let current = playback.snapshot("demo", 1, false);
        assert!(!current.can_seek && !current.track.unwrap().playing);
        assert_eq!(current.position_us, 3_000_000);
    }

    #[test]
    fn late_cover_preserves_seek_but_removed_metadata_clears_track_and_position() {
        let now = Instant::now();
        let mut playback = Playback {
            mode: Mode::Paused,
            ..Default::default()
        };
        playback.update(delta([("Metadata".into(), v(track()))].into()), now);
        let mut changes = Changes::default();
        changes.seeked(15_000_000, now);
        let mut cover = track();
        cover.remove("mpris:artUrl");
        changes.record(
            &delta([("Metadata".into(), v(cover))].into()),
            Some(&playback),
            now,
        );
        assert!(!changes.apply(&mut playback));
        assert_eq!(playback.position_at(now), 15_000_000);
        assert!(playback.meta.art.is_none());

        let mut changes = Changes::default();
        changes.seeked(74_000_000, now);
        changes.record(
            &delta(
                [
                    ("PlaybackStatus".into(), v("Stopped".to_owned())),
                    ("Metadata".into(), v(PropMap::new())),
                ]
                .into(),
            ),
            Some(&playback),
            now,
        );
        assert!(!changes.apply(&mut playback));
        assert!(!playback.has_track());
        assert!(playback.anchor.is_none());
        assert_eq!(playback.position_at(now), 0);
    }

    #[test]
    fn wire_metadata_absolute_seek_and_caps() {
        let props: PropMap = [
            ("PlaybackStatus".into(), v("Paused".to_owned())),
            ("Metadata".into(), v(track())),
            ("Position".into(), v(1_001_234_i64)),
            ("CanControl".into(), v(true)),
            ("CanPlay".into(), v(true)),
            ("CanGoNext".into(), v(true)),
            ("CanSeek".into(), v(true)),
        ]
        .into();
        // Round trip nested a{sv} through libdbus without connecting to a bus.
        let msg = Message::new_signal(PATH, PROPS, "PropertiesChanged")
            .unwrap()
            .append3(PLAYER, props, Vec::<String>::new());
        let update = Update::from_signal(&msg).unwrap();
        let mut state = Playback::default();
        assert!(state.update(update, Instant::now()));
        let data = state.snapshot("demo", 1, false);
        let track = data.track.unwrap();
        assert_eq!(track.name, "测试メディア 🔈");
        assert_eq!(track.artist, "Alice, 林");
        assert_eq!(data.album, "测试");
        assert_eq!(track.position, 1);
        assert_eq!(track.duration, 201);
        assert_eq!(data.art, Some(PathBuf::from("/tmp/album art.png")));
        assert!(data.can_toggle && data.can_next && data.can_seek && !data.can_previous);
        assert!(matches!(state.action(Command::Seek(50), false),
                         Ok(Action::Locate(id, 100_561_728)) if &*id == "/test/track/1"));
        assert!(matches!(
            state.action(Command::PlayPause, false),
            Ok(Action::Play)
        ));
        assert!(state.action(Command::Skip(-1), false).is_err());
        assert!(!state.snapshot("demo", 1, true).can_seek);
        assert!(state.action(Command::Seek(50), true).is_err());
        state.control = false;
        assert!(state.action(Command::PlayPause, false).is_err());
    }

    #[test]
    fn stream_or_invalid_track_cannot_be_sought() {
        let now = Instant::now();
        let mut state = Playback {
            control: true,
            seek: true,
            mode: Mode::Playing,
            ..Default::default()
        };
        for invalid in [NO_TRACK, "invalid path", ""] {
            let mut metadata = track();
            metadata.insert("mpris:trackid".into(), v(invalid.to_string()));
            state.update(delta([("Metadata".into(), v(metadata))].into()), now);
            assert!(!state.snapshot("demo", 1, false).can_seek);
            assert!(state.action(Command::Seek(1), false).is_err());
        }
        let mut stream = track();
        stream.remove("mpris:length");
        state.update(delta([("Metadata".into(), v(stream))].into()), now);
        assert!(!state.snapshot("demo", 1, false).can_seek);
        assert!(state.anchor.is_none());
        state.meta.length = i64::MAX as u64;
        assert!(matches!(
            state.action(Command::Seek(255), false),
            Ok(Action::Locate(_, i64::MAX))
        ));
    }

    #[test]
    fn rebase_on_rate_pause_and_track_change() {
        let mut state = Playback {
            mode: Mode::Playing,
            rate: 1500,
            ..Default::default()
        };
        let now = Instant::now();
        let at = |seconds| now + Duration::from_secs(seconds);
        state.seeked(500_000, now);
        state.update(delta([("Rate".into(), v(0.5))].into()), at(3));
        assert_eq!(state.position_at(at(5)), 6_000_000);
        let pause = [("PlaybackStatus".into(), v("Paused".to_owned()))].into();
        state.update(delta(pause), at(5));
        assert_eq!(state.position_at(at(100)), 6_000_000);
        state.seeked(7_123_000, at(101));
        assert_eq!(state.position_at(at(102)), 7_123_000);
        state.update(delta([("Metadata".into(), v(track()))].into()), at(103));
        assert_eq!(state.position_at(at(104)), 0);
        assert!(state.anchor.is_none());
    }

    #[test]
    fn only_unambiguous_local_file_uris_are_accepted() {
        for uri in [
            "FILE:/tmp/A%20B.png",
            "file:///tmp/A%20B.png",
            "file://localhost/tmp/A%20B.png",
        ] {
            assert_eq!(local_art(uri), Some(PathBuf::from("/tmp/A B.png")));
        }
        for uri in [
            "https://example.invalid/art",
            "data:image/png;base64,ignored",
            "/tmp/direct",
            "file:relative",
            "file://remote/tmp/image",
            "file://localhost:22/tmp/test",
            "file:////remote/share",
            "file:///%2Fremote/path",
            "file:///tmp/%00",
            "file:///tmp/%2",
            "file:///tmp/%G2",
            "file:///tmp/%2e%2e/other",
            "file:///proc/self/fd/0",
            "file:///dev/zero",
            "file:///sys/devices",
            "file:///tmp/art?token=private",
            "file:///tmp/art#fragment",
        ] {
            assert!(local_art(uri).is_none());
        }
        assert!(local_art(&format!("file:///{}", "x".repeat(5000))).is_none());
    }
}
