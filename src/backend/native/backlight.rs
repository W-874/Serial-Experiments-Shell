//! sysfs provides current and effective levels. logind authorizes writes for the
//! caller's session. No helper program, permission change or user-supplied path.
use super::{
    BacklightSnapshot, Command, Feedback, Request, Result, Service, Slider, Status,
    bus::{Kind, LOGIN, Login, Pool},
    owned_reader, revision,
};
use rustix::{
    fs::inotify::{self, CreateFlags, WatchFlags},
    net::{self, AddressFamily, RecvFlags, SocketFlags, SocketType, netlink},
};
use std::{
    fs, io,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::Path,
};
use tokio::io::{Interest, unix::AsyncFd};

const ROOT: &str = "/sys/class/backlight";
const SESSION: &str = "/org/freedesktop/login1/session/auto";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    name: String,
    inode: u64,
    maximum: u32,
}

fn failure(e: io::Error) -> Feedback {
    match e.kind() {
        io::ErrorKind::PermissionDenied => Feedback::Denied,
        _ => Feedback::Failed,
    }
}

fn number(dir: &Path, field: &str) -> Result<u32> {
    fs::read_to_string(dir.join(field))
        .map_err(failure)?
        .trim()
        .parse()
        .map_err(|_| Feedback::Failed)
}

fn candidate(dir: &Path) -> Result<(u8, Target, BacklightSnapshot)> {
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(Feedback::Failed)?;
    let inode = dir.metadata().map_err(failure)?.ino();
    let priority = match fs::read_to_string(dir.join("type"))
        .map_err(failure)?
        .trim()
    {
        "raw" => 0,
        "platform" => 1,
        "firmware" => 2,
        _ => 3,
    };
    let maximum = number(dir, "max_brightness")?;
    let current = number(dir, "brightness")?;
    if maximum == 0 || current > maximum {
        return Err(Feedback::Failed);
    }
    let actual = number(dir, "actual_brightness")
        .ok()
        .filter(|n| *n <= maximum);
    Ok((
        priority,
        Target {
            name: name.to_owned(),
            inode,
            maximum,
        },
        BacklightSnapshot {
            device: crate::backend::label(name),
            current,
            maximum,
            actual,
            writable: false,
        },
    ))
}

fn detect(root: &Path) -> Result<Option<(Target, BacklightSnapshot)>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(failure(e)),
    };
    let mut error = None;
    let device = entries
        .filter_map(|entry| {
            entry
                .map_err(failure)
                .and_then(|e| candidate(&e.path()))
                .inspect_err(|reason| {
                    if error.is_none() || *reason == Feedback::Denied {
                        error = Some(*reason);
                    }
                })
                .ok()
        })
        .min_by(|(a, x, _), (b, y, _)| (a, &x.name).cmp(&(b, &y.name)));
    match device {
        Some((_, target, data)) => Ok(Some((target, data))),
        None => error.map_or(Ok(None), Err),
    }
}

enum Events {
    Kernel(AsyncFd<OwnedFd>),
    Files(AsyncFd<OwnedFd>),
}

impl Events {
    fn kernel() -> io::Result<Self> {
        let fd = net::socket_with(
            AddressFamily::NETLINK,
            SocketType::DGRAM,
            SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
            Some(netlink::KOBJECT_UEVENT),
        )?;
        net::bind(&fd, &netlink::SocketAddrNetlink::new(0, 1))?;
        Ok(Self::Kernel(owned_reader(fd)?))
    }

    fn files(root: &Path) -> io::Result<Self> {
        let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        inotify::add_watch(
            &fd,
            root,
            WatchFlags::CREATE
                | WatchFlags::DELETE
                | WatchFlags::MOVED_TO
                | WatchFlags::MOVED_FROM
                | WatchFlags::DELETE_SELF,
        )?;
        for entry in fs::read_dir(root)?.flatten() {
            let _ = inotify::add_watch(
                &fd,
                entry.path(),
                WatchFlags::CLOSE_WRITE | WatchFlags::DELETE_SELF,
            );
        }
        Ok(Self::Files(owned_reader(fd)?))
    }

