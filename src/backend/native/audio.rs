//! One sleeping PulseAudio mainloop per service, including PipeWire's Pulse server.
//! All Pulse objects stay on the worker. Cancellation and command submission
//! share a short critical section. No locks span a server reply or async wait.
use super::{Publisher, Request, Result, Service, Settings, revision};
use crate::backend::{AudioSnapshot, Command, Feedback, Slider, Status, label};
use crate::config::Module;
use libpulse_binding::{
    callbacks::ListResult,
    context::{
        Context, FlagSet, State,
        introspect::ServerInfo,
        subscribe::{InterestMaskSet as Mask, Operation},
    },
    error::Code,
    mainloop::{api::Mainloop as _, events::io::FlagSet as Io, standard::Mainloop},
    proplist::properties::APPLICATION_NAME,
    time::MonotonicTs,
    volume::{ChannelVolumes, Volume},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    io::{ErrorKind, Read, Write},
    marker::PhantomData,
    net::Shutdown,
    os::{fd::AsRawFd, unix::net::UnixStream},
    rc::Rc,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tokio::sync::{Notify, oneshot};

#[cfg(test)]
mod tests;

const CAPACITY: usize = 16;
const MAX_ROWS: usize = 128;
const TIMEOUT: Duration = Duration::from_secs(4);
const DRAIN: Duration = Duration::from_millis(50);
const LEVEL_INTERVAL: Duration = Duration::from_millis(16);

pub(super) async fn run(service: &mut Service<AudioSnapshot>) -> Result<()> {
    let settings = *service.settings.borrow_and_update();
    let (worker, mut stopped) = Worker::start(settings, None, Destination::Ui(service.tx.clone()))?;
    loop {
        let room = worker.inbox.lock()?.requests.len() < CAPACITY;
        tokio::select! {
            biased;
            result = &mut stopped => return result.unwrap_or(Err(Feedback::Failed)),
            result = service.settings.changed() => {
                if result.is_err() { return Ok(()); }
                worker.configure(*service.settings.borrow_and_update())?;
            }
            _ = worker.inbox.space.notified(), if !room => {}
            command = service.commands.recv(), if room => {
                let Some(request) = command else { return Ok(()); };
                worker.submit(request)?;
            }
        }
    }
}

enum Destination {
    Ui(Publisher<AudioSnapshot>),
    #[cfg(test)]
    Test(Box<dyn FnMut(u64, AudioSnapshot, Feedback) + Send>),
}

impl Destination {
    fn publish(&mut self, rev: u64, data: AudioSnapshot, reply: Option<(u64, Feedback)>) {
        let feedback = reply.map_or(Feedback::Idle, |(_, f)| f);
        match self {
            Self::Ui(tx) => tx.publish_reply(rev, Status::Ready, data, feedback, reply),
            #[cfg(test)]
            Self::Test(send) => send(rev, data, feedback),
        }
    }

    fn issue(&self, send: impl FnOnce()) -> Result<()> {
        // UI invalidation can precede the supervisor dropping this worker.
        // Order the nonblocking submission with Inbox::activate so that a
        // retired listener cannot start another write in that interval.
        let _listener = match self {
            Self::Ui(tx) => {
                let listener = tx.inbox.lock();
                if listener.epochs[tx.kind as usize] != tx.epoch {
                    return Err(Feedback::Cancelled);
                }
                Some(listener)
            }
            #[cfg(test)]
            Self::Test(_) => None,
        };
        send();
        Ok(())
    }
}

struct Pending {
    settings: Settings,
    requests: VecDeque<Request>,
    stopping: bool,
}

impl Pending {
    fn push(&mut self, request: Request) -> Result<()> {
        if matches!(
            request.command,
            Command::Cancel(Module::Audio | Module::Mic)
        ) {
            // An operation already sent to the server cannot be undone. Only
            // discard queued work from the same generation of displayed rows.
            self.requests
                .retain(|queued| queued.revision != request.revision);
        }
        // Only replace consecutive changes to the same target. Never cross a
        // mute, a route switch, or a change of device identity.
        if let Some(last) = self.requests.back_mut()
            && last.ticket == 0
            && request.ticket == 0
            && last.revision == request.revision
            && let (
                Command::Set(a, _) | Command::Lower(a, _),
                Command::Set(b, _) | Command::Lower(b, _),
            ) = (last.command, request.command)
            && a == b
        {
            *last = request;
        } else if self.requests.len() < CAPACITY {
            self.requests.push_back(request);
        } else {
            return Err(Feedback::Failed);
        }
        Ok(())
    }
}

struct Inbox {
    pending: Mutex<Pending>,
    space: Notify,
}

impl Inbox {
    fn new(settings: Settings) -> Self {
        Self {
            pending: Mutex::new(Pending {
                settings,
                requests: VecDeque::new(),
                stopping: false,
            }),
            space: Notify::new(),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Pending>> {
        self.pending.lock().map_err(|_| Feedback::Failed)
    }
}

struct Worker {
    inbox: Arc<Inbox>,
    wake: UnixStream,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn start(
        settings: Settings,
        server: Option<String>,
        destination: Destination,
    ) -> Result<(Self, oneshot::Receiver<Result<()>>)> {
        let (wake, reader) = UnixStream::pair().map_err(|_| Feedback::Failed)?;
        wake.set_nonblocking(true).map_err(|_| Feedback::Failed)?;
        reader.set_nonblocking(true).map_err(|_| Feedback::Failed)?;
        let inbox = Arc::new(Inbox::new(settings));
        let receiver = inbox.clone();
        let (exit, stopped) = oneshot::channel();
        let thread = thread::Builder::new()
            .name("ses-audio".into())
            .spawn(move || {
                let _ = exit.send(serve(server.as_deref(), reader, &receiver, destination));
            })
            .map_err(|_| Feedback::Failed)?;
        Ok((
            Self {
                inbox,
                wake,
                thread: Some(thread),
            },
            stopped,
        ))
    }

    fn configure(&self, settings: Settings) -> Result<()> {
        self.inbox.lock()?.settings = settings;
        self.notify()
    }

    fn submit(&self, request: Request) -> Result<()> {
        let mut pending = self.inbox.lock()?;
        let wake = pending.requests.is_empty();
        pending.push(request)?;
        drop(pending);
        if wake {
            self.notify()?;
        }
        Ok(())
    }

    fn notify(&self) -> Result<()> {
        match (&self.wake).write_all(&[1]) {
            Ok(()) => Ok(()),
            // A full socket already has a wakeup pending.
            Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(()),
            Err(_) => Err(Feedback::Failed),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(mut pending) = self.inbox.lock() {
            pending.stopping = true;
            pending.requests.clear();
        }
        // Keep the fd open while a final callback drains. A hung-up fd can
        // repeatedly wake poll even after its input interest is disabled.
        if self.notify().is_err() {
            let _ = self.wake.shutdown(Shutdown::Both);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(
    server: Option<&str>,
    mut reader: UnixStream,
    inbox: &Inbox,
    destination: Destination,
) -> Result<()> {
    if inbox.lock()?.stopping {
        return Ok(());
    }
    let mut mainloop = Mainloop::new().ok_or(Feedback::Failed)?;
    let closed = Rc::new(Cell::new(false));
    let stop = closed.clone();
    let _wake = mainloop
        .new_io_event(
            reader.as_raw_fd(),
            Io::INPUT | Io::HANGUP | Io::ERROR,
            Box::new(move |mut event, _, flags| {
                if !flags.intersects(Io::HANGUP | Io::ERROR) {
                    match reader.read(&mut [0; 128]) {
                        Ok(n) if n != 0 => return,
                        Err(e)
                            if matches!(
                                e.kind(),
                                ErrorKind::WouldBlock | ErrorKind::Interrupted
                            ) =>
                        {
                            return;
                        }
                        _ => {}
                    }
                }
                event.enable(Io::NULL);
                stop.set(true);
            }),
        )
        .ok_or(Feedback::Failed)?;
    let mut context = Context::new(&mainloop, "SES").ok_or(Feedback::Failed)?;
    let dirty = Rc::new(Cell::new(Mask::NULL));
    let events = dirty.clone();
    context.set_subscribe_callback(Some(Box::new(move |facility, operation, _| {
        let Some(facility) = facility else {
            return;
        };
        let mut changed = facility.to_interest_mask();
        if changed.intersects(Mask::SINK | Mask::SOURCE)
            && !matches!(operation, Some(Operation::Changed))
        {
            changed |= Mask::SERVER;
        }
        events.set(events.get() | changed);
    })));
    let mut session = Session {
        context,
        mainloop,
        closed,
        dirty,
        inbox,
    };
    session
        .context
        .connect(server, FlagSet::NOAUTOSPAWN, None)
        .map_err(|_| session.failure())?;
    session.wait(|context| context.get_state() == State::Ready)?;
    session.listen(destination)
}

struct Session<'a> {
    context: Context,
    mainloop: Mainloop,
    closed: Rc<Cell<bool>>,
    dirty: Rc<Cell<Mask>>,
    inbox: &'a Inbox,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.context.set_subscribe_callback(None);
        self.context.disconnect();
    }
}

impl Session<'_> {
    fn failure(&self) -> Feedback {
        match self.context.errno().0.unsigned_abs() {
            n if n == Code::Access as u32 || n == Code::AuthKey as u32 => Feedback::Denied,
            n if n == Code::Timeout as u32 => Feedback::Timeout,
            n if n == Code::NoEntity as u32 => Feedback::Stale,
            _ => Feedback::Failed,
        }
    }

    fn iterate(&mut self) -> Result<()> {
        if self.mainloop.iterate(true).is_success() && self.context.get_state().is_good() {
            Ok(())
        } else {
            Err(self.failure())
        }
    }

    fn stopping(&self) -> Result<bool> {
        Ok(self.closed.get() || self.inbox.lock()?.stopping)
    }

    fn wait(&mut self, ready: impl Fn(&Context) -> bool) -> Result<()> {
        let expired = Rc::new(Cell::new(false));
        let timeout = expired.clone();
        let mut timer = self
            .mainloop
            .new_timer_event_rt(
                MonotonicTs::now() + TIMEOUT,
                Box::new(move |_| timeout.set(true)),
            )
            .ok_or(Feedback::Failed)?;
        let mut draining = false;
        while !ready(&self.context) {
            if expired.get() {
                return Err(Feedback::Timeout);
            }
            if !draining && self.stopping()? {
                // Allow an outstanding one-shot callback to finish on orderly
                // shutdown. Never block the supervisor on an unresponsive peer.
                if self.context.get_state() != State::Ready {
                    return Err(Feedback::Cancelled);
                }
                timer.restart_rt(MonotonicTs::now() + DRAIN);
                draining = true;
            }
            self.iterate()?;
        }
        if self.stopping()? {
            return Err(Feedback::Cancelled);
        }
        Ok(())
    }

    fn receive(&mut self, flight: InFlight) -> Result<Reply> {
        self.wait(|_| flight.done())?;
        flight.finish()
    }

    fn query(&mut self, start: impl FnOnce(&mut Context)) -> Result<Reply> {
        let flight = {
            let pending = self.inbox.lock()?;
            if pending.stopping || self.closed.get() {
                return Err(Feedback::Cancelled);
            }
            let flight = InFlight::begin()?;
            start(&mut self.context);
            flight
        };
        let reply = self.receive(flight)?;
        if reply.done == Some(true) {
            Ok(reply)
        } else {
            Err(self.failure())
        }
    }

    fn listen(&mut self, mut destination: Destination) -> Result<()> {
        let inbox = self.inbox;
        let mut devices = Devices::default();
        let mut previous = None;
        let mut active = None;
        let mut rev = revision();
        let mut answer = None;
        let mut next_level = Instant::now();
        loop {
            if self.closed.get() {
                return Ok(());
            }
            let settings = {
                let pending = inbox.lock()?;
                if pending.stopping {
                    return Ok(());
                }
                pending.settings
            };
            let scope = (settings.panel, settings.resume);
            if active != Some(scope) {
                let mut mask = Mask::SERVER | Mask::SINK | Mask::SOURCE;
                if settings.panel {
                    mask |= Mask::SINK_INPUT;
                }
                self.query(|context| {
                    context.subscribe(mask, Callback::success);
                })?;
                if active.is_some_and(|(_, resume)| settings.resume != resume) {
                    rev = revision();
                    previous = None;
                }
                active = Some(scope);
                self.dirty.set(mask | Mask::SINK_INPUT);
            }
            let changed = self.dirty.replace(Mask::NULL);
            if !changed.is_empty() || answer.is_some() {
                let topology = self.refresh(&mut devices, changed, settings.panel)?;
                if topology {
                    rev = revision();
                    previous = None;
                }
                // A topology update during introspection may have invalidated
                // part of the batch. Finish the refresh before exposing it.
                if !self.dirty.get().is_empty() {
                    continue;
                }
                let view = devices.snapshot();
                if answer.is_some() || previous.as_ref() != Some(&view) {
                    destination.publish(rev, view.clone(), answer.take());
                    previous = Some(view);
                }
                // Reconcile events that arrived during these requests before
                // dispatching a command against a potentially obsolete index.
                continue;
            }

            let mut pending = inbox.lock()?;
            if pending.stopping {
                return Ok(());
            }
            if scope != (pending.settings.panel, pending.settings.resume) {
                continue;
            }
            let Some(request) = pending.requests.front().copied() else {
                drop(pending);
                self.iterate()?;
                continue;
            };
            if matches!(request.command, Command::Set(_, _) | Command::Lower(..)) {
                if let Some(delay) = next_level.checked_duration_since(Instant::now()) {
                    drop(pending);
                    let _alarm = self
                        .mainloop
                        .new_timer_event_rt(MonotonicTs::now() + delay, Box::new(|_| {}))
                        .ok_or(Feedback::Failed)?;
                    self.iterate()?;
                    continue;
                }
                next_level = Instant::now() + LEVEL_INTERVAL;
            }
            let full = pending.requests.len() == CAPACITY;
            pending.requests.pop_front();
            let issued = match devices.action(request, rev, pending.settings) {
                Ok(action) => {
                    let refresh = action.refresh();
                    let flight = InFlight::begin()?;
                    destination.issue(|| action.send(&mut self.context))?;
                    Some((flight, refresh))
                }
                Err(error) => {
                    answer = Some((request.ticket, error));
                    None
                }
            };
            drop(pending);
            if full {
                inbox.space.notify_one();
            }
            if let Some((flight, refresh)) = issued {
                // A rejected write still leaves a usable connection. A
                // transport error or timeout must discard this session.
                let result = self.receive(flight)?;
                answer = Some((
                    request.ticket,
                    if result.done == Some(true) {
                        Feedback::Success
                    } else {
                        self.failure()
                    },
                ));
                self.dirty.set(self.dirty.get() | refresh);
            }
        }
    }

    fn refresh(&mut self, devices: &mut Devices, dirty: Mask, panel: bool) -> Result<bool> {
        let mut topology = false;
        if dirty.contains(Mask::SERVER) {
            let defaults = self
                .query(|ctx| {
                    ctx.introspect().get_server_info(Callback::server);
                })?
                .defaults;
            topology |= devices.defaults != defaults;
            devices.defaults = defaults;
        }
        if dirty.contains(Mask::SINK) {
            let rows = self
                .query(|ctx| {
                    ctx.introspect().get_sink_info_list(|item| {
                        Callback::list(item, |s| {
                            // Pulse and PipeWire insert a dummy sink when
                            // the last usable output goes away. Keep named
                            // virtual sinks (including user-created routes).
                            let id = s.name.as_deref()?;
                            if id == "auto_null" {
                                return None;
                            }
                            let mut node = Node::device(
                                s.index,
                                id,
                                s.description.as_deref(),
                                s.volume,
                                s.mute,
                            )?;
                            node.headphones = headphones(
                                s.proplist.get_str("device.form_factor").as_deref(),
                                s.active_port.as_ref().and_then(|p| p.name.as_deref()),
                            );
                            Some(node)
                        });
                    });
                })?
                .rows;
            topology |= replace(&mut devices.outputs, rows);
        }
        if dirty.contains(Mask::SOURCE) {
            let rows = self
                .query(|ctx| {
                    ctx.introspect().get_source_info_list(|item| {
                        Callback::list(item, |s| {
                            // A sink monitor is playback capture, never a microphone.
                            if s.monitor_of_sink.is_some() {
                                return None;
                            }
                            Node::device(
                                s.index,
                                s.name.as_deref()?,
                                s.description.as_deref(),
                                s.volume,
                                s.mute,
                            )
                        });
                    });
                })?
                .rows;
            topology |= replace(&mut devices.inputs, rows);
        }
        if dirty.contains(Mask::SINK_INPUT) {
            let rows = if panel {
                self.query(|ctx| {
                    ctx.introspect().get_sink_input_info_list(|item| {
                        Callback::list(item, |s| {
                            if !s.has_volume || !s.volume_writable || !s.volume.is_valid() {
                                return None;
                            }
                            let title = s.proplist.get_str(APPLICATION_NAME);
                            Some(Node {
                                index: s.index,
                                id: s
                                    .proplist
                                    .get_str("object.serial")
                                    .filter(|id| id.len() <= 64)
                                    .unwrap_or_else(|| {
                                        format!("client-{}", s.client.unwrap_or(u32::MAX))
                                    }),
                                title: label(title.as_deref().unwrap_or("应用")),
                                channels: s.volume,
                                muted: s.mute,
                                headphones: false,
                            })
                        });
                    });
                })?
                .rows
            } else {
                Vec::new()
            };
            topology |= replace(&mut devices.apps, rows);
        }
        Ok(topology)
    }
}

#[derive(Default)]
struct Reply {
    done: Option<bool>,
    defaults: (Option<String>, Option<String>),
    rows: Vec<Node>,
}

// A standard mainloop dispatches every callback on this one worker thread.
// libpulse-binding 2.30.1 can retain its boxed callback pointer when a peer
// disconnects mid-operation. Use captureless callbacks so it cannot retain
// any SES allocation. Each connection gets a fresh thread and exactly one
// outstanding operation. An abandoned slot is never reused by a later query.
enum Slot {
    Idle,
    Waiting(Reply),
    Retired,
}

thread_local! {
    static RESPONSE: RefCell<Slot> = const { RefCell::new(Slot::Idle) };
}

struct InFlight(PhantomData<Rc<()>>);

impl InFlight {
    fn begin() -> Result<Self> {
        RESPONSE.with(|cell| {
            let mut slot = cell.try_borrow_mut().map_err(|_| Feedback::Failed)?;
            if !matches!(*slot, Slot::Idle) {
                return Err(Feedback::Failed);
            }
            *slot = Slot::Waiting(Reply::default());
            Ok(Self(PhantomData))
        })
    }

    fn done(&self) -> bool {
        RESPONSE.with_borrow(|slot| matches!(slot, Slot::Waiting(reply) if reply.done.is_some()))
    }

    fn finish(self) -> Result<Reply> {
        RESPONSE.with_borrow_mut(|slot| {
            if let Slot::Waiting(reply) = slot
                && reply.done.is_some()
            {
                let result = std::mem::take(reply);
                *slot = Slot::Idle;
                return Ok(result);
            }
            Err(Feedback::Failed)
        })
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        RESPONSE.with_borrow_mut(|slot| {
            if matches!(slot, Slot::Waiting(_)) {
                *slot = Slot::Retired;
            }
        });
    }
}

struct Callback;

impl Callback {
    fn update(f: impl FnOnce(&mut Reply)) {
        RESPONSE.with(|cell| {
            if let Ok(mut slot) = cell.try_borrow_mut()
                && let Slot::Waiting(reply) = &mut *slot
                && reply.done.is_none()
            {
                f(reply);
            }
        });
    }

    fn success(ok: bool) {
        Self::update(|reply| reply.done = Some(ok));
    }

    fn server(info: &ServerInfo<'_>) {
        Self::update(|reply| {
            reply.defaults = (
                info.default_sink_name.as_deref().map(str::to_owned),
                info.default_source_name.as_deref().map(str::to_owned),
            );
            reply.done = Some(true);
        });
    }

    fn list<T>(item: ListResult<T>, convert: impl FnOnce(T) -> Option<Node>) {
        Self::update(|reply| match item {
            ListResult::Item(raw) => {
                if reply.rows.len() < MAX_ROWS
                    && let Some(node) = convert(raw)
                {
                    reply.rows.push(node);
                }
            }
            ListResult::End => reply.done = Some(true),
            ListResult::Error => reply.done = Some(false),
        });
    }
}

struct Node {
    index: u32,
    id: String,
    title: String,
    channels: ChannelVolumes,
    muted: bool,
    headphones: bool,
}

impl Node {
    fn device(
        index: u32,
        id: &str,
        title: Option<&str>,
        channels: ChannelVolumes,
        muted: bool,
    ) -> Option<Self> {
        if id.is_empty()
            || id.len() > 512
            || id.starts_with('@')
            || id.contains('\0')
            || !channels.is_valid()
        {
            return None;
        }
        let title = title
            .map(label)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| label(id));
        Some(Self {
            index,
            id: id.to_owned(),
            title,
            channels,
            muted,
            headphones: false,
        })
    }

    fn percent(&self) -> u8 {
        let norm = u64::from(Volume::NORMAL.0);
        let raw = u64::from(self.channels.max().0);
        ((raw * 100 + norm / 2) / norm).min(255) as u8
    }

    fn scaled(&self, percent: u8, limit: u8) -> Result<ChannelVolumes> {
        let level = u32::from(percent.min(limit));
        let mut channels = self.channels;
        // Scale the loudest channel and preserve the user's left/right balance.
        channels
            .scale(Volume(Volume::NORMAL.0 * level / 100))
            .ok_or(Feedback::Failed)?;
        Ok(channels)
    }
}

// The analog sink may survive a headphone plug/unplug. Its current
// port can identify a headset even when the card itself is built-in.
fn headphones(form: Option<&str>, port: Option<&str>) -> bool {
    [form, port].into_iter().flatten().any(|name| {
        matches!(
            name.rsplit('-').next(),
            Some("headset" | "headphone" | "headphones")
        )
    })
}

fn replace(previous: &mut Vec<Node>, mut rows: Vec<Node>) -> bool {
    rows.sort_unstable_by_key(|node| node.index);
    fn key(node: &Node) -> (u32, &str, bool) {
        (node.index, &node.id, node.headphones)
    }
    let changed = !previous.iter().map(key).eq(rows.iter().map(key));
    *previous = rows;
    changed
}

#[derive(Default)]
struct Devices {
    defaults: (Option<String>, Option<String>),
    outputs: Vec<Node>,
    inputs: Vec<Node>,
    apps: Vec<Node>,
}

impl Devices {
    fn output(&self) -> Option<usize> {
        self.outputs
            .iter()
            .position(|d| Some(&d.id) == self.defaults.0.as_ref())
    }

    fn input(&self) -> Option<usize> {
        self.inputs
            .iter()
            .position(|d| Some(&d.id) == self.defaults.1.as_ref())
    }

    fn snapshot(&self) -> AudioSnapshot {
        let output = self.output();
        let input = self.input();
        let sink = output.map(|i| &self.outputs[i]);
        let mic = input.map(|i| &self.inputs[i]);
        AudioSnapshot {
            output,
            input,
            headphones: self
                .outputs
                .iter()
                .enumerate()
                .filter_map(|(i, d)| d.headphones.then_some(i))
                .collect(),
            outputs: self.outputs.iter().map(|d| d.title.clone()).collect(),
            inputs: self.inputs.iter().map(|d| d.title.clone()).collect(),
            volume: sink.map_or(0, Node::percent),
            muted: sink.is_some_and(|d| d.muted),
            mic_on: mic.is_some_and(|d| !d.muted),
            mic_volume: mic.map_or(0, Node::percent),
            apps: self
                .apps
                .iter()
                .map(|s| (s.title.clone(), s.percent()))
                .collect(),
        }
    }

    fn action(&self, request: Request, rev: u64, settings: Settings) -> Result<Action<'_>> {
        if settings.read_only {
            return Err(Feedback::Denied);
        }
        if request.revision != rev {
            return Err(Feedback::Stale);
        }
        let sink = || {
            self.output()
                .map(|i| &self.outputs[i])
                .ok_or(Feedback::Stale)
        };
        let scale = |node: &Node, level| {
            if matches!(request.command, Command::Lower(..)) {
                if node.percent() <= level {
                    return Err(Feedback::Stale);
                }
                node.scaled(level, level)
            } else {
                node.scaled(level, settings.volume_limit.min(100))
            }
        };
        Ok(match request.command {
            Command::Set(Slider::Volume, level) | Command::Lower(Slider::Volume, level) => {
                let node = sink()?;
                Action::Volume(&node.id, scale(node, level)?)
            }
            Command::Set(Slider::App(i), level) | Command::Lower(Slider::App(i), level)
                if settings.panel =>
            {
                let app = self.apps.get(i).ok_or(Feedback::Stale)?;
                Action::Stream(app.index, scale(app, level)?)
            }
            Command::Mute => {
                let node = sink()?;
                Action::Mute(&node.id, !node.muted)
            }
            Command::Set(Slider::Microphone, level) | Command::Lower(Slider::Microphone, level) => {
                let node = &self.inputs[self.input().ok_or(Feedback::Stale)?];
                Action::InputVolume(&node.id, scale(node, level)?)
            }
            Command::Mic => {
                let node = &self.inputs[self.input().ok_or(Feedback::Stale)?];
                Action::Microphone(&node.id, !node.muted)
            }
            Command::SelectOutput(i) => {
                Action::Output(&self.outputs.get(i).ok_or(Feedback::Stale)?.id)
            }
            Command::SelectInput(i) => {
                Action::Input(&self.inputs.get(i).ok_or(Feedback::Stale)?.id)
            }
            Command::Cancel(Module::Audio | Module::Mic) => return Err(Feedback::Cancelled),
            _ => return Err(Feedback::Stale),
        })
    }
}

enum Action<'a> {
    Volume(&'a str, ChannelVolumes),
    Stream(u32, ChannelVolumes),
    Mute(&'a str, bool),
    Microphone(&'a str, bool),
    InputVolume(&'a str, ChannelVolumes),
    Output(&'a str),
    Input(&'a str),
}

impl Action<'_> {
    fn refresh(&self) -> Mask {
        match self {
            Self::Volume(..) | Self::Mute(..) => Mask::SINK,
            Self::Microphone(..) | Self::InputVolume(..) => Mask::SOURCE,
            Self::Stream(..) => Mask::SINK_INPUT,
            Self::Output(..) | Self::Input(..) => Mask::SERVER,
        }
    }

    fn send(self, ctx: &mut Context) {
        let callback = Callback::success;
        let mut info = ctx.introspect();
        match self {
            Self::Volume(id, levels) => {
                info.set_sink_volume_by_name(id, &levels, Some(Box::new(callback)))
            }
            Self::Stream(i, levels) => {
                info.set_sink_input_volume(i, &levels, Some(Box::new(callback)))
            }
            Self::Mute(id, mute) => info.set_sink_mute_by_name(id, mute, Some(Box::new(callback))),
            Self::InputVolume(id, levels) => {
                info.set_source_volume_by_name(id, &levels, Some(Box::new(callback)))
            }
            Self::Microphone(id, mute) => {
                info.set_source_mute_by_name(id, mute, Some(Box::new(callback)))
            }
            Self::Output(id) => ctx.set_default_sink(id, callback),
            Self::Input(id) => ctx.set_default_source(id, callback),
        };
    }
}
