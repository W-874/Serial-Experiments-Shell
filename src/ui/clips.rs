//! The optional Wayland capture worker lives independently of its picker.
//! Only an opaque, still-live row ID can restore data to the selection.
use super::{Action, Key, Page, Shell, View};
use crate::{
    backend::Status,
    clipboard::{Client, Item},
    config::Module,
    layout::Rect,
    render::{Align, Icon},
};
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Clips {
    pub(super) confirm: bool,
    client: Option<Client>,
    paused: bool,
    error: Option<&'static str>,
    filtered: Vec<usize>,
}

impl Shell {
    pub(crate) fn sync_clipboard(&mut self, named_display: bool, wanted: bool) {
        if self.state().is_mock() || self.state().read_only() || !wanted {
            self.reset_clips(self.cfg.enabled(Module::Clipboard));
            return;
        }
        if self.clips.client.is_some() || self.clips.error.is_some() {
            return;
        }
        if !named_display {
            self.clips.error = Some("无法在预先打开的显示连接上使用剪贴板");
            return;
        }
        if let Some(wake) = self.wake.clone() {
            let mut settings = self.cfg.clipboard.clone();
            settings.privacy |= self.clips.paused;
            match Client::start(&settings, wake) {
                Ok(client) => self.clips.client = Some(client),
                Err(error) => self.clips.error = Some(error),
            }
        }
    }

    pub(super) fn configure_clips(&mut self, cfg: &crate::clipboard::Settings) {
        let changed = cfg.privacy != self.cfg.clipboard.privacy;
        if changed {
            if self.clipboard_panel() {
                self.clips.confirm = false;
                self.search = Default::default();
                self.editor_epoch = self.editor_epoch.wrapping_add(1);
            }
            self.clips.paused = cfg.privacy;
        }
        if let Some(client) = &mut self.clips.client {
            client.configure(cfg, changed);
            if !client.listening {
                self.clips.filtered.clear();
            }
        }
    }
    pub(crate) fn clipboard_deadline(&self) -> Option<Instant> {
        self.clips.client.as_ref().and_then(Client::deadline)
    }

    pub(crate) fn retry_clipboard(&mut self, now: Instant) -> bool {
        self.clips.client.as_mut().is_some_and(|c| c.retry(now)) && self.clipboard_panel()
    }