    async fn wait(watcher: &Option<Self>) -> io::Result<()> {
        match watcher {
            Some(source) => source.changed().await,
            None => std::future::pending().await,
        }
    }

    async fn changed(&self) -> io::Result<()> {
        let mut buf = [0u8; 4096];
        match self {
            Self::Kernel(fd) => loop {
                let event = fd
                    .async_io(Interest::READABLE, |fd| {
                        let (size, _, from) = net::recvfrom(fd, &mut buf[..], RecvFlags::empty())?;
                        let kernel = from
                            .and_then(|a| netlink::SocketAddrNetlink::try_from(a).ok())
                            .is_some_and(|a| a.pid() == 0);
                        Ok(kernel
                            && buf[..size]
                                .split(|b| *b == 0)
                                .any(|key| key == b"SUBSYSTEM=backlight"))
                    })
                    .await;
                match event {
                    Ok(true) => return Ok(()),
                    Ok(false) => {}
                    Err(e)
                        if e.raw_os_error() == Some(rustix::io::Errno::NOBUFS.raw_os_error()) =>
                    {
                        return Ok(());
                    }
                    Err(e) => return Err(e),
                }
            },
            Self::Files(fd) => {
                fd.async_io(Interest::READABLE, |fd| {
                    rustix::io::read(fd, &mut buf[..])?;
                    Ok(())
                })
                .await
            }
        }
    }
}

fn level(maximum: u32, percent: u8) -> u32 {
    ((u64::from(maximum) * u64::from(percent.clamp(5, 100)) + 50) / 100).max(1) as u32
}

async fn set(login: &Login, target: &Target, percent: u8) -> Result<()> {
    let bus = &login.bus;
    let owner = bus.owner(LOGIN).await?.ok_or(Feedback::Stale)?;
    if owner != login.owner {
        return Err(Feedback::Stale);
    }
    // Recheck identity after asynchronous discovery and before SetBrightness.
    let (_, current, _) = candidate(&Path::new(ROOT).join(&target.name)).map_err(|err| {
        if err == Feedback::Denied {
            err
        } else {
            Feedback::Stale
        }
    })?;
    if current != *target {
        return Err(Feedback::Stale);
    }
    bus.call(
        &owner,
        SESSION,
        "org.freedesktop.login1.Session",
        "SetBrightness",
        (
            "backlight",
            target.name.as_str(),
            level(target.maximum, percent),
        ),
    )
    .await
}

