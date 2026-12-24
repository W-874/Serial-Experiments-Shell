//! Text is scoped to the open picker. Queries and preedit are never persisted,
//! passed to a command, or copied into diagnostics.
use super::{Action, Key, Page, Shell, View};
use crate::{
    config::Module,
    launcher::{Index, Settings},
    layout::Rect,
    render::{Align, Icon},
};
use serde_json::{Value, json};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroizing;

const ROWS: usize = 7;
#[derive(Default)]
pub(super) struct Search {
    pub line: super::line::Line,
    pub selected: usize,
}

struct Viewport {
    text: String,
    start: usize,
    cursor: Option<i32>,
    marked: Option<(i32, i32)>,
    selection: Option<(i32, i32)>,
}

impl Search {
    fn visible(&self, shell: &Shell, limit: i32) -> Viewport {
        let line = &self.line;
        let mut range = line.selection();
        if line.preedit.is_empty() {
            range = line.cursor..line.cursor;
        }
        let text = Zeroizing::new(format!(
            "{}{}{}",
            &line.query[..range.start],
            line.preedit.as_str(),
            &line.query[range.end..]
        ));
        let at = range.start + line.caret.unwrap_or(line.preedit.len());
        let width = (limit - 45).max(1);
        let measure = |s: &str| shell.measure(s, 15);
        let mut stops: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).collect();
        stops.push(text.len());
        let left = stops.partition_point(|&i| i < at && measure(&text[i..at]) > width);
        let start = stops[left];
        let right = stops[left..].partition_point(|&i| measure(&text[start..i]) <= width);
        let end = stops[left + right.saturating_sub(1)];
        let x = |i: usize| 20 + measure(&text[start..i.clamp(start, end)]);
        let span = |a, b| (x(a), x(b) - x(a));
        let selected = line.selection();
        Viewport {
            text: text[start..end].to_string(),
            start,
            cursor: if text.is_empty() {
                Some(14)
            } else if line.preedit.is_empty() || line.caret.is_some() {
                Some(x(at))
            } else {
                None
            },
            marked: (!line.preedit.is_empty())
                .then(|| span(range.start, range.start + line.preedit.len())),
            selection: (line.preedit.is_empty() && !selected.is_empty())
                .then(|| span(selected.start, selected.end)),
        }
    }
    pub(super) fn navigate(&mut self, key: &Key, count: usize) -> bool {
        let last = count.saturating_sub(1);
        let i = self.selected.min(last);
        self.selected = match key {
            Key::Up | Key::Previous => {
                if i == 0 {
                    last
                } else {
                    i - 1
                }
            }
            Key::Down | Key::Next => {
                if i == last {
                    0
                } else {
                    i + 1
                }
            }
            Key::PageUp => i.saturating_sub(ROWS),
            Key::PageDown => (i + ROWS).min(last),
            Key::Home => 0,
            Key::End => last,
            _ => return false,
        };
        true
    }
    pub(super) fn scroll(&mut self, delta: i32, count: usize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta as isize)
            .min(count.saturating_sub(1));
    }
}

enum Completion {
    Loaded(Index),
    Launched(Result<(), &'static str>),
}

// Only desktop data survives close. Pending launches belong to the old
// picker and must never close a new one. Keep a pending *load* to avoid
// spawning duplicate scans when the shortcut is pressed in quick succession.
#[derive(Default)]
pub(super) struct Catalog {
    saved: Option<Index>,
    loading: Option<Receiver<Completion>>,
}

impl Catalog {
    fn receive(&mut self) {
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(Completion::Loaded(index)) if index.cacheable() => self.saved = Some(index),
                Err(TryRecvError::Empty) => return,
                _ => {}
            }
            self.loading = None;
        }
    }
}

pub(super) struct Programs {
    index: Option<Index>,
    reopen: Option<Settings>,
    matches: Vec<usize>,
    actions: Option<usize>,
    pending: Option<Receiver<Completion>>,
    error: Option<&'static str>,
    wake: Ping,
    icons: crate::cache::Cache<String, Option<crate::backend::Artwork>>,
}
pub(super) type IconBatch = Vec<(String, Option<crate::backend::Artwork>)>;

impl Programs {
    pub(super) fn into_catalog(self) -> Catalog {
        let loading = if self.index.is_none() {
            self.pending
        } else {
            None
        };
        Catalog {
            saved: self.index.filter(Index::cacheable),
            loading,
        }
    }

