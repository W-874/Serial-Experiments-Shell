//! Use logind on an already-open system connection. Without it, let Linux
//! wake the worker on a clock discontinuity, not a periodic timer.
use super::{
    Bus, Inbox, Result, Signals,
    bus::{Backoff, LOGIN, LOGIN_PATH, Login},
    owned_reader, revision,
};
use dbus::message::MatchRule;
use rustix::{
    io::Errno,
    time::{
        ClockId, Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec,
        clock_gettime, timerfd_create, timerfd_settime,
    },
};
use std::{
    io,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{io::Interest, sync::watch};

/// Drop the login capability on owner loss, connection failure and cancellation.
struct Active<'a>(&'a watch::Sender<Option<Login>>);

impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.send_replace(None);
    }
}

pub(super) async fn system(bus: &Bus, login: &watch::Sender<Option<Login>>, inbox: &Inbox) {
    let mut delay = Backoff::default();
    loop {
        let since = Instant::now();
        let _ = watch_sleep(bus, login, inbox).await;
        if since.elapsed() >= Duration::from_secs(10) {
            delay = Backoff::default();
        }
        delay.wait(&bus.counts).await;
    }
}

/// Register no clock fd while an authenticated logind listener is active.
/// A restricted environment that blocks timerfd must not prevent operation
/// of the providers or lead to an unbounded immediate retry loop.
pub(super) async fn fallback(mut login: watch::Receiver<Option<Login>>, inbox: Arc<Inbox>) {
    loop {
        let missing = login.borrow_and_update().is_none();
        tokio::select! {
            biased;
            changed = login.changed() => { if changed.is_err() { return; } }
            _ = clock_events(&inbox), if missing => return,
        }
    }
}

// Only BOOTTIME includes time spent suspended. Bracket the sample with
// MONOTONIC reads so a context switch cannot look like a suspend.
fn suspended() -> (Timespec, Timespec) {
    let before = clock_gettime(ClockId::Monotonic);
    let boot = clock_gettime(ClockId::Boottime);
    let after = clock_gettime(ClockId::Monotonic);
    (boot - after, boot - before)
}

async fn clock_events(inbox: &Inbox) -> io::Result<()> {
    let fd = timerfd_create(
        TimerfdClockId::Realtime,
        TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC,
    )?;
    // Linux timerfd_resume notifies CANCEL_ON_SET listeners. Use an
    // absolute deadline at the end of the kernel's nanosecond range.
    // There is no interval, no periodic activity and no wake-from-sleep alarm.
    timerfd_settime(
        &fd,
        TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
        &Itimerspec {
            it_interval: Timespec::default(),
            it_value: Timespec {
                tv_sec: i64::MAX / 1_000_000_000,
                tv_nsec: 0,
            },
        },
    )?;
    let clock = owned_reader(fd)?;
    let (_, mut upper) = suspended();
    loop {
        clock
            .async_io(Interest::READABLE, |fd| {
                match rustix::io::retry_on_intr(|| rustix::io::read(fd, &mut [0; 8])) {
                    Err(Errno::CANCELED) => Ok(()),
                    Err(error) => Err(error.into()),
                    Ok(_) => Err(io::Error::other("clock sentinel expired")),
                }
            })
            .await?;
        let (lower, next) = suspended();
        // Ignore wall clock adjustments (e.g. time synchronization).
        if lower > upper {
            inbox.resume();
        }
        upper = next;
    }
}

async fn watch_sleep(bus: &Bus, login: &watch::Sender<Option<Login>>, inbox: &Inbox) -> Result<()> {
    let mut owner_changes = bus.watch_owner(LOGIN).await?;
    loop {
        if let Some(owner) = bus.owner(LOGIN).await? {
            let mut events = Signals::new(bus);
            events
                .add(
                    MatchRule::new_signal("org.freedesktop.login1.Manager", "PrepareForSleep")
                        .with_path(LOGIN_PATH)
                        .with_strict_sender(owner.clone()),
                    None,
                )
                .await?;
            login.send_replace(Some(Login {
                bus: bus.clone(),
                owner,
                token: revision(),
            }));
            let _owner = Active(login);
            loop {
                tokio::select! {
                    biased;
                    change = owner_changes.recv() => { change?; break; }
                    msg = events.recv() => {
                        if msg?.get1::<bool>() == Some(false) { inbox.resume(); }
                    }
                }
            }
        } else {
            owner_changes.recv().await?;
        }
    }
}
