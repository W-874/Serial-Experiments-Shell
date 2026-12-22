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
        let body = if notice.body.is_empty() { 72 } else { 96 };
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
                Rect::new(18, 62, w - 66, 24),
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
    pub(super) fn notice(&mut self, n: &Notice, index: usize) -> i32 {
        self.back_heading(&n.app);
        let w = self.w();
        let mut y = 50;
        // Keep the detail page readable even for long tokens without spaces.
        let (title_color, body_color) = message_colors(n, self.theme);
        for (paragraph, size, color) in [(&n.summary, 14, title_color), (&n.body, 13, body_color)] {
            if paragraph.is_empty() {
                continue;
            }
            let mut line = String::new();
            let mut used = 0;
            for grapheme in paragraph.graphemes(true) {
                let advance = if grapheme.is_ascii() { 9 } else { 15 };
                if used + advance > w - 36 && !line.is_empty() {
                    self.frame.scene.text(
                        Rect::new(18, y, w - 36, 24),
                        std::mem::take(&mut line),
                        size,
                        color,
                        Align::Left,
                    );
                    used = 0;
                    y += 23;
                }
                line.push_str(grapheme);
                used += advance;
            }
            self.frame
                .scene
                .text(Rect::new(18, y, w - 36, 24), line, size, color, Align::Left);
            y += 31;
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
