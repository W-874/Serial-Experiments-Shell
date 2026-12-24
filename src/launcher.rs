//! A stable snapshot for each open launcher. User input only chooses an index in this
//! snapshot. Neither a query nor a UI label becomes part of a command.
mod changes;
mod desktop;
mod exec;
mod history;
mod reap;
mod search;
mod service;

pub use desktop::session as session_argv;
pub use history::clear_history;

use serde::Deserialize;
use std::{
    env,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    /// Complete argv prefix, including the terminal's execute flag if needed.
    pub terminal: Vec<String>,
    pub history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            terminal: Vec::new(),
            history: true,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.terminal.len() > 32
            || self.terminal.first().is_some_and(|s| !exec::is_program(s))
            || self
                .terminal
                .iter()
                .any(|s| s.len() > 4096 || s.chars().any(char::is_control))
        {
            return Err("invalid launcher.terminal argv");
        }
        Ok(())
    }
}

pub struct Index {
    pub entries: Vec<Entry>,
    changes: Option<changes::Changes>,
    settings: Settings,
    busy: Arc<AtomicBool>,
}

pub struct Entry {
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    pub actions: Vec<Action>,
    id: String,
    source: desktop::Source,
    target: exec::Target,
    terms: search::Terms,
}

// Keep both the command and its file identity private to the worker.
// Only the primary target of an installed graphical application is eligible.
pub(crate) struct NoticeApp {
    id: String,
    source: desktop::Source,
    target: exec::Target,
}

impl NoticeApp {
    pub(crate) fn id(hint: &str) -> Option<String> {
        let stem = hint.strip_suffix(".desktop").unwrap_or(hint);
        (stem.len() <= 247
            && stem.as_bytes().first()?.is_ascii_alphanumeric()
            && !stem.contains("..")
            && !stem.ends_with('.')
            && stem
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.')))
        .then(|| format!("{stem}.desktop"))
    }

    pub(crate) fn resolve(id: &str) -> Option<Self> {
        let id = Self::id(id)?;
        let entry = desktop::by_id(&id)?;
        entry.target.graphical().then_some(Self {
            id,
            source: entry.source,
            target: entry.target,
        })
    }

    pub(crate) fn open(&self, token: Option<&str>) -> bool {
        let Some(_permit) = Permit::acquire() else {
            return false;
        };
        self.source.unchanged()
            && self
                .target
                .start(&Settings::default(), &self.id, token)
                .is_ok()
    }
}

pub struct Action {
    pub name: String,
    pub icon: Option<String>,
    target: exec::Target,
}

fn base(key: &str, fallback: &str) -> Option<PathBuf> {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            let home = env::var_os("HOME")?;
            Path::new(&home)
                .is_absolute()
                .then(|| PathBuf::from(home).join(fallback))
        })
}

impl Index {
    /// Run on the loader thread. Unreadable directories and invalid entries
    /// do not prevent other installed applications from appearing.
    pub fn load(settings: &Settings) -> Self {
        Self::reopen(None, settings)
    }

    pub(crate) fn cacheable(&self) -> bool {
        self.changes.is_some()
    }

    pub(crate) fn reopen(previous: Option<Self>, settings: &Settings) -> Self {
        let (mut entries, changes) = match previous {
            Some(old) if old.changes.as_ref().is_some_and(changes::Changes::current) => {
                (old.entries, old.changes)
            }
            _ => desktop::load(),
        };
        // History may have been disabled, updated or cleared while closed.
        let usage = if settings.history {
            history::load()
        } else {
            Default::default()
        };
        entries.sort_unstable_by(|a, b| {
            usage
                .rank(&b.id)
                .cmp(&usage.rank(&a.id))
                .then_with(|| a.terms.name.cmp(&b.terms.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        Self {
            entries,
            changes,
            settings: settings.clone(),
            busy: Arc::default(),
        }
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        search::rank(&self.entries, query)
    }

    /// A synchronous error means no request was accepted. Otherwise the
    /// callback runs once on a worker after the D-Bus reply or exec result.
    pub fn launch_with<F>(
        &mut self,
        index: usize,
        action: Option<usize>,
        callback: F,
    ) -> Result<(), &'static str>
    where
        F: FnOnce(Result<(), &'static str>) + Send + 'static,
    {
        let entry = self.entries.get(index).ok_or("应用列表已变化")?;
        let target = match action {
            Some(action) => &entry.actions.get(action).ok_or("应用操作已变化")?.target,
            None => &entry.target,
        };
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err("正在启动应用");
        }
        let Some(permit) = Permit::acquire() else {
            self.busy.store(false, Ordering::Release);
            return Err("启动请求过多");
        };
        let id = entry.id.clone();
        let source = entry.source.clone();
        let target = target.clone();
        let settings = self.settings.clone();
        let busy = self.busy.clone();
        let worker = thread::Builder::new()
            .name("ses-launch".into())
            .spawn(move || {
                let result = if source.unchanged() {
                    target.start(&settings, &id, None)
                } else {
                    Err("应用文件已变化，请重新打开启动器")
                };
                if result.is_ok() && settings.history {
                    history::record(&id);
                }
                busy.store(false, Ordering::Release);
                callback(result);
                drop(permit);
            });
        if worker.is_err() {
            self.busy.store(false, Ordering::Release);
            return Err("无法创建启动任务");
        }
        Ok(())
    }
}

// A stalled bus or filesystem must not accumulate a thread per reopen.
static WORKERS: AtomicUsize = AtomicUsize::new(0);
struct Permit;

impl Permit {
    fn acquire() -> Option<Self> {
        if WORKERS.fetch_add(1, Ordering::AcqRel) < 8 {
            Some(Self)
        } else {
            WORKERS.fetch_sub(1, Ordering::Release);
            None
        }
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        WORKERS.fetch_sub(1, Ordering::Release);
    }
}

#[cfg(test)]
mod tests;
