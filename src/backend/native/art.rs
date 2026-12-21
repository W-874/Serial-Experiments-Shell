//! Local files only. Decode one cover at a time outside both event loops.
//! Superseded work cannot replace the newer selection or keep a panel alive.
use super::{Artwork, Inbox};
use rustix::fs::{self, CWD, Mode, OFlags, ResolveFlags};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use tiny_skia::Pixmap;
use tokio::sync::watch;

pub(super) type Job = (u64, PathBuf);
const LIMIT: u64 = 4 * 1024 * 1024;
const SIDE: u32 = 2048;
const THUMBNAIL: u32 = 256;

pub(super) async fn run(mut requests: watch::Receiver<Option<Job>>, inbox: Arc<Inbox>) {
    while requests.changed().await.is_ok() {
        let Some((token, path)) = requests.borrow_and_update().clone() else {
            continue;
        };
        let result = tokio::task::spawn_blocking(move || read(&path)).await;
        if let Ok(Some(pixels)) = result
            && requests
                .borrow()
                .as_ref()
                .is_some_and(|(id, _)| *id == token)
        {
            inbox.lock().artwork = Some((token, Artwork(Arc::new(pixels))));
            inbox.ping.ping();
        }
    }
}

fn read(path: &Path) -> Option<Pixmap> {
    if !path.is_absolute() {
        return None;
    }
    let fd = fs::openat2(
        CWD,
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .ok()?;
    let file = File::from(fd);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !(24..=LIMIT).contains(&meta.len()) {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let pixels = crate::image::decode(&bytes, SIDE, u64::from(SIDE).pow(2))?;
    crate::image::thumbnail(pixels, THUMBNAIL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_art_is_bounded_and_never_follows_a_symlink() {
        let image = Pixmap::new(512, 128).unwrap().encode_png().unwrap();
        let root = std::env::temp_dir().join(format!(
            "ses-art-{}-{}",
            std::process::id(),
            super::super::revision()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("cover");
        std::fs::write(&path, image).unwrap();
        let loaded = read(&path).unwrap();
        assert_eq!((loaded.width(), loaded.height()), (256, 64));
        let link = root.join("other");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(read(&link).is_none());
        File::create(&path).unwrap().set_len(LIMIT + 1).unwrap();
        assert!(read(&path).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
