//! A notification never owns keyboard focus. Its compact surface can open the
//! existing history view; callbacks are valid only for the current snapshot.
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
    pub(crate) fn popup(&self, width: i32, hover: Option<&Action>) -> Option<Frame> {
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
        let id = notifications.popup?;
        let (i, notice) = notifications
            .items
            .iter()
            .enumerate()
            .find(|(_, n)| n.id == id && n.active)?;
        let w = width.min(360);
        let t = &self.cfg.theme;
        let (title_color, body_color) = message_colors(notice, t);
        let buttons = notice.actions.len().min(2);
        let body = popup_height(&notice.summary, &notice.body);
        let mut view = View::new(t, w, body + buttons as i32 * 40, None, hover);
        view.target(
            Rect::new(0, 0, (w - 42).max(1), body),
            Action::ShowNotice(id),
            "查看通知",
        );
        view.target(
            Rect::new(w - 42, 0, 42, 42),
            Action::Device(Command::Dismiss(i)),
            "移除",
        );
        view.frame.scene.icon(26, 22, Icon::Bell, 14, title_color);
        view.frame.scene.text(
            Rect::new(47, 10, w - 92, 24),
            &notice.app,
            14,
            t.foreground,
            Align::Left,
        );
        view.frame
            .scene
            .icon(w - 22, 22, Icon::Close, 13, t.secondary);
        view.frame.scene.text(
            Rect::new(18, 38, w - 66, 24),
            &notice.summary,
            14,
            title_color,
            Align::Left,
        );
        if !notice.body.is_empty() {
            view.frame.scene.text(
                Rect::new(18, body - 34, w - 66, 24),
                &notice.body,
                13,
                body_color,
                Align::Left,
            );
        }
        for (j, label) in notice.actions.iter().take(buttons).enumerate() {
            view.choice(
                body + 20 + j as i32 * 40,
                Action::Device(Command::InvokeNotice(i, Some(j))),
                label,
                false,
            );
        }
        Some(view.frame)
    }
}

impl View<'_> {
    pub(super) fn notice(&mut self, shell: &Shell, n: &Notice, index: usize) -> i32 {
        self.back_heading(&n.app);
        let w = self.w();
        let mut y = 50;
        // Keep the detail page readable even for long tokens without spaces.
        let (title_color, body_color) = message_colors(n, self.theme);
        for (paragraph, size, color) in [(&n.summary, 14, title_color), (&n.body, 13, body_color)] {
            if paragraph.is_empty() {
                continue;
            }
            for line in wrapped(paragraph, w - 36, |part| shell.measure(part, size)) {
                self.frame
                    .scene
                    .text(Rect::new(18, y, w - 36, 24), line, size, color, Align::Left);
                y += 23;
            }
            y += 8;
        }
        self.divider(y);
        y += 22;
        if n.active && n.default_action {
            self.choice(
                y,
                Action::Device(Command::InvokeNotice(index, None)),
                "打开",
                false,
            );
            y += 41;
        }
        if n.active {
            for (i, label) in n.actions.iter().enumerate() {
                self.choice(
                    y,
                    Action::Device(Command::InvokeNotice(index, Some(i))),
                    label,
                    false,
                );
                y += 41;
            }
        }
        self.choice(y, Action::Device(Command::Dismiss(index)), "移除", false);
        y + 28
    }
}

fn popup_height(summary: &str, body: &str) -> i32 {
    if summary.is_empty() || body.is_empty() {
        72
    } else {
        96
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
    fn body_only_occupies_first_row() {
        assert_eq!(popup_height("", "body") - 34, 38);
        assert_eq!(popup_height("title", "body") - 34, 62);
    }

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