    pub(super) fn new(settings: Settings, wake: Ping, mut catalog: Catalog) -> Self {
        catalog.receive();
        let mut programs = Self {
            index: None,
            reopen: None,
            matches: vec![],
            actions: None,
            pending: None,
            error: None,
            wake,
            icons: crate::cache::Cache::new(48, 512 * 1024),
        };
        if catalog.loading.is_some() {
            programs.pending = catalog.loading;
            programs.reopen = Some(settings);
        } else {
            programs.load(catalog.saved, settings);
        }
        programs
    }
    fn load(&mut self, saved: Option<Index>, settings: Settings) {
        let wake = self.wake.clone();
        // Bound workers even across a disable/re-enable configuration change.
        static ACTIVE: AtomicBool = AtomicBool::new(false);
        if ACTIVE.swap(true, Ordering::AcqRel) {
            self.error = Some("正在读取应用目录，请稍后重试");
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        if std::thread::Builder::new()
            .name("ses-apps".into())
            .spawn(move || {
                let index = Index::reopen(saved, &settings);
                ACTIVE.store(false, Ordering::Release);
                if tx.send(Completion::Loaded(index)).is_ok() {
                    wake.ping();
                }
            })
            .is_ok()
        {
            self.pending = Some(rx);
        } else {
            ACTIVE.store(false, Ordering::Release);
            self.error = Some("无法读取应用目录");
        }
    }
    fn filter(&mut self, query: &str) {
        if let Some(index) = &self.index {
            self.matches = index.search(query);
            self.error = None;
        }
    }
    fn action_count(&self) -> usize {
        self.actions
            .and_then(|i| self.index.as_ref()?.entries.get(i))
            .map_or(0, |a| a.actions.len())
    }
    fn count(&self) -> usize {
        if self.actions.is_some() {
            self.action_count()
        } else {
            self.matches.len()
        }
    }
    fn launch(&mut self, i: usize, action: Option<usize>, read_only: bool) {
        if self.pending.is_some() || !self.matches.contains(&i) || self.actions != action.map(|_| i)
        {
            return;
        }
        if read_only {
            self.error = Some("只读模式");
            return;
        }
        let Some(index) = &mut self.index else {
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let ping = self.wake.clone();
        match index.launch_with(i, action, move |result| {
            if tx.send(Completion::Launched(result)).is_ok() {
                ping.ping();
            }
        }) {
            Ok(()) => {
                self.pending = Some(rx);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
}

impl Shell {
    pub(crate) fn launcher_stats(&self) -> Value {
        let Some(programs) = &self.programs else {
            return Value::Null;
        };
        json!({"loading":programs.pending.is_some() && programs.index.is_none(),
            "launching":programs.pending.is_some() && programs.index.is_some(),
            "selected":self.search.selected,"count":programs.matches.len(),
            "actions":programs.action_count(),"error":programs.error.is_some()})
    }
    pub(crate) fn request_icons(&mut self) {
        let Some(p) = &mut self.programs else { return };
        if self.icon_job.is_some() {
            return;
        }
        let Some(index) = &p.index else {
            return;
        };
        let start = self.search.selected.saturating_sub(ROWS - 1);
        let missing: std::collections::BTreeSet<_> = (start..(start + ROWS).min(p.count()))
            .filter_map(|pos| {
                let name = if let Some(i) = p.actions {
                    index.entries[i]
                        .actions
                        .get(pos)?
                        .icon
                        .as_ref()
                        .or(index.entries[i].icon.as_ref())?
                } else {
                    index.entries[*p.matches.get(pos)?].icon.as_ref()?
                };
                p.icons.touch(name).is_none().then(|| name.clone())
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let wake = p.wake.clone();
        if std::thread::Builder::new()
            .name("ses-icons".into())
            .spawn(move || {
                let icons = missing
                    .into_iter()
                    .map(|name| {
                        let value = crate::icons::resolve_application(&name, 40);
                        (name, value)
                    })
                    .collect();
                if tx.send(icons).is_ok() {
                    wake.ping();
                }
            })
            .is_ok()
        {
            self.icon_job = Some(rx);
        }
    }
    pub(crate) fn receive_background(&mut self) -> bool {
        // Keep one job across picker lifetimes. Late completions carry
        // icon names, never entry indices or application activation requests.
        let icons = match self.icon_job.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => None,
            Some(result) => {
                self.icon_job = None;
                result.ok()
            }
        };
        let Some(programs) = &mut self.programs else {
            self.catalog.receive();
            return false;
        };
        let mut updated = false;
        if let Some(icons) = icons {
            for (name, image) in icons {
                let bytes =
                    name.capacity() + image.as_ref().map_or(0, |art| art.pixels().data().len());
                let _ = programs.icons.insert(name, image, bytes);
            }
            updated = true;
        }
        let Some(rx) = &programs.pending else {
            return updated;
        };
        let event = rx.try_recv();
        if matches!(event, Err(TryRecvError::Empty)) {
            return updated;
        }
        programs.pending = None;
        match event {
            Ok(Completion::Loaded(index)) => {
                if let Some(settings) = programs.reopen.take() {
                    programs.load(Some(index), settings);
                    return true;
                }
                programs.index = Some(index);
                programs.filter(&self.search.line.query);
            }
            Ok(Completion::Launched(Ok(()))) => self.close(),
            Ok(Completion::Launched(Err(e))) => programs.error = Some(e),
            Err(_) => programs.error = Some("读取应用失败"),
        }
        true
    }
    pub(crate) fn preedit_caret(&mut self, caret: Option<usize>) {
        self.search.line.caret = caret.filter(|&i| self.search.line.preedit.is_char_boundary(i));
    }
    pub(crate) fn search_cursor(&self, width: i32) -> i32 {
        let Viewport { text, cursor, .. } = self.search.visible(self, width);
        drop(Zeroizing::new(text));
        cursor.unwrap_or(18)
    }
    pub(crate) fn composing(&self) -> bool {
        !self.search.line.preedit.is_empty()
    }
    pub(crate) fn search_text(&self) -> Option<&str> {
        if self.approval().is_some() {
            return None;
        }
        match self.panel.as_ref()?.location.page {
            Page::Main(Module::Clipboard) if self.clip_search() => Some(&self.search.line.query),
            Page::Main(Module::Launcher)
                if self.programs.as_ref().is_some_and(|p| p.actions.is_none()) =>
            {
                Some(&self.search.line.query)
            }
            _ => None,
        }
    }
    pub(crate) fn edit_search(&mut self, text: &str, preedit: &str, delete: usize) {
        if self.search_text().is_none() {
            return;
        }
        self.edit_ime(text, preedit, delete, 0);
    }
    pub(crate) fn edit_ime(&mut self, text: &str, preedit: &str, before: usize, after: usize) {
        if self.search_text().is_some() && self.search.line.change(text, preedit, before, after) {
            self.refilter();
        }
    }
    fn refilter(&mut self) {
        self.search.selected = 0;
        {
            if let Some(programs) = &mut self.programs {
                programs.filter(&self.search.line.query);
            }
            if self.clipboard_panel() {
                self.filter_clips();
            }
        }
    }
    pub(crate) fn program_options(&mut self, i: usize) {
        let Some(programs) = &mut self.programs else {
            return;
        };
        if programs
            .index
            .as_ref()
            .and_then(|index| index.entries.get(i))
            .is_some_and(|app| !app.actions.is_empty())
            && programs.matches.contains(&i)
        {
            programs.actions = Some(i);
            programs.error = None;
            self.search.selected = 0;
            self.search.line.preedit = Default::default();
        }
    }
    pub(super) fn program_back(&mut self) {
        if let Some(p) = &mut self.programs
            && let Some(i) = p.actions.take()
        {
            self.search.selected = p.matches.iter().position(|&a| a == i).unwrap_or(0);
            p.error = None;
        } else {
            self.close();
        }
    }
    pub(super) fn launch(&mut self, i: usize, action: Option<usize>) {
        let read_only = self.state().read_only();
        if let Some(programs) = &mut self.programs {
            programs.launch(i, action, read_only);
        }
    }
    pub(super) fn program_key(&mut self, key: &Key) -> bool {
        let Some(p) = &self.programs else {
            return false;
        };
        let selection = self.search.selected;
        match key {
            Key::Escape | Key::Left if p.actions.is_some() => self.program_back(),
            Key::Escape => self.close(),
            Key::Backspace if p.actions.is_some() => self.program_back(),
            Key::Backspace => self.erase_text(false, false),
            Key::Next if p.actions.is_none() => {
                if let Some(i) = p.matches.get(selection) {
                    self.program_options(*i);
                }
            }
            Key::Enter if self.search.line.preedit.is_empty() => {
                if let Some(i) = p.actions {
                    self.launch(i, Some(selection));
                } else if let Some(i) = p.matches.get(selection) {
                    self.launch(*i, None);
                }
            }
            _ => {
                self.search.navigate(key, p.count());
            }
        }
        true
    }
    pub(super) fn scroll_programs(&mut self, delta: i32) -> bool {
        let Some(p) = &self.programs else {
            return false;
        };
        self.search.scroll(delta, p.count());
        true
    }
}

impl View<'_> {
    pub(super) fn search_heading(&mut self, shell: &Shell, placeholder: &str, limit: i32) {
        let t = self.theme;
        self.frame.scene.search_field = Some(Rect::new(0, 0, limit, 48));
        let search = &shell.search;
        let plain = search.line.query.is_empty() && search.line.preedit.is_empty();
        self.frame.scene.private |= !plain;
        let Viewport {
            mut text,
            cursor,
            marked,
            selection,
            ..
        } = search.visible(shell, limit);
        if let Some((x, w)) = selection
            && w > 0
        {
            self.frame.scene.fill(Rect::new(x - 2, 12, w, 24), t.track);
        }
        if plain {
            text = placeholder.to_string();
        }
        let c = if plain { t.secondary } else { t.foreground };
        self.frame
            .scene
            .text(Rect::new(18, 10, limit - 35, 28), text, 15, c, Align::Left);
        if let Some(x) = cursor {
            self.frame.scene.fill(Rect::new(x, 14, 1, 20), t.accent);
        }
        if let Some((x, w)) = marked {
            self.frame.scene.fill(Rect::new(x, 36, w, 1), t.accent);
        }
        self.divider(48);
    }
    pub(super) fn launcher(&mut self, shell: &Shell, space: i32) -> i32 {
        let Some(p) = &shell.programs else {
            self.message(27, "启动器不可用");
            return 56;
        };
        let t = self.theme;
        let w = self.w();
        let action_entry = p.actions.and_then(|i| p.index.as_ref()?.entries.get(i));
        if let Some(app) = action_entry {
            let focus = self.target(Rect::new(0, 0, w, 46), Action::ProgramBack, "返回");
            self.frame
                .scene
                .icon(26, 23, Icon::Left, 13, self.color(focus, t.accent));
            self.frame.scene.text(
                Rect::new(47, 7, w - 64, 32),
                &app.name,
                16,
                self.color(focus, t.foreground),
                Align::Left,
            );
        } else {
            self.search_heading(shell, "搜索应用", w);
        }
        let mut y = 52;
        if let Some(note) = p.error.or_else(|| {
            // Keep the results in place until activation succeeds or fails.
            if p.index.is_none() && p.pending.is_some() {
                Some("读取应用…")
            } else if p.count() == 0 {
                Some("没有匹配的应用")
            } else if shell.state().read_only() {
                Some("只读模式")
            } else {
                None
            }
        }) {
            self.message(y + 19, note);
            y += 38;
        }
        let Some(index) = p.index.as_ref() else {
            return y + 7;
        };
        let rows = ((space - y - 6) / 50).clamp(1, ROWS as i32) as usize;
        let selected = shell.search.selected;
        let start = selected.saturating_sub(rows - 1);
        for pos in start..(start + rows).min(p.count()) {
            let (i, action, name, description, more) = if let Some(app) = action_entry {
                (
                    p.actions.unwrap(),
                    Some(pos),
                    &app.actions[pos].name,
                    "",
                    false,
                )
            } else {
                let i = p.matches[pos];
                let item = &index.entries[i];
                (
                    i,
                    None,
                    &item.name,
                    item.description.as_str(),
                    !item.actions.is_empty(),
                )
            };
            let active = self.target(
                Rect::new(0, y, w - if more { 46 } else { 0 }, 50),
                Action::Launch(i, action),
                name,
            ) || selected == pos;
            if selected == pos {
                self.frame.scene.fill(Rect::new(0, y, w, 50), t.accent);
            }
            let c = self.color(active, t.foreground);
            let icon = if let Some(j) = action {
                index.entries[i].actions[j]
                    .icon
                    .as_ref()
                    .or(index.entries[i].icon.as_ref())
            } else {
                index.entries[i].icon.as_ref()
            };
            if let Some(name) = icon
                && let Some(Some(art)) = p.icons.peek(name)
            {
                self.frame
                    .scene
                    .app_icon(Rect::new(15, y + 14, 22, 22), art, name, c);
            } else {
                self.frame
                    .scene
                    .icon(26, y + 25, Icon::Launcher, 16, self.color(active, t.accent));
            }
            let right = if more { 46 } else { 18 };
            let label_y = if description.is_empty() { 13 } else { 3 };
            self.frame.scene.text(
                Rect::new(48, y + label_y, w - 48 - right, 24),
                name,
                14,
                c,
                Align::Left,
            );
            if !description.is_empty() {
                self.frame.scene.text(
                    Rect::new(48, y + 25, w - 48 - right, 21),
                    description,
                    12,
                    self.color(active, t.secondary),
                    Align::Left,
                );
            }
            if more {
                let focused = self.target(
                    Rect::new(w - 46, y, 46, 50),
                    Action::ProgramOptions(i),
                    "应用操作",
                );
                self.frame.scene.icon(
                    w - 24,
                    y + 25,
                    Icon::Right,
                    12,
                    self.color(focused || active, t.secondary),
                );
            }
            y += 50;
        }
        y + 6
    }
}

impl Shell {
    pub(crate) fn selection(&self) -> (usize, usize) {
        let l = &self.search.line;
        (l.cursor, l.anchor)
    }
    pub(crate) fn selected_text(&self) -> &str {
        let l = &self.search.line;
        &l.query[l.selection()]
    }
    pub(crate) fn erase_text(&mut self, right: bool, word: bool) {
        if self.search.line.erase(right, word) {
            self.refilter();
        }
    }
    pub(crate) fn move_text(&mut self, key: Key, extend: bool, word: bool) {
        let l = &mut self.search.line;
        let range = l.selection();
        let end = l.query.len();
        let to = match key {
            Key::Home => 0,
            Key::End => end,
            Key::Left | Key::Right if !extend && !word && !range.is_empty() => {
                if key == Key::Left {
                    range.start
                } else {
                    range.end
                }
            }
            Key::Left | Key::Right => l.step(key == Key::Right, word),
            _ => return,
        };
        l.position(to, extend)
    }
    pub(crate) fn place_text(&mut self, x: i32, width: i32, extend: bool, word: bool) -> bool {
        let before = self.selection();
        let Viewport { text, start, .. } = self.search.visible(self, width);
        let text = Zeroizing::new(text);
        let stops: Vec<_> = text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        let i = stops.windows(2).collect::<Vec<_>>().partition_point(|v| {
            let mid = (self.measure(&text[..v[0]], 15) + self.measure(&text[..v[1]], 15)) / 2;
            x >= 18 + mid
        });
        let at = start + stops[i];
        if word {
            self.search.line.word(at)
        } else {
            self.search.line.position(at, extend)
        }
        self.selection() != before
    }
}

#[cfg(test)]
mod measurement_tests {
    use super::*;
    #[test]
    fn caret_and_ime_share_shaped_private_text() {
        if std::env::var_os("SES_FONT").is_none() {
            assert!(std::env::var_os("SES_VERIFY_GOLDENS").is_none());
            return;
        }
        let mut shell = Shell::new(
            Default::default(),
            crate::backend::Mock::new(false),
            Default::default(),
        );
        assert_eq!(shell.search_cursor(360), 14);
        shell.search.line.change("中e\u{301}", "文👩‍💻", 0, 0);
        shell.preedit_caret(Some("文".len()));
        let Viewport {
            cursor,
            marked: underline,
            ..
        } = shell.search.visible(&shell, 360);
        assert_eq!(cursor, Some(shell.search_cursor(360)));
        assert_eq!(cursor, Some(20 + shell.measure("中e\u{301}文", 15)));
        assert_eq!(underline.unwrap().0, 20 + shell.measure("中e\u{301}", 15));
        shell.preedit_caret(Some(1));
        assert_eq!(shell.search.line.caret, None);
        assert_eq!(
            shell.search.line.cursor - shell.search.line.step(false, false),
            "e\u{301}".len()
        );
        shell.search.line.change(&"中文".repeat(40), "", 0, 0);
        let Viewport { text, cursor, .. } = shell.search.visible(&shell, 144);
        assert!(shell.search.line.query.ends_with(&text));
        assert!(cursor.unwrap() <= 144 - 25);
    }
}
