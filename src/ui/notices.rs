//! Live and historical cards share geometry and generation-checked targets.
use super::{Action, Frame, Shell, View};
use crate::{
    backend::{Command, Notice, NoticeUrgency},
    config::{Color, Theme},
    layout::Rect,
    render::{Align, Icon},
};
use unicode_segmentation::UnicodeSegmentation;

impl NoticeUrgency {
    // The history list has distinct normal colors for its icon and text.
    // The urgency hint never changes the content, icons or hit targets.
    pub(super) fn tint(self, theme: &Theme, normal: Color) -> Color {
        match self {
            Self::Low => theme.secondary,
            Self::Normal => normal,
            Self::Critical => theme.danger,
        }
    }
}

fn message_colors(notice: &Notice, theme: &Theme) -> (Color, Color) {
    let title = notice.urgency.tint(theme, theme.accent);
    let body = if notice.summary.is_empty() {
        title
    } else {
        theme.secondary
    };
    (title, body)
}

impl Shell {
    pub(crate) fn popup(&self, width: i32, height: i32, hover: Option<&Action>) -> Option<Frame> {
        use crate::config::Module::*;
        // Suppress duplicates in history, and never overlay prompts or
        // private data. On other pages the host also checks actual overlap.
        if self.panel.as_ref().is_some_and(|panel| {
            matches!(
                panel.section(),
                Clock | Notifications | Power | Lock | Clipboard | Network | Bluetooth
            )
        }) || self.external_prompt()
            || self.approval().is_some()
        {
            return None;
        }
        let notifications = &self.state().notices;
        let w = width.min(360);
        let mut view = View::new(&self.cfg.theme, w, 1, None, hover);
        let mut y = 0;
        for id in &notifications.popups {
            let Some(n) = notifications.items.iter().find(|n| n.id == *id && n.active) else {
                continue;
            };
            let card = Card::new(self, n, w, true);
            if y + card.height > height {
                break;
            }
            y = view.card(n, card, w, y);
        }
        view.frame.scene.h = y;
        (y > 0).then_some(view.frame)
    }
}

pub(crate) fn generation(action: &Action) -> Option<usize> {
    match action {
        Action::ShowNotice(k)
        | Action::MoreNotice(k, _)
        | Action::Device(
            Command::InvokeNotice(k, _) | Command::OpenNoticeApp(k) | Command::Dismiss(k),
        ) => Some(*k),
        _ => None,
    }
}

pub(super) fn body_action(n: &Notice) -> Action {
    if n.active && n.default_action {
        Action::Device(Command::InvokeNotice(n.generation, None))
    } else if n.can_open_app {
        Action::Device(Command::OpenNoticeApp(n.generation))
    } else {
        Action::ShowNotice(n.generation)
    }
}

struct Card<'a> {
    expanded: bool,
    lines: Vec<(&'a str, bool)>,
    buttons: Vec<(Rect, Option<usize>)>,
    height: i32,
    next: usize,
}
impl<'a> Card<'a> {
    fn new(shell: &Shell, n: &'a Notice, w: i32, popup: bool) -> Self {
        let expanded = shell.expanded == Some(n.id);
        let mut lines = vec![];
        for (text, title) in [(&n.summary, true), (&n.body, false)] {
            if text.is_empty() {
                continue;
            }
            if expanded {
                for line in wrapped(text, w - 60, |part| {
                    shell.measure(part, if title { 14 } else { 13 })
                }) {
                    lines.push((line, title));
                    if popup && lines.len() >= 10 {
                        break;
                    }
                }
            } else {
                lines.push((text.as_str(), title));
            }
        }
        let base = 48 + 24 * lines.len() as i32;
        let (mut x, mut y) = (14, base);
        let mut buttons = vec![];
        let start = if popup && shell.more.0 == n.generation {
            shell.more.1
        } else {
            0
        };
        let mut next = 0;
        for (i, label) in n.actions.iter().enumerate().skip(start) {
            let width = (shell.measure(label, 13)
                + 26
                + if n.action_art.get(i).is_some_and(Option::is_some) {
                    22
                } else {
                    0
                })
            .clamp(52, (w - 28).max(52));
            if x + width > w - 14 {
                y += 40;
                x = 14;
            }
            if popup && y >= base + 120 {
                next = i;
                break;
            }
            buttons.push((Rect::new(x, y, width, 32), Some(i)));
            x += width + 6;
        }
        if next != 0 || start != 0 {
            if x + 76 > w - 14 {
                y += 40;
                x = 14;
            }
            buttons.push((Rect::new(x, y, 76, 32), None));
        }
        let height = if buttons.is_empty() { base } else { y + 40 };
        Self {
            expanded,
            lines,
            buttons,
            height,
            next,
        }
    }
}

