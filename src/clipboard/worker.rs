use super::{Command, Ping, Result, Settings, Snapshot, Status, wayland::State};
use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};
use std::{
    io::{ErrorKind, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use wayland_client::{Connection, backend::WaylandError};

const CAPACITY: usize = 16;
const START_FAILED: &str = "无法启动剪贴板服务";

struct Shared {
    next: Mutex<Option<Snapshot>>,
    stopped: AtomicBool,
    ping: Ping,
}

impl Shared {
    fn publish(&self, snapshot: Snapshot) {
        let wake = self
            .next
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .replace(snapshot)
            .is_none();
        if wake {
            self.ping.ping();
        }
    }
}

pub(super) struct Worker {
    shared: Arc<Shared>,
    commands: SyncSender<Command>,
    wake: UnixStream,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(settings: Settings, archive: super::Archive, ping: Ping) -> Result<Self> {
        let (wake, reader) = UnixStream::pair().map_err(|_| START_FAILED)?;
        wake.set_nonblocking(true).map_err(|_| START_FAILED)?;
        reader.set_nonblocking(true).map_err(|_| START_FAILED)?;
        let (commands, receiver) = mpsc::sync_channel(CAPACITY);
        let shared = Arc::new(Shared {
            next: Mutex::default(),
            stopped: AtomicBool::new(false),
            ping,
        });
        let frontend = shared.clone();
        let thread = thread::Builder::new()
            .name("ses-clipboard".into())
            .spawn(move || {
                // Discard the entire protocol state on failure. Even an
                // unwinding worker must invalidate the UI's old previews.
                let result = std::panic::catch_unwind(|| {
                    serve(settings, archive, reader, receiver, &frontend)
                });
                if !frontend.stopped.load(Ordering::Acquire) {
                    let status = result
                        .ok()
                        .and_then(|r| r.err())
                        .unwrap_or(Status::Unavailable);
                    frontend.publish(Snapshot {
                        status,
                        items: Vec::new(),
                    });
                }
            })
            .map_err(|_| START_FAILED)?;
        Ok(Self {
            shared,
            commands,
            wake,
            thread: Some(thread),
        })
    }

    pub fn send(&self, command: Command) -> Result<()> {
        self.commands.try_send(command).map_err(|_| "剪贴板繁忙")?;
        match (&self.wake).write_all(&[1]) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(()),
            Err(_) => Err("剪贴板服务不可用"),
        }
    }

    pub fn take(&self) -> Option<Snapshot> {
        self.shared
            .next
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        let _ = self.wake.shutdown(Shutdown::Both);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

// Use only the explicitly named display. A pre-opened WAYLAND_SOCKET is
// single-use and cannot safely be shared with a second protocol connection.
fn display() -> Option<Connection> {
    if std::env::var_os("WAYLAND_SOCKET").is_some() {
        return None;
    }
    let name = PathBuf::from(std::env::var_os("WAYLAND_DISPLAY")?);
    let path = if name.is_absolute() {
        name
    } else {
        let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
        if !dir.is_absolute() || name.components().count() != 1 {
            return None;
        }
        dir.join(name)
    };
    let addr = SocketAddrUnix::new(path).ok()?;
    let fd = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .ok()?;
    connect(&fd, &addr).ok()?;
    Connection::from_socket(UnixStream::from(fd)).ok()
}

fn serve(
    settings: Settings,
    archive: super::Archive,
    mut reader: UnixStream,
    commands: Receiver<Command>,
    shared: &Shared,
) -> std::result::Result<(), Status> {
    let conn = display().ok_or(Status::Unavailable)?;
    let mut queue = conn.new_event_queue::<State>();
    let qh = queue.handle();
    let mut state = State::new(settings, archive, &conn, &qh);
    let setup = Instant::now() + Duration::from_secs(4);
    while !shared.stopped.load(Ordering::Acquire) {
        queue
            .dispatch_pending(&mut state)
            .map_err(|_| Status::Unavailable)?;
        let deadline = match state.status {
            Status::Ready => None,
            Status::Loading if Instant::now() < setup => Some(setup),
            Status::Loading => return Err(Status::Unavailable),
            status => return Err(status),
        };
        for command in commands.try_iter().take(CAPACITY) {
            if shared.stopped.load(Ordering::Acquire) {
                return Ok(());
            }
            state.command(command, &qh);
        }
        if let Some(snapshot) = state.snapshot() {
            shared.publish(snapshot);
        }
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let flushing = match conn.flush() {
            Ok(()) => false,
            Err(WaylandError::Io(err)) if err.kind() == ErrorKind::WouldBlock => true,
            Err(_) => return Err(Status::Unavailable),
        };
        let ready = state
            .transfers
            .wait(&conn, &reader, flushing, deadline)
            .map_err(|_| Status::Unavailable)?;
        if shared.stopped.load(Ordering::Acquire) {
            return Ok(());
        }
        if ready.wayland {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(err))
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(_) => return Err(Status::Unavailable),
            }
        } else {
            drop(guard);
        }
        if ready.commands {
            match reader.read(&mut [0; 128]) {
                Ok(0) => return Ok(()),
                Ok(_) => {}
                Err(err)
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(_) => return Err(Status::Unavailable),
            }
            continue;
        }
        state.advance(&ready);
    }
    Ok(())
}
