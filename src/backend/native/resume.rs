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
    os::fd::OwnedFd,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{Interest, unix::AsyncFd},
    sync::watch,
};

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
            // A permanent timerfd restriction leaves us waiting only for
            // a login capability change. Never retire the outer watcher.
            _ = clock_events(&inbox), if missing => {
                if login.changed().await.is_err() { return; }
            }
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

fn arm() -> io::Result<AsyncFd<OwnedFd>> {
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
    owned_reader(fd)
}

fn advanced(upper: &mut Timespec, (lower, next): (Timespec, Timespec)) -> bool {
    // Wall clock adjustments alone cannot advance this offset.
    lower > std::mem::replace(upper, next)
}

fn retry_delay(error: &io::Error, previous: Duration) -> Option<Duration> {
    use io::ErrorKind::{InvalidInput, PermissionDenied, Unsupported};
    match error.kind() {
        PermissionDenied | Unsupported | InvalidInput => None,
        _ => Some((previous * 2).clamp(Duration::from_secs(1), Duration::from_secs(60))),
    }
}

async fn clock_events(inbox: &Inbox) {
    let (_, mut upper) = suspended();
    let mut delay = Duration::ZERO;
    loop {
        // Replace the fd and its readiness registration on every cancellation.
        // Sampling after arming also covers time spent in retry or rearm.
        let clock = arm();
        if advanced(&mut upper, suspended()) {
            inbox.resume();
        }
        let result = match clock {
            Ok(clock) => {
                clock
                    .async_io(Interest::READABLE, |fd| {
                        match rustix::io::retry_on_intr(|| rustix::io::read(fd, &mut [0; 8])) {
                            Err(Errno::CANCELED) => Ok(()),
                            Err(error) => Err(error.into()),
                            Ok(_) => Err(io::Error::other("clock sentinel expired")),
                        }
                    })
                    .await
            }
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            let Some(wait) = retry_delay(&error, delay) else {
                return;
            };
            delay = wait;
            tokio::time::sleep(wait).await;
        } else {
            delay = Duration::ZERO;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_cancellations_and_registration_gaps_only_count_suspend_time() {
        let time = |tv_sec| Timespec { tv_sec, tv_nsec: 0 };
        let mut upper = time(1);
        // A clock correction with scheduling jitter. The brackets overlap.
        assert!(!advanced(&mut upper, (time(0), time(2))));
        assert!(advanced(&mut upper, (time(5), time(6))));
        assert!(!advanced(&mut upper, (time(5), time(6))));
        // The offset also advances when the system sleeps during a retry.
        assert!(advanced(&mut upper, (time(8), time(9))));
        assert!(!advanced(&mut upper, (time(8), time(9))));
    }

    #[test]
    fn timerfd_errors_back_off_but_sandbox_denials_do_not_poll() {
        let mut delay = Duration::ZERO;
        for seconds in [1, 2, 4, 8, 16, 32, 60, 60] {
            delay = retry_delay(&Errno::MFILE.into(), delay).unwrap();
            assert_eq!(delay, Duration::from_secs(seconds));
        }
        for error in [Errno::PERM, Errno::NOSYS, Errno::INVAL] {
            assert_eq!(retry_delay(&error.into(), delay), None);
        }
    }
}