impl View<'_> {
    pub(super) fn cards(
        &mut self,
        shell: &Shell,
        p: &super::Panel,
        w: i32,
        start: i32,
        media: bool,
    ) -> i32 {
        let rows = &shell.state().notices.items;
        let count = if media { 2 } else { 4 };
        // An incoming item can move a focused or expanded card even in
        // a short list. Keep the anchored first row at its current height
        // and allow scrolling back to the new messages above it.
        let max = rows
            .len()
            .saturating_sub(count)
            .max(p.notification_offset.min(rows.len().saturating_sub(1)));
        self.frame.notification_limit = max;
        let mut y = start;
        for n in rows.iter().skip(p.notification_offset.min(max)).take(count) {
            let card = Card::new(shell, n, w, false);
            y = self.card(n, card, w, y);
        }
        let height = y.max(300);
        self.frame.notification_area = Some(Rect::new(0, start, w, height - start));
        height
    }
    fn card(&mut self, n: &Notice, card: Card<'_>, w: i32, y: i32) -> i32 {
        let t = self.theme;
        let (title, body) = message_colors(n, t);
        let k = n.generation;
        let action = body_action(n);
        let separate_expand = !matches!(action, Action::ShowNotice(_));
        let body_h = 48 + 24 * card.lines.len() as i32;
        let focus = self.target(
            Rect::new(0, y, w - 42, body_h),
            action,
            format!("{} · {}", n.app, n.headline()),
        );
        let close = self.target(
            Rect::new(w - 42, y, 42, 42),
            Action::Device(Command::Dismiss(k)),
            "移除",
        );
        self.frame.scene.fill(Rect::new(14, y, w - 28, 1), t.border);
        // When the body already opens the app, its hit area includes the icon.
        let app_focus = if n.can_open_app && n.active && n.default_action {
            self.target(
                Rect::new(6, y + 2, 40, 38),
                Action::Device(Command::OpenNoticeApp(k)),
                "打开应用",
            )
        } else {
            false
        };
        let inset = if separate_expand {
            let (icon, label) = if card.expanded {
                (Icon::Up, "收起")
            } else {
                (Icon::Down, "展开")
            };
            let arrow = self.target(Rect::new(w - 80, y, 38, 42), Action::ShowNotice(k), label);
            self.frame.scene.icon(
                w - 61,
                y + 22,
                icon,
                15,
                self.color(arrow || focus, t.secondary),
            );
            38
        } else {
            0
        };
        let accent = self.color(focus || app_focus, title);
        if let Some(art) = &n.art {
            self.frame
                .scene
                .app_icon(Rect::new(16, y + 12, 20, 20), art, &n.icon_name, accent);
        } else {
            self.frame.scene.icon(26, y + 22, Icon::Bell, 14, accent);
        }
        self.frame.scene.icon(
            w - 22,
            y + 22,
            Icon::Close,
            13,
            self.color(close, t.secondary),
        );
        self.frame.scene.text(
            Rect::new(47, y + 10, w - 154 - inset, 24),
            &n.app,
            14,
            self.color(focus, t.foreground),
            Align::Left,
        );
        self.frame.scene.text(
            Rect::new(w - 100 - inset, y + 10, 54, 24),
            &n.time,
            12,
            self.color(focus, t.secondary),
            Align::Right,
        );
        for (i, (line, heading)) in card.lines.into_iter().enumerate() {
            self.frame.scene.text(
                Rect::new(18, y + 38 + i as i32 * 24, w - 60, 24),
                line,
                if heading { 14 } else { 13 },
                self.color(focus, if heading { title } else { body }),
                Align::Left,
            );
        }
        if let Some(progress) = n.progress {
            self.frame
                .scene
                .fill(Rect::new(18, y + body_h - 7, w - 36, 3), t.track);
            self.frame.scene.fill(
                Rect::new(18, y + body_h - 7, (w - 36) * i32::from(progress) / 100, 3),
                self.color(focus, title),
            );
        }
        for (mut rect, index) in card.buttons {
            rect.y += y;
            let (label, action) = match index {
                Some(i) => (
                    n.actions[i].as_str(),
                    Action::Device(Command::InvokeNotice(k, Some(i))),
                ),
                None => (
                    if card.next == 0 { "返回" } else { "更多" },
                    Action::MoreNotice(k, card.next),
                ),
            };
            self.frame.scene.fill(rect, t.track);
            let focused = self.target(rect, action, label);
            let color = self.color(focused, t.foreground);
            if let Some(i) = index
                && let Some(Some(art)) = n.action_art.get(i)
            {
                self.frame.scene.app_icon(
                    Rect::new(rect.x + 6, rect.y + 7, 18, 18),
                    art,
                    &n.action_icons[i],
                    color,
                );
                rect.x += 22;
                rect.w -= 22;
            }
            self.frame.scene.text(rect, label, 13, color, Align::Center);
        }
        y + card.height
    }
}

// Probe only a line-sized prefix, even for a long unbroken paragraph.
fn wrapped(text: &str, limit: i32, measure: impl Fn(&str) -> i32) -> Vec<&str> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            lines.push("");
            continue;
        }
        let ends: Vec<_> = paragraph
            .grapheme_indices(true)
            .map(|(i, g)| i + g.len())
            .collect();
        let (mut start, mut i) = (0, 0);
        while i < ends.len() {
            let fits = |&end: &usize| measure(&paragraph[start..end]) <= limit;
            let mut count = 1;
            while count < ends.len() - i && fits(&ends[i + count - 1]) {
                count *= 2;
            }
            let take = ends[i..(i + count).min(ends.len())]
                .partition_point(fits)
                .max(1);
            i += take;
            let end = ends[i - 1];
            lines.push(&paragraph[start..end]);
            start = end;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_lines_respect_graphemes_and_explicit_breaks() {
        assert_eq!(
            wrapped("汉A👩‍💻e\u{301}\nB", 2, |s| s.graphemes(true).count()
                as i32),
            ["汉A", "👩‍💻e\u{301}", "B"]
        );
        assert_eq!(wrapped("超长", 1, |_| 42), ["超", "长"]);
    }
}
