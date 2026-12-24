//! The only persisted data are desktop IDs, launch counts and relative order.
//! Never store search text, command lines, arguments, labels or wall times.
use rustix::{
    fs::{self, AtFlags, FlockOperation, Mode, OFlags},
    io::Errno,
    process::geteuid,
    rand::{GetRandomFlags, getrandom},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{DirBuilder, File},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
};

const FILE: &str = "launcher.json";
const LIMIT: u64 = 512 * 1024;
const KEEP: usize = 512;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    count: u32,
    order: u64,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(transparent)]
pub(super) struct History(std::collections::BTreeMap<String, Record>);

impl History {
    pub fn rank(&self, id: &str) -> (u32, u64) {
        self.0.get(id).map_or((0, 0), |r| (r.count, r.order))
    }

    fn increment(&mut self, id: &str) {
        let order = self
            .0
            .values()
            .map(|r| r.order)
            .max()
            .unwrap_or_default()
            .saturating_add(1);
        let count = self.rank(id).0.saturating_add(1);
        self.0.insert(id.to_owned(), Record { count, order });
        if self.0.len() > KEEP
            && let Some((oldest, _)) = self.0.iter().min_by_key(|(_, r)| r.order)
        {
            let key = oldest.clone();
            self.0.remove(&key);
        }
    }
}

fn directory(create: bool) -> std::io::Result<File> {
    use std::io::{Error, ErrorKind};
    let dir = super::base("XDG_STATE_HOME", ".local/state")
        .ok_or_else(|| Error::from(ErrorKind::InvalidInput))?
        .join("ses");
    if create {
        DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
    }
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW;
    let dir = File::from(fs::open(&dir, flags, Mode::empty())?);
    let meta = dir.metadata()?;
    if meta.uid() != geteuid().as_raw() || meta.mode() & 0o022 != 0 {
        return Err(Error::from(ErrorKind::PermissionDenied));
    }
    Ok(dir)
}

/// Operate relative to the same private directory and lock used by writers.
/// A missing file is already clear. Never follow links or walk other state.
pub fn clear_history() -> Result<(), String> {
    let dir = match directory(false) {
        Ok(dir) => dir,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("cannot access SES launcher state: {e}")),
    };
    fs::flock(&dir, FlockOperation::NonBlockingLockExclusive)
        .map_err(|e| format!("cannot lock SES launcher state: {e}"))?;
    let info = match fs::statat(&dir, FILE, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) => info,
        Err(Errno::NOENT) => return Ok(()),
        Err(e) => return Err(format!("cannot inspect SES launcher history: {e}")),
    };
    if fs::FileType::from_raw_mode(info.st_mode) != fs::FileType::RegularFile
        || info.st_uid != geteuid().as_raw()
        || info.st_nlink != 1
    {
        return Err("refusing to remove an unsafe launcher history file".into());
    }
    fs::unlinkat(&dir, FILE, AtFlags::empty())
        .map_err(|e| format!("cannot remove SES launcher history: {e}"))
}

fn read(dir: &File) -> Option<History> {
    let flags =
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY;
    let file = match fs::openat(dir, FILE, flags, Mode::empty()) {
        Ok(fd) => File::from(fd),
        Err(Errno::NOENT) => return Some(History::default()),
        Err(_) => return None,
    };
    let meta = file.metadata().ok()?;
    if !meta.is_file()
        || meta.len() > LIMIT
        || meta.nlink() != 1
        || meta.uid() != geteuid().as_raw()
        || meta.mode() & 0o077 != 0
    {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let history: History = serde_json::from_slice(&bytes).ok()?;
    if history.0.len() > KEEP
        || history.0.keys().any(|id| {
            id.len() > 512
                || !id.ends_with(".desktop")
                || id.contains('/')
                || id.chars().any(char::is_control)
        })
    {
        return None;
    }
    Some(history)
}

pub(super) fn load() -> History {
    directory(false)
        .ok()
        .as_ref()
        .and_then(read)
        .unwrap_or_default()
}

pub(super) fn record(id: &str) {
    // A read-only or unsafe state directory never makes a successful launch
    // appear to have failed. A busy writer is allowed to skip a sample.
    let Ok(dir) = directory(true) else { return };
    if fs::flock(&dir, FlockOperation::NonBlockingLockExclusive).is_err() {
        return;
    }
    let Some(mut history) = read(&dir) else {
        return;
    };
    history.increment(id);
    let Ok(data) = serde_json::to_vec(&history) else {
        return;
    };
    if data.len() as u64 > LIMIT {
        return;
    }
    let mut nonce = [0u8; 8];
    if !matches!(getrandom(&mut nonce[..], GetRandomFlags::empty()), Ok(8)) {
        return;
    }
    let name = format!(".launcher-{:016x}", u64::from_ne_bytes(nonce));
    let flags = OFlags::WRONLY | OFlags::CLOEXEC | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW;
    let Ok(fd) = fs::openat(&dir, name.as_str(), flags, Mode::RUSR | Mode::WUSR) else {
        return;
    };
    let mut temp = File::from(fd);
    if temp.write_all(&data).is_err() || fs::renameat(&dir, name.as_str(), &dir, FILE).is_err() {
        let _ = fs::unlinkat(&dir, name.as_str(), AtFlags::empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_then_recent_order_and_bounded_retention() {
        let mut history = History::default();
        history.increment("one.desktop");
        history.increment("two.desktop");
        assert!(history.rank("two.desktop") > history.rank("one.desktop"));
        history.increment("one.desktop");
        history.increment("three.desktop");
        assert!(history.rank("one.desktop") > history.rank("three.desktop"));
        for n in 0..KEEP {
            history.increment(&format!("{n}.desktop"));
        }
        assert_eq!(history.0.len(), KEEP);
        assert_eq!(history.rank("one.desktop"), (0, 0));
    }
}