    pub(super) fn reset_clips(&mut self, keep_pause: bool) {
        let paused = keep_pause && self.clips.paused;
        self.clips = Clips {
            paused,
            ..Default::default()
        };
    }
    pub(crate) fn clipboard_stats(&self) -> Value {
        let client = self.clips.client.as_ref();
        let items = client.map_or(&[][..], |c| c.items.as_slice());
        let fallback = if self.clips.error.is_some() {
            Status::Unavailable
        } else {
            Status::Disabled
        };
        let open = self.clipboard_panel();
        json!({
            "listening":client.is_some_and(|c|c.listening),
            "privacy":client.is_some_and(|c|c.privacy),
            "status":client.map_or(fallback,|c|c.status),
            "count":items.len(),
            "images":items.iter().filter(|i|i.thumbnail.is_some()).count(),
            "matches":if open {self.clips.filtered.len()} else {items.len()},
            "selected":if open {self.search.selected} else {0},
        })
    }
    pub(crate) fn clipboard_panel(&self) -> bool {
        self.panel
            .as_ref()
            .is_some_and(|p| p.location.page == Page::Main(Module::Clipboard))
    }
    pub(super) fn clip_search(&self) -> bool {
        self.clipboard_panel()
            && !self.clips.confirm
            && self
                .clips
                .client
                .as_ref()
                .is_some_and(|c| c.listening && !c.privacy)
    }
    pub(crate) fn receive_clips(&mut self) -> bool {
        let keep = self.clip(self.search.selected).map(|item| item.id);
        if !self.clips.client.as_mut().is_some_and(Client::drain) {
            return false;
        }
        self.clips.error = None;
        if !self.clipboard_panel() {
            self.clips.filtered.clear();
            return false;
        }
        if !self.clip_search() && !self.clips.confirm {
            self.search = Default::default();
            self.editor_epoch = self.editor_epoch.wrapping_add(1);
        }
        self.filter_clips();
        if let Some(id) = keep
            && let Some(pos) = (0..self.clips.filtered.len())
                .find(|&pos| self.clip(pos).is_some_and(|item| item.id == id))
        {
            self.search.selected = pos;
        }
        true
    }
    pub(super) fn filter_clips(&mut self) {
        self.clips.filtered.clear();
        if let Some(c) = &self.clips.client {
            self.clips
                .filtered
                .extend(c.items.iter().enumerate().filter_map(|(i, item)| {
                    (self.search.line.query.is_empty() || item.matches(&self.search.line.query))
                        .then_some(i)
                }));
        }
        self.search.selected = self
            .search
            .selected
            .min(self.clips.filtered.len().saturating_sub(1));
    }
    fn clip(&self, pos: usize) -> Option<&Item> {
        self.clips
            .client
            .as_ref()?
            .items
            .get(*self.clips.filtered.get(pos)?)
    }
    pub(super) fn clip_action(&mut self, action: Action) {
        if !self.clipboard_panel() {
            return;
        }
        let Some(client) = &mut self.clips.client else {
            return;
        };
        let result = match action {
            Action::ClipSelect(id) => client.select(id),
            Action::ClipRemove(id) => client.remove(id),
            Action::ClipClear if client.listening && !client.items.is_empty() => {
                self.clips.confirm = true;
                return;
            }
            Action::ClipCancel => {
                self.clips.confirm = false;
                return;
            }
            Action::ClipConfirm if self.clips.confirm => {
                self.clips.confirm = false;
                client.clear()
            }
            Action::ClipPrivacy => client.toggle_privacy(),
            _ => return,
        };
        self.clips.error = result.err();
        if result.is_err() {
            return;
        }
        match action {
            Action::ClipSelect(_) => self.close(),
            Action::ClipPrivacy | Action::ClipConfirm => {
                if action == Action::ClipPrivacy {
                    self.clips.paused = client.privacy;
                }
                self.search = Default::default();
                self.editor_epoch = self.editor_epoch.wrapping_add(1);
                self.clips.filtered.clear();
            }
            Action::ClipRemove(id) => self
                .clips
                .filtered
                .retain(|&i| client.items.get(i).is_some_and(|entry| entry.id != id)),
            _ => {}
        }
    }
    pub(super) fn clip_key(&mut self, key: &Key) -> bool {
        if !self.clipboard_panel() {
            return false;
        }
        if self.clips.confirm {
            match key {
                Key::Enter => self.clip_action(Action::ClipConfirm),
                Key::Escape => self.clip_action(Action::ClipCancel),
                _ => {}
            }
            return true;
        }
        match key {
            Key::Escape => return false,
            Key::TogglePrivacy => self.clip_action(Action::ClipPrivacy),
            Key::ClearHistory => self.clip_action(Action::ClipClear),
            Key::Delete | Key::Enter if self.search.line.preedit.is_empty() => {
                if let Some(item) = self.clip(self.search.selected) {
                    let id = item.id;
                    self.clip_action(if *key == Key::Delete {
                        Action::ClipRemove(id)
                    } else {
                        Action::ClipSelect(id)
                    });
                }
            }
            Key::Backspace => self.erase_text(false, false),
            _ => {
                self.search.navigate(key, self.clips.filtered.len());
            }
        }
        true
    }
    pub(super) fn scroll_clips(&mut self, delta: i32) -> bool {
        if !self.clipboard_panel() {
            return false;
        }
        self.search.scroll(delta, self.clips.filtered.len());
        true
    }
}

