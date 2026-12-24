//! Offline cleanup only touches the launcher's private history.
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, symlink},
    process::Command,
};

#[test]
fn clear_history_is_scoped_idempotent_and_refuses_links() {
    let root = std::env::temp_dir().join(format!("ses-history-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let clear = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ses"))
            .env_clear()
            .env("XDG_STATE_HOME", &root)
            .args(["launcher", "clear-history"])
            .args(extra)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(clear(&[]));
    let dir = root.join("ses");
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let other = dir.join("wallpaper.png");
    let history = dir.join("launcher.json");
    fs::write(&other, b"keep").unwrap();
    fs::write(&history, b"corrupt").unwrap();
    assert!(!clear(&["extra"]));
    assert!(history.exists());
    assert!(clear(&[]));
    assert!(!history.exists());
    assert!(clear(&[]));
    symlink(&other, &history).unwrap();
    assert!(!clear(&[]));
    assert!(history.is_symlink());
    fs::remove_file(&history).unwrap();
    fs::hard_link(&other, &history).unwrap();
    assert!(!clear(&[]));
    assert_eq!(fs::read(&other).unwrap(), b"keep");
    fs::remove_dir_all(&root).unwrap();
}