pub(super) async fn run(service: &mut Service<BacklightSnapshot>, pool: &mut Pool) -> Result<()> {
    let mut link = pool.login.subscribe();
    let mut system_bus = None;
    let root = Path::new(ROOT);
    // A hardware hotkey can produce only a uevent, while an external
    // program writing brightness can produce only a file notification.
    let mut kernel = Events::kernel().ok();
    let mut files = Events::files(root).ok();
    if kernel.is_none() && files.is_none() {
        return Err(Feedback::Denied);
    }
    let mut identity = revision();
    let mut target = None;
    let mut session = None;
    let mut last = None;
    let mut feedback = Feedback::Idle;
    let mut pending: Option<Request> = None;
    let mut reply = None;
    loop {
        let settings = *service.settings.borrow_and_update();
        let (current, mut data) = match detect(root)? {
            Some((t, data)) => (Some(t), data),
            None => (None, BacklightSnapshot::default()),
        };
        // Reading sysfs, including hotplug monitoring, needs no bus.
        let login = if current.is_some() && !settings.read_only {
            system_bus.get_or_insert_with(|| pool.get(Kind::System));
            link.borrow_and_update().clone()
        } else {
            system_bus = None;
            None
        };
        let token = login.as_ref().map(|login| login.token);
        if current != target || token != session {
            session = token;
            identity = revision();
            target = current;
            feedback = Feedback::Idle;
        }
        data.writable = target.is_some() && !settings.read_only && login.is_some();
        if reply.is_some() || last.as_ref() != Some(&(data.clone(), feedback, identity)) {
            let status = if target.is_some() {
                Status::Ready
            } else {
                Status::Unsupported
            };
            service
                .tx
                .publish_reply(identity, status, data.clone(), feedback, reply.take());
            last = Some((data.clone(), feedback, identity));
        }
        if let Some(req) = pending.take() {
            feedback = match (&target, &login, req.command) {
                _ if settings.read_only => Feedback::Denied,
                (Some(t), Some(login), Command::Set(Slider::Brightness, pct))
                    if req.revision == identity =>
                {
                    service
                        .tx
                        .publish(identity, Status::Ready, data, Feedback::Applying);
                    last = None;
                    tokio::select! {
                        biased;
                        changed = link.changed() => { changed.map_err(|_| Feedback::Stale)?; Feedback::Stale }
                        reply = set(login,t,pct) => reply.err().unwrap_or(Feedback::Success),
                    }
                }
                _ => Feedback::Stale,
            };
            reply = Some((req.ticket, feedback));
            continue;
        }
        tokio::select! {
            biased;
            changed = service.settings.changed() => { if changed.is_err() { return Ok(()); } }
            changed = link.changed(), if system_bus.is_some() => { changed.map_err(|_| Feedback::Stale)?; }
            event = Events::wait(&kernel) => {
                if event.is_err() {
                    kernel = None;
                    if files.is_none() { return Err(Feedback::Failed); }
                }
            }
            event = Events::wait(&files) => {
                // Refresh directory watches for new/replaced backlight devices.
                files = event.ok().and_then(|_| Events::files(root).ok());
                if files.is_none() && kernel.is_none() { return Err(Feedback::Failed); }
            }
            req = service.commands.recv() => {
                let Some(mut latest) = req else { return Ok(()); };
                // Only one write in flight. Collapse the tail while logind replies.
                while latest.ticket == 0 && let Ok(newer) = service.commands.try_recv() {
                    latest = newer;
                }
                pending = Some(latest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_floor_and_overflow_safe_rounding() {
        assert_eq!(level(1515, 0), 76);
        assert_eq!(level(1, 5), 1);
        assert_eq!(level(1515, 50), 758);
        assert_eq!(level(u32::MAX, 255), u32::MAX);
    }

    #[test]
    fn no_fixed_driver_name_and_actual_is_distinct() {
        let path =
            std::env::temp_dir().join(format!("ses-light-{}-{}", std::process::id(), revision()));
        let dir = path.join("synthetic");
        fs::create_dir(&path).unwrap();
        assert_eq!(detect(&path).unwrap(), None);
        fs::create_dir(&dir).unwrap();
        for (key, value) in [
            ("type", "platform"),
            ("max_brightness", "120"),
            ("brightness", "30"),
            ("actual_brightness", "60"),
        ] {
            fs::write(dir.join(key), value).unwrap();
        }
        let (_, reading) = detect(&path).unwrap().unwrap();
        assert_eq!(reading.device, "synthetic");
        assert_eq!(reading.current, 30);
        assert_eq!(reading.percent(), Some(50));
        fs::remove_file(dir.join("actual_brightness")).unwrap();
        assert_eq!(detect(&path).unwrap().unwrap().1.percent(), Some(25));
        fs::write(dir.join("brightness"), "invalid").unwrap();
        assert_eq!(detect(&path), Err(Feedback::Failed));
        assert_eq!(
            failure(io::ErrorKind::PermissionDenied.into()),
            Feedback::Denied
        );
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(detect(&path).unwrap(), None);
        fs::remove_dir(path).unwrap();
    }
}
