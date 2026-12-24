//! Reap only SES-launched applications. No global SIGCHLD handler, waitpid(-1),
//! or thread per running window. Dropping SES never sends children a signal.
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    process::{Pid, PidfdFlags, pidfd_open},
};
use std::{
    io::{self, Read, Write},
    os::unix::{net::UnixStream, process::CommandExt},
    process::{Child, Command, Stdio},
    sync::{Mutex, MutexGuard},
    thread,
    time::Duration,
};

struct Queue {
    wake: UnixStream,
    pending: Vec<Child>,
    // Includes outstanding spawn reservations while the mutex is released.
    count: usize,
}

static QUEUE: Mutex<Option<Queue>> = Mutex::new(None);

fn queue() -> MutexGuard<'static, Option<Queue>> {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn spawn(program: &mut Command, token: Option<&str>) -> io::Result<()> {
    {
        let mut state = queue();
        if state.is_none() {
            let (wake, listener) = UnixStream::pair()?;
            wake.set_nonblocking(true)?;
            listener.set_nonblocking(true)?;
            thread::Builder::new()
                .name("ses-reap".into())
                .spawn(move || run(listener))?;
            *state = Some(Queue {
                wake,
                pending: Vec::new(),
                count: 0,
            });
        }
        let current = state.as_mut().unwrap();
        if current.count >= 512 {
            return Err(io::Error::other("too many live children"));
        }
        current.count += 1;
    }
    program.env_remove("XDG_ACTIVATION_TOKEN");
    if let Some(token) = token {
        program.env("XDG_ACTIVATION_TOKEN", token);
    }
    let child = program
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("INVOCATION_ID")
        .env_remove("WATCHDOG_PID")
        .env_remove("WATCHDOG_USEC")
        .env_remove("NOTIFY_SOCKET")
        .env_remove("LISTEN_FDS")
        .env_remove("LISTEN_PID")
        .env_remove("WAYLAND_SOCKET")
        .env_remove("DESKTOP_STARTUP_ID")
        .spawn();
    let mut state = queue();
    let current = state.as_mut().unwrap();
    let result = match child {
        Ok(child) => {
            current.pending.push(child);
            Ok(())
        }
        Err(error) => {
            current.count -= 1;
            Err(error)
        }
    };
    // WouldBlock implies the listener already has a wakeup queued.
    let _ = current.wake.write_all(&[1]);
    result
}

fn run(mut listener: UnixStream) {
    let mut children = Vec::new();
    let mut finished = 0;
    loop {
        {
            let mut state = queue();
            let current = state.as_mut().unwrap();
            current.count -= finished;
            if current.count == 0 {
                *state = None;
                return;
            }
            for child in current.pending.drain(..) {
                let fd = pidfd_open(Pid::from_child(&child), PidfdFlags::empty()).ok();
                children.push((child, fd));
            }
        }
        let mut events = vec![PollFd::new(&listener, PollFlags::IN)];
        events.extend(
            children
                .iter()
                .filter_map(|(_, fd)| fd.as_ref().map(|fd| PollFd::new(fd, PollFlags::IN))),
        );
        // Older kernels or a restricted environment may not support pidfds.
        let timeout = (events.len() <= children.len()).then_some(Timespec {
            tv_sec: 2,
            tv_nsec: 0,
        });
        if let Err(error) = poll(&mut events, timeout.as_ref())
            && error != rustix::io::Errno::INTR
        {
            thread::sleep(Duration::from_secs(1));
        }
        drop(events);
        let _ = listener.read(&mut [0; 1024]);
        let before = children.len();
        children.retain_mut(|(child, _)| match child.try_wait() {
            Ok(status) => status.is_none(),
            Err(error) => error.kind() == io::ErrorKind::Interrupted,
        });
        finished = before - children.len();
    }
}
