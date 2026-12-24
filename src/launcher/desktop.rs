//! Read only installed XDG applications. A higher-priority desktop file
//! claims its ID before parsing so Hidden and NoDisplay can mask lower copies.
use super::{
    Action, Entry,
    changes::Changes,
    exec::{self, Target},
    search::Terms,
};
use crate::backend::label;
use rustix::{
    fs::{Mode, OFlags, open},
    process::geteuid,
};
use std::{
    collections::{HashMap, HashSet},
    env,
    fs::{self, File, Metadata},
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const FILE_LIMIT: u64 = 256 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_ACTIONS: usize = 24;
const MAX_PATHS: usize = 16384;

#[derive(Clone)]
pub(super) struct Source {
    path: PathBuf,
    stamp: (u64, u64, u64, i64, i64),
}

impl Source {
    fn new(path: &Path, meta: &Metadata) -> Option<Self> {
        if !meta.is_file()
            || meta.len() > FILE_LIMIT
            || meta.mode() & 0o002 != 0
            || (meta.uid() != 0 && meta.uid() != geteuid().as_raw())
        {
            return None;
        }
        Some(Self {
            path: path.to_owned(),
            stamp: (
                meta.dev(),
                meta.ino(),
                meta.len(),
                meta.ctime(),
                meta.ctime_nsec(),
            ),
        })
    }

    pub(super) fn unchanged(&self) -> bool {
        fs::metadata(&self.path)
            .ok()
            .and_then(|m| Self::new(&self.path, &m))
            .is_some_and(|s| s.stamp == self.stamp)
    }
}

const INPUT_LIMIT: u64 = 32 * 1024 * 1024;
const COMMAND_LIMIT: usize = 16 * 1024 * 1024;

struct Scan {
    changes: Option<Changes>,
    locales: Vec<String>,
    desktops: Vec<String>,
    directories: HashSet<(u64, u64)>,
    ids: HashSet<String>,
    entries: Vec<Entry>,
    paths: usize,
    input: u64,
    commands: usize,
}

fn new_scan(changes: Option<Changes>) -> Scan {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| env::var(k).ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    Scan {
        changes,
        locales: locales(&locale),
        desktops: env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .filter(|s| !s.is_empty())
            .take(32)
            .map(str::to_owned)
            .collect(),
        directories: HashSet::new(),
        ids: HashSet::new(),
        entries: Vec::new(),
        paths: MAX_PATHS,
        input: INPUT_LIMIT,
        commands: COMMAND_LIMIT,
    }
}

// A notification can name one desktop ID, never a path, query or command.
// The first existing file masks lower-priority copies even if it is hidden.
pub(super) fn by_id(id: &str) -> Option<Entry> {
    for dir in crate::data_dirs() {
        let path = dir.join("applications").join(id);
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return None,
            Ok(_) => return new_scan(None).read(&path, &fs::metadata(&path).ok()?, id.to_owned()),
        }
    }
    None
}

pub(super) fn load() -> (Vec<Entry>, Option<Changes>) {
    let mut scan = new_scan(Changes::new());
    for dir in crate::data_dirs() {
        let root = dir.join("applications");
        scan.walk(&root, &root, 0);
    }
    // Don't keep unusually large snapshots alive after the picker closes.
    if scan.entries.len() > 1024
        || INPUT_LIMIT - scan.input > 4 * 1024 * 1024
        || COMMAND_LIMIT - scan.commands > 4 * 1024 * 1024
    {
        scan.changes = None;
    }
    (scan.entries, scan.changes)
}