impl View<'_> {
    pub(super) fn clipboard(&mut self, shell: &Shell, space: i32) -> i32 {
        let t = self.theme;
        let w = self.w();
        let Some(client) = &shell.clips.client else {
            self.message(28, shell.clips.error.unwrap_or("剪贴板不可用"));
            return 58;
        };
        self.frame.scene.private = client.listening;
        if shell.clips.confirm {
            self.message(28, "确定清空全部剪贴板历史？");
            self.choice(70, Action::ClipCancel, "取消 · Esc", false);
            self.choice(112, Action::ClipConfirm, "清空全部 · Enter", false);
            return 140;
        }
        if client.listening {
            self.search_heading(shell, "搜索剪贴板", w - 92);
        } else {
            self.frame.scene.text(
                Rect::new(18, 11, w - 116, 26),
                "剪贴板",
                16,
                t.foreground,
                Align::Left,
            );
            self.divider(48);
        }
        let focused = self.target(
            Rect::new(w - 91, 0, 44, 48),
            Action::ClipPrivacy,
            if client.privacy {
                "恢复记录 · F2"
            } else {
                "隐私模式 · F2"
            },
        );
        let accent = if client.privacy {
            t.accent
        } else {
            t.secondary
        };
        self.frame
            .scene
            .icon(w - 69, 24, Icon::Lock, 15, self.color(focused, accent));
        let has_data = client.listening && !client.items.is_empty();
        let focused = has_data
            && self.target(
                Rect::new(w - 47, 0, 47, 48),
                Action::ClipClear,
                "清空历史 · F3",
            );
        self.frame.scene.icon(
            w - 24,
            24,
            Icon::Delete,
            14,
            self.color(focused, if has_data { t.secondary } else { t.disabled }),
        );
        let mut y = 52;
        let note = shell.clips.error.or_else(|| {
            if client.privacy {
                Some("隐私模式 · 已暂停记录")
            } else if client.deadline().is_some() {
                Some("剪贴板已断开 · 将自动重试")
            } else if !client.listening {
                Some(client.status.label())
            } else if client.items.is_empty() {
                // Display the policy independently of whether a sender
                // offered marked content. Do not signal individual skips.
                Some(if shell.cfg.clipboard.filter_sensitive {
                    "暂无记录 · 敏感内容过滤已开启"
                } else {
                    "暂无剪贴板记录"
                })
            } else if shell.clips.filtered.is_empty() {
                Some("没有匹配的记录")
            } else {
                None
            }
        });
        if let Some(text) = note {
            self.message(y + 20, text);
            y += 42;
        }
        let rows = ((space - y - 6) / 50).clamp(1, 7) as usize;
        let selected = shell.search.selected;
        let start = selected.saturating_sub(rows - 1);
        for pos in start..(start + rows).min(shell.clips.filtered.len()) {
            let Some(item) = shell.clip(pos) else {
                continue;
            };
            let chosen = pos == selected;
            self.target(
                Rect::new(0, y, w - 47, 50),
                Action::ClipSelect(item.id),
                "恢复到剪贴板",
            );
            self.target(
                Rect::new(w - 47, y, 47, 50),
                Action::ClipRemove(item.id),
                "删除记录",
            );
            if chosen {
                self.frame.scene.fill(Rect::new(0, y, w, 50), t.accent);
            }
            if let Some(art) = &item.thumbnail {
                self.frame
                    .scene
                    .cover(Rect::new(12, y + 8, 34, 34), Some(art.clone()));
            } else {
                self.frame.scene.icon(
                    27,
                    y + 25,
                    Icon::Clipboard,
                    15,
                    self.color(chosen, t.accent),
                );
            }
            self.frame.scene.text(
                Rect::new(54, y + 12, w - 105, 26),
                &item.label,
                14,
                self.color(chosen, t.foreground),
                Align::Left,
            );
            self.frame.scene.icon(
                w - 24,
                y + 25,
                Icon::Close,
                12,
                self.color(chosen, t.secondary),
            );
            y += 50;
        }
        y + 6
    }
}
