//! Follow a single configuration path, including editor renames, late XDG
//! directory creation, and Home Manager installing a new immutable symlink.
use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use std::{
    ffi::OsString,
    io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::Path,
};

pub(super) struct Watch {
    id: i32,
    next: OsString,
    direct: bool,
}

pub(super) fn watch(path: &Path) -> io::Result<(OwnedFd, Watch)> {
    let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
    let watcher = arm(&fd, path)?;
    Ok((fd, watcher))
}

fn arm(fd: &OwnedFd, path: &Path) -> io::Result<Watch> {
    let parent = path
        .ancestors()
        .skip(1)
        .find(|p| p.is_dir())
        .ok_or_else(|| io::Error::other("no configuration directory"))?;
    let next = path
        .strip_prefix(parent)
        .ok()
        .and_then(|p| p.iter().next())
        .ok_or_else(|| io::Error::other("no configuration filename"))?;
    let id = inotify::add_watch(
        fd,
        parent,
        WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_TO
            | WatchFlags::MOVED_FROM
            | WatchFlags::CREATE
            | WatchFlags::DELETE
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF,
    )?;
    Ok(Watch {
        id,
        next: next.into(),
        direct: path.parent() == Some(parent),
    })
}

impl Watch {
    pub fn changed(&mut self, fd: &OwnedFd, path: &Path) -> io::Result<bool> {
        let mut buf = [MaybeUninit::uninit(); 4096];
        let mut reader = inotify::Reader::new(fd, &mut buf);
        let mut dirty = false;
        let mut rearm = false;
        loop {
            let event = match reader.next() {
                Ok(event) => event,
                Err(rustix::io::Errno::AGAIN) => break,
                Err(e) => return Err(e.into()),
            };
            if event.events().contains(ReadFlags::QUEUE_OVERFLOW) {
                rearm = true;
            }
            if event.wd() != self.id {
                continue; // e.g. IN_IGNORED from removing a previous watch
            }
            let Some(name) = event.file_name() else {
                rearm = true;
                continue;
            };
            if self.next.as_bytes() != name.to_bytes() {
                continue;
            }
            if !self.direct {
                rearm = true;
            } else if !event.events().contains(ReadFlags::CREATE) || path.is_symlink() {
                // Regular files may still be empty on CREATE. Symlinks are
                // installed in a single operation and never emit CLOSE_WRITE.
                dirty = true;
            }
        }
        if rearm {
            let new = arm(fd, path)?;
            if new.id != self.id {
                // A moved directory can live indefinitely at its new path.
                // A deleted directory may already have lost its watch.
                match inotify::remove_watch(fd, self.id) {
                    Ok(()) | Err(rustix::io::Errno::INVAL) => {}
                    Err(e) => return Err(e.into()),
                }
            }
            *self = new;
            dirty |= self.direct && (path.is_file() || path.is_symlink());
        }
        Ok(dirty)
    }
}