impl Scan {
    fn walk(&mut self, root: &Path, dir: &Path, depth: usize) {
        if depth > 12 || self.directories.len() >= 512 || self.paths == 0 {
            return;
        }
        let meta = fs::metadata(dir);
        if depth == 0
            && let Some(changes) = self.changes.as_mut()
            && changes.track(dir, meta.as_ref().ok()).is_none()
        {
            self.changes = None;
        }
        let Ok(meta) = meta else { return };
        if !meta.is_dir() || !self.directories.insert((meta.dev(), meta.ino())) {
            return;
        }
        if let Some(changes) = &self.changes
            && changes.watch(dir).is_none()
        {
            self.changes = None;
        }
        let Ok(nodes) = fs::read_dir(dir) else { return };
        let mut names: Vec<_> = nodes
            .take(self.paths)
            .flatten()
            .map(|e| {
                (
                    e.file_name(),
                    e.file_type().is_ok_and(|kind| kind.is_symlink()),
                )
            })
            .collect();
        self.paths -= names.len();
        names.sort_unstable();
        for (name, symlink) in names {
            if self.entries.len() == MAX_ENTRIES || self.input == 0 || self.commands == 0 {
                return;
            }
            let path = dir.join(&name);
            let meta = fs::metadata(&path);
            if symlink
                && let Some(changes) = self.changes.as_mut()
                && changes.track(&path, meta.as_ref().ok()).is_none()
            {
                self.changes = None;
            }
            let Ok(meta) = meta else { continue };
            if meta.is_dir() {
                self.walk(root, &path, depth + 1);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "desktop") {
                continue;
            }
            let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
                continue;
            };
            let id = relative.replace('/', "-");
            if id.len() > 512 || id.chars().any(char::is_control) || !self.ids.insert(id.clone()) {
                continue;
            }
            if let Some(entry) = self.read(&path, &meta, id) {
                self.entries.push(entry);
            }
        }
    }

    fn read(&mut self, path: &Path, meta: &Metadata, id: String) -> Option<Entry> {
        let source = Source::new(path, meta)?;
        let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
        let file = File::from(open(path, flags, Mode::empty()).ok()?);
        if Source::new(path, &file.metadata().ok()?)?.stamp != source.stamp {
            return None;
        }
        let limit = FILE_LIMIT.min(self.input);
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes).ok()?;
        self.input = self.input.saturating_sub(bytes.len() as u64);
        if bytes.len() as u64 > limit || bytes.len() as u64 != meta.len() {
            return None;
        }
        parse(
            std::str::from_utf8(&bytes).ok()?,
            source,
            id,
            &self.locales,
            &self.desktops,
            &mut self.commands,
        )
    }
}

pub(super) fn locales(locale: &str) -> Vec<String> {
    let (base, modifier) = locale
        .split_once('@')
        .map_or((locale, None), |(b, m)| (b, Some(m)));
    let base = base.split('.').next().unwrap_or("");
    if matches!(base, "" | "C" | "POSIX") || locale.len() > 128 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let short = base.split_once('_').map(|(lang, _)| lang);
    if let Some(m) = modifier {
        out.push(format!("{base}@{m}"));
    }
    out.push(base.to_owned());
    if let Some(lang) = short {
        if let Some(m) = modifier {
            out.push(format!("{lang}@{m}"));
        }
        out.push(lang.to_owned());
    }
    out
}

type Group<'a> = HashMap<&'a str, &'a str>;

fn groups(input: &str) -> Option<HashMap<&str, Group<'_>>> {
    if input.contains('\0') {
        return None;
    }
    let mut groups = HashMap::new();
    let mut current = "";
    for (i, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        if i >= 4096 {
            return None;
        }
        let line = line.trim_matches([' ', '\t']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            current = line.strip_prefix('[')?.strip_suffix(']')?;
            if groups.is_empty() && current != "Desktop Entry"
                || groups.len() >= 128
                || current.is_empty()
                || current.contains(['[', ']'])
                || groups.insert(current, Group::new()).is_some()
            {
                return None;
            }
        } else {
            let (key, value) = line.split_once('=')?;
            let key = key.trim_end_matches([' ', '\t']);
            let value = value.trim_start_matches([' ', '\t']);
            if key.is_empty() || groups.get_mut(current)?.insert(key, value).is_some() {
                return None;
            }
        }
    }
    Some(groups)
}

fn decode(value: &str, list: bool) -> Option<Vec<String>> {
    let mut values = Vec::new();
    let mut word = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => word.push(match chars.next()? {
                's' => ' ',
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                '\\' => '\\',
                ';' if list => ';',
                _ => return None,
            }),
            ';' if list => {
                if values.len() >= 256 {
                    return None;
                }
                if !word.is_empty() {
                    values.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() || !list {
        values.push(word);
    }
    Some(values)
}

fn text(value: &str) -> Option<String> {
    decode(value, false)?.pop()
}

fn localized<'a>(keys: &Group<'a>, key: &str, languages: &[String]) -> Option<&'a str> {
    let base = *keys.get(key)?;
    Some(
        languages
            .iter()
            .find_map(|lang| keys.get(format!("{key}[{lang}]").as_str()).copied())
            .unwrap_or(base),
    )
}

fn display(keys: &Group<'_>, key: &str, languages: &[String]) -> Option<String> {
    let value = label(&text(localized(keys, key, languages)?)?);
    (!value.is_empty()).then_some(value)
}

fn flag(keys: &Group<'_>, key: &str) -> Option<bool> {
    match keys.get(key).copied() {
        None | Some("false") => Some(false),
        Some("true") => Some(true),
        _ => None,
    }
}

