//! Root-owned policy, independent of user configuration, XDG paths and preference data.
use serde::Deserialize;
use ses::config::Config;
use std::ffi::CString;
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Policy {
    pub default_session: String,
    pub sessions: BTreeMap<String, Vec<String>>,
    pub discover: bool,
    pub remember_user: bool,
    pub remember_session: bool,
    pub appearance: Option<PathBuf>,
    pub wallpaper: Option<PathBuf>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            default_session: "niri".into(),
            sessions: BTreeMap::new(),
            discover: true,
            remember_user: true,
            remember_session: false,
            appearance: None,
            wallpaper: None,
        }
    }
}
const STATE: &str = "/var/lib/ses-greeter";
const BINS: [&str; 3] = ["/run/current-system/sw/bin", "/usr/local/bin", "/usr/bin"];
fn protected(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| {
        m.uid() == 0
            && (m.mode() & 0o022 == 0 ||
        // The Nix build group can create store objects, but the sticky bit
        // protects existing root-owned objects. Validate every child as well.
        (p==Path::new("/nix/store") && m.is_dir() && m.mode() & 0o1002 == 0o1000))
    })
}
fn trusted(path: &Path) -> bool {
    path.is_absolute()
        && path
            .canonicalize()
            .is_ok_and(|p| p.ancestors().all(protected))
        && path.ancestors().skip(1).all(protected)
}
fn read(path: &Path) -> Option<String> {
    if !trusted(path) || !path.is_file() {
        return None;
    }
    let mut data = String::new();
    File::open(path)
        .ok()?
        .take(65537)
        .read_to_string(&mut data)
        .ok()?;
    (data.len() <= 65536).then_some(data)
}
fn executable(name: &str) -> Option<PathBuf> {
    let safe = |p: &Path| {
        trusted(p)
            && p.metadata()
                .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
    };
    if name.contains('/') {
        return safe(Path::new(name)).then(|| name.into());
    }
    BINS.iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| safe(p))
}
pub fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.starts_with(['-', '.'])
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'))
}
fn command(mut argv: Vec<String>) -> Option<Vec<String>> {
    if argv.is_empty()
        || argv.len() > 128
        || argv
            .iter()
            .any(|s| s.len() > 4096 || s.chars().any(char::is_control))
    {
        return None;
    }
    argv[0] = executable(argv.first()?)?.to_str()?.into();
    // greetd 0.10 joins argv with spaces and passes it to /bin/sh.
    Some(
        argv.iter()
            .map(|s| format!("'{}'", s.replace('\'', "'\"'\"'")))
            .collect(),
    )
}
impl Policy {
    pub fn load(path: &Path) -> Result<(Self, Config), &'static str> {
        let text = read(path).ok_or("expected a trusted system greeter file")?;
        let mut p: Self = toml::from_str(&text).map_err(|_| "invalid greeter policy")?;
        let mut options = BTreeMap::new();
        for (id, argv) in std::mem::take(&mut p.sessions) {
            if !valid(&id) {
                return Err("invalid session identifier");
            }
            options.insert(
                id,
                command(argv).ok_or("invalid administrator session command")?,
            );
        }
        if p.discover {
            for dir in [
                "/run/current-system/sw/share/wayland-sessions",
                "/usr/local/share/wayland-sessions",
                "/usr/share/wayland-sessions",
            ] {
                let Ok(files) = fs::read_dir(dir) else {
                    continue;
                };
                for f in files.flatten().take(256) {
                    let path = f.path();
                    if path.extension().is_none_or(|e| e != "desktop") {
                        continue;
                    }
                    if let Some(id) = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .filter(|s| valid(s))
                        && !options.contains_key(id)
                        && let Some(text) = read(&path)
                        && let Some(cmd) =
                            ses::launcher::session_argv(&text, &path).and_then(command)
                    {
                        options.insert(id.into(), cmd);
                    }
                }
            }
        }
        if options.is_empty() {
            return Err("no usable Wayland session. Check sessions and the executable path");
        }
        if !options.contains_key(&p.default_session) {
            return Err("defaultSession is not an available session");
        }
        p.sessions = options;
        if p.wallpaper
            .as_ref()
            .is_some_and(|w| !trusted(w) || !w.is_file())
        {
            p.wallpaper = None
        }
        let c = p
            .appearance
            .as_deref()
            .and_then(read)
            .and_then(|s| Config::parse(&s).ok())
            .unwrap_or_default();
        Ok((p, c))
    }
    pub fn previous(&self) -> (Option<String>, String) {
        let mut session = self.default_session.clone();
        let mut user = None;
        if (self.remember_user || self.remember_session)
            && let Some((u, s)) = load(Path::new(STATE))
        {
            if self.remember_session && self.sessions.contains_key(&s) {
                session = s
            }
            if self.remember_user && valid(&u) && known(&u) {
                user = Some(u)
            }
        }
        (user, session)
    }
    pub fn remember(&self, user: &str, session: &str) {
        if !self.remember_user && !self.remember_session {
            return;
        }
        let u = if self.remember_user { user } else { "" };
        let s = if self.remember_session { session } else { "" };
        if save(Path::new(STATE), u, s).is_err() {
            eprintln!("ses-greeter: could not store login preference")
        }
    }
}
fn known(user: &str) -> bool {
    let Ok(name) = CString::new(user) else {
        return false;
    };
    let mut record = std::mem::MaybeUninit::uninit();
    let mut storage = vec![0u8; 65536];
    let mut found = std::ptr::null_mut();
    // SAFETY: getpwnam_r writes into caller-owned storage. No pointer escapes.
    unsafe {
        libc::getpwnam_r(
            name.as_ptr(),
            record.as_mut_ptr(),
            storage.as_mut_ptr().cast(),
            storage.len(),
            &mut found,
        ) == 0
            && !found.is_null()
    }
}
fn private(dir: &Path) -> bool {
    dir.symlink_metadata().is_ok_and(|m| {
        m.is_dir()
            && m.permissions().mode() & 0o077 == 0
            && m.uid() == rustix::process::getuid().as_raw()
    })
}
fn load(dir: &Path) -> Option<(String, String)> {
    if !private(dir) {
        return None;
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir.join("last"))
        .ok()?;
    let m = file.metadata().ok()?;
    if !m.is_file()
        || m.uid() != rustix::process::getuid().as_raw()
        || m.mode() & 0o077 != 0
        || m.len() > 258
    {
        return None;
    }
    let mut text = String::new();
    file.take(259).read_to_string(&mut text).ok()?;
    let (u, s) = text.split_once('\n')?;
    Some((u.into(), s.into()))
}
fn save(dir: &Path, u: &str, s: &str) -> std::io::Result<()> {
    if !private(dir) || !(u.is_empty() || valid(u)) || !(s.is_empty() || valid(s)) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let tmp = dir.join(format!(".last-{}", std::process::id()));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        write!(f, "{u}\n{s}")?;
        f.sync_all()?;
        fs::rename(&tmp, dir.join("last"))?;
        File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
#[test]
fn memory_only_accepts_private_regular_files() {
    use std::os::unix::fs::{DirBuilderExt, symlink};
    let dir = std::env::temp_dir().join(format!("ses-pref-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    save(&dir, "alice", "sway").unwrap();
    assert!(save(&dir, "../bad", "niri").is_err());
    assert_eq!(load(&dir), Some(("alice".into(), "sway".into())));
    let f = dir.join("last");
    fs::rename(&f, dir.join("other")).unwrap();
    symlink("other", &f).unwrap();
    assert!(load(&dir).is_none());
    save(&dir, "bob", "niri").unwrap();
    assert_eq!(load(&dir).unwrap().0, "bob");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn command_is_always_quoted_and_never_sourced_from_the_account() {
    assert!(!valid("alice;id"));
    assert!(!valid("--help"));
    assert!(command(vec![]).is_none());
    assert!(command(vec!["../x".into()]).is_none());
    // Nix build sandboxes may have no conventional system executable.
    if let Some(cmd) = command(vec!["/bin/sh".into(), "a'b $PATH".into()]) {
        assert_eq!(cmd[1], "'a'\"'\"'b $PATH'");
    }
}
