//! Watch the directory so editors replacing config.toml by rename still work.
//! If an XDG subdirectory doesn't exist, follow its creation without polling.
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use std::{io, mem::MaybeUninit, os::fd::OwnedFd, path::Path};

pub(super) fn watch(path: &Path) -> io::Result<OwnedFd> {
    let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
    arm(&fd, path)?;
    Ok(fd)
}
fn arm(fd: &OwnedFd, path: &Path) -> io::Result<()> {
    let parent = path
        .ancestors()
        .skip(1)
        .find(|p| p.is_dir())
        .ok_or_else(|| io::Error::other("no configuration directory"))?;
    inotify::add_watch(
        fd,
        parent,
        WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_TO
            | WatchFlags::CREATE
            | WatchFlags::DELETE
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF,
    )?;
    Ok(())
}
pub(super) fn changed(fd: &OwnedFd, path: &Path) -> io::Result<bool> {
    let mut buf = [MaybeUninit::uninit(); 4096];
    let mut reader = inotify::Reader::new(fd, &mut buf);
    let mut dirty = false;
    let mut rearm = false;
    loop {
        match reader.next() {
            Ok(ev) => {
                if let Some(name) = ev.file_name() {
                    use std::os::unix::ffi::OsStrExt;
                    if path
                        .file_name()
                        .is_some_and(|f| f.as_bytes() == name.to_bytes())
                    {
                        if !ev.events().contains(inotify::ReadFlags::CREATE) {
                            dirty = true;
                        }
                    } else if path.ancestors().skip(1).any(|p| {
                        p.file_name()
                            .is_some_and(|f| f.as_bytes() == name.to_bytes())
                    }) {
                        rearm = true;
                    }
                } else {
                    rearm = true;
                }
            }
            Err(rustix::io::Errno::AGAIN) => break,
            Err(e) => return Err(e.into()),
        }
    }
    if rearm {
        arm(fd, path)?;
        dirty |= path.is_file();
    }
    Ok(dirty)
}