fn visible(keys: &Group<'_>, desktops: &[String]) -> Option<bool> {
    if flag(keys, "Hidden")? || flag(keys, "NoDisplay")? {
        return Some(false);
    }
    let show = decode(keys.get("OnlyShowIn").copied().unwrap_or(""), true)?;
    let hide = decode(keys.get("NotShowIn").copied().unwrap_or(""), true)?;
    for desktop in desktops {
        if hide.contains(desktop) {
            return Some(false);
        }
        if show.contains(desktop) {
            return Some(true);
        }
    }
    Some(!keys.contains_key("OnlyShowIn"))
}

fn parse(
    input: &str,
    source: Source,
    id: String,
    languages: &[String],
    desktops: &[String],
    budget: &mut usize,
) -> Option<Entry> {
    let doc = groups(input)?;
    let main = doc.get("Desktop Entry")?;
    if *main.get("Type")? != "Application" || !visible(main, desktops)? {
        return None;
    }
    if let Some(check) = main.get("TryExec") {
        exec::resolve(&text(check)?)?;
    }
    let name = display(main, "Name", languages)?;
    let icon = display(main, "Icon", languages);
    let terminal = flag(main, "Terminal")?;
    let bus = flag(main, "DBusActivatable")?;
    let cwd = match main.get("Path").copied() {
        None | Some("") => None,
        Some(raw) => {
            let path = PathBuf::from(text(raw)?);
            if !path.is_absolute() || raw.len() > 4096 {
                return None;
            }
            Some(path)
        }
    };
    let mut direct = |group: &Group<'_>| {
        let args = exec::argv(
            &text(group.get("Exec")?)?,
            &name,
            icon.as_deref(),
            &source.path,
        )?;
        let cost = args.iter().map(|arg| arg.len() + 24).sum::<usize>()
            + cwd.as_ref().map_or(0, |p| p.as_os_str().len());
        *budget = budget.checked_sub(cost)?;
        Some(Target::Direct {
            args,
            cwd: cwd.clone(),
            terminal,
        })
    };
    let mut target = |group: &Group<'_>, action: Option<&str>| {
        let command = direct(group);
        if bus {
            Target::bus(&source.path, action, command)
        } else {
            command
        }
    };
    let primary = target(main, None)?;
    let mut actions = Vec::new();
    let mut seen = HashSet::new();
    for key in decode(main.get("Actions").copied().unwrap_or(""), true).unwrap_or_default() {
        if actions.len() >= MAX_ACTIONS {
            break;
        }
        if !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') || !seen.insert(key.clone())
        {
            continue;
        }
        let Some(group) = doc.get(format!("Desktop Action {key}").as_str()) else {
            continue;
        };
        let Some(name) = display(group, "Name", languages) else {
            continue;
        };
        let Some(target) = target(group, Some(&key)) else {
            continue;
        };
        actions.push(Action {
            name,
            icon: display(group, "Icon", languages),
            target,
        });
    }
    let generic = display(main, "GenericName", languages).unwrap_or_default();
    let description = display(main, "Comment", languages).unwrap_or_else(|| generic.clone());
    let mut other = vec![generic];
    for langs in [languages, &[][..]] {
        if let Some(raw) = localized(main, "Keywords", langs)
            && let Some(words) = decode(raw, true)
        {
            other.extend(words.into_iter().take(32));
        }
    }
    let default = display(main, "Name", &[]).unwrap_or_default();
    let terms = Terms::new(&name, &default, &other, &description, &id);
    Some(Entry {
        name,
        description,
        icon,
        actions,
        id,
        source,
        target: primary,
        terms,
    })
}

#[cfg(test)]
pub(super) fn fixture(input: &str) -> Option<Entry> {
    let id = "org.test.Sample.desktop".to_owned();
    let source = Source {
        path: Path::new("/fixture/apps").join(&id),
        stamp: (0, 0, 0, 0, 0),
    };
    let mut budget = 1024 * 1024;
    parse(
        input,
        source,
        id,
        &locales("zh_CN.UTF-8"),
        &["lab".into(), "other".into()],
        &mut budget,
    )
}

/// Decode one desktop entry. The caller is responsible for installation trust.
/// Never resolve a session by searching a user's launcher index.
pub fn session(input: &str, path: &Path) -> Option<Vec<String>> {
    let doc = groups(input)?;
    let main = doc.get("Desktop Entry")?;
    if *main.get("Type")? != "Application"
        || flag(main, "Hidden")?
        || flag(main, "NoDisplay")?
        || flag(main, "Terminal")?
    {
        return None;
    }
    let name = text(main.get("Name")?)?;
    if let Some(check) = main.get("TryExec") {
        exec::resolve(&text(check)?)?;
    }
    exec::argv(&text(main.get("Exec")?)?, &name, None, path)
}
