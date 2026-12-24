//! Invalidate a single desktop index between opens without a resident worker.
//! No event-loop registration: the next loader checks for a queued change.
//! On overflow, inaccessible paths or a missing watch, fall back to a scan.
use rustix::{
    fs::inotify::{self, CreateFlags, WatchFlags},
    io::Errno,
};
use std::{
    fs::Metadata,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(PartialEq)]
struct Stamp(u64, u64, i64, i64);

impl From<&Metadata> for Stamp {
    fn from(meta: &Metadata) -> Self {
        Self(meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
    }
}

pub(super) struct Changes {
    fd: OwnedFd,
    paths: Vec<(PathBuf, Option<Stamp>)>,
    since: Instant,
}

impl Changes {
    pub(super) fn new() -> Option<Self> {
        Some(Self {
            fd: inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).ok()?,
            paths: Vec::new(),
            since: Instant::now(),
        })
    }

    pub(super) fn watch(&self, path: &Path) -> Option<()> {
        let flags = WatchFlags::ONLYDIR
            | WatchFlags::CREATE
            | WatchFlags::DELETE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::MOVE_SELF
            | WatchFlags::DELETE_SELF
            | WatchFlags::ATTRIB
            | WatchFlags::MODIFY
            | WatchFlags::CLOSE_WRITE;
        inotify::add_watch(&self.fd, path, flags).ok()?;
        Some(())
    }

    // Missing XDG directories can appear later. A Nix profile can also
    // redirect an existing path without touching the watched directory.
    pub(super) fn track(&mut self, path: &Path, meta: Option<&Metadata>) -> Option<()> {
        if self.paths.len() >= 1024 {
            return None;
        }
        self.paths.push((path.to_owned(), meta.map(Stamp::from)));
        Some(())
    }

    pub(super) fn current(&self) -> bool {
        // TryExec prerequisites may be installed away from applications/.
        // Recheck those on a later open, never on an idle timer.
        if self.since.elapsed() >= Duration::from_secs(60) {
            return false;
        }
        let mut buf = [MaybeUninit::uninit(); 4096];
        let mut events = inotify::Reader::new(&self.fd, &mut buf);
        matches!(events.next(), Err(Errno::AGAIN))
            && self
                .paths
                .iter()
                .all(|(path, before)| path.metadata().ok().as_ref().map(Stamp::from) == *before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn unchanged_trees_survive_reopens_and_edits_invalidate_the_snapshot() {
        let dir = std::env::temp_dir().join(format!("ses-app-tree-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let apps = dir.join("applications");
        let file = apps.join("app.desktop");
        let mut missing = Changes::new().unwrap();
        missing.track(&apps, None).unwrap();
        assert!(missing.current());
        fs::create_dir(&apps).unwrap();
        assert!(!missing.current());

        let watched = || {
            let changes = Changes::new().unwrap();
            changes.watch(&apps).unwrap();
            assert!(changes.current());
            assert!(changes.current());
            changes
        };
        let before_install = watched();
        fs::write(&file, b"old").unwrap();
        assert!(!before_install.current());
        let before_edit = watched();
        fs::write(&file, b"new").unwrap();
        assert!(!before_edit.current());
        let before_remove = watched();
        fs::remove_file(&file).unwrap();
        assert!(!before_remove.current());

        let target = dir.join("profile");
        symlink(&target, &file).unwrap();
        let mut broken = watched();
        broken.track(&file, None).unwrap();
        fs::write(&target, b"contents").unwrap();
        assert!(!broken.current());
        let mut linked = watched();
        linked
            .track(&file, Some(&file.metadata().unwrap()))
            .unwrap();
        assert!(linked.current());
        fs::rename(&target, dir.join("previous")).unwrap();
        fs::write(&target, b"contents").unwrap();
        assert!(!linked.current());
        fs::remove_dir_all(dir).unwrap();
    }
}
