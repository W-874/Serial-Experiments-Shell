//! Presentation and input. There is deliberately no authentication provider here.
#![forbid(unsafe_code)]
pub mod background;
pub use ses::config::{self, Config};
use ses::{
    config::{Theme, authentication::Authentication},
    layout::Rect,
    render::{Align, Scene},
};
use unicode_segmentation::UnicodeSegmentation;
use zeroize::{Zeroize, Zeroizing};
pub type Secret = Zeroizing<String>;
pub const LIMIT: usize = 480;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Reveal,
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Submit,
    Escape,
    Sessions,
    Next,
    Previous,
}
#[derive(Default)]
pub struct Field {
    value: Secret,
    cursor: usize,
    pub shown: bool,
}
impl Field {
    pub fn insert(&mut self, s: &str) {
        if s.is_empty() || s.chars().any(char::is_control) || s.len() + self.value.len() > LIMIT {
            return;
        }
        if self.value.capacity() < LIMIT {
            self.value.reserve_exact(LIMIT)
        }
        self.shown = true;
        self.value.insert_str(self.cursor, s);
        self.cursor += s.len();
    }
    fn prev(&self) -> usize {
        self.value[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |p| p.0)
    }
    fn next(&self) -> usize {
        self.cursor
            + self.value[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }
    pub fn edit(&mut self, k: Key) {
        self.shown = true;
        match k {
            Key::Escape => self.clear(),
            Key::Left => self.cursor = self.prev(),
            Key::Right => self.cursor = self.next(),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.value.len(),
            Key::Delete | Key::Backspace => {
                let (a, b) = if k == Key::Delete {
                    (self.cursor, self.next())
                } else {
                    (self.prev(), self.cursor)
                };
                // Wipe the previous allocation, including the removed tail.
                let mut clean = Zeroizing::new(String::with_capacity(LIMIT));
                clean.push_str(&self.value[..a]);
                clean.push_str(&self.value[b..]);
                self.value = clean;
                self.cursor = a;
            }
            _ => {}
        }
    }
    pub fn clear(&mut self) {
        self.value.zeroize();
        self.cursor = 0;
        self.shown = false
    }
    pub fn take(&mut self) -> Secret {
        self.cursor = 0;
        std::mem::take(&mut self.value)
    }
    pub fn empty(&self) -> bool {
        self.value.is_empty()
    }
    fn line(&self, hidden: bool, width: i32) -> String {
        let limit = ((width - 32) / 12).max(2) as usize;
        let mut text = String::new();
        let before = self.value[..self.cursor].graphemes(true);
        let from = before.clone().count().saturating_sub(limit - 1);
        let mut room = limit;
        for g in before.skip(from) {
            text.push_str(if hidden { "•" } else { g });
            room -= 1;
        }
        text.push('│');
        for g in self.value[self.cursor..].graphemes(true).take(room) {
            text.push_str(if hidden { "•" } else { g })
        }
        text
    }
}
#[derive(Default)]
pub struct View {
    pub field: Field,
    pub prompt: String,
    pub status: String,
    pub error: bool,
    pub visible: bool,
    pub busy: bool,
    pub caps: bool,
}
impl View {
    pub fn reset(&mut self) {
        let caps = self.caps;
        *self = Self {
            caps,
            ..Self::default()
        }
    }
    pub fn failure(&mut self, msg: &str) {
        self.reset();
        self.status = msg.into();
        self.error = true;
        self.field.shown = true;
    }
}
pub struct Layout {
    pub clock: Rect,
    pub input: Rect,
    pub size: u8,
}
impl Layout {
    pub fn new(w: i32, h: i32, c: &Authentication) -> Self {
        let size = i32::from(c.clock.size).min(w / 4).min(h / 4).clamp(12, 180);
        let width = i32::from(c.input.width).min(w - 24).max(1);
        let height = i32::from(c.input.height).min(h / 5).max(1);
        let cy = (h / 2).min(h - height - 84 - size / 2).max(size / 2);
        Self {
            clock: Rect::new(0, cy - size * 2 / 3, w, size * 4 / 3),
            input: Rect::new(
                (w - width) / 2,
                cy + size * 2 / 3 + if c.clock.show_date { 42 } else { 20 },
                width,
                height,
            ),
            size: size as u8,
        }
    }
}
impl View {
    pub fn scene(
        &self,
        config: &Config,
        w: i32,
        h: i32,
        active: bool,
        time: &str,
        date: &str,
    ) -> Scene {
        let c = &config.resolved.authentication;
        let t = &config.theme;
        let l = Layout::new(w, h, c);
        let mut s = Scene::new(w, h, t.background);
        s.text(l.clock, time, l.size, t.foreground, Align::Center);
        let r = l.input;
        if c.clock.show_date {
            s.text(
                Rect::new(0, r.y - 38, w, 24),
                date,
                16,
                t.secondary,
                Align::Center,
            )
        }
        if !active || !(self.field.shown || c.input.always_visible || self.error || self.busy) {
            return s;
        }
        s.mark_private();
        s.fill(r, if self.busy { t.border } else { t.accent });
        s.fill(Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2), t.surface);
        let empty = self.field.empty();
        let text = if self.busy {
            "…".into()
        } else if empty {
            self.prompt.clone()
        } else {
            self.field.line(!self.visible, r.w)
        };
        s.text(
            Rect::new(r.x + 10, r.y, r.w - 20, r.h),
            text,
            16,
            if empty { t.secondary } else { t.foreground },
            Align::Center,
        );
        let mut hint = self.status.clone();
        if self.caps {
            hint.insert_str(0, "Caps Lock   ")
        }
        if !empty && !self.prompt.is_empty() && hint.is_empty() {
            hint = self.prompt.clone()
        }
        let width = (w - 24).min(484);
        let n = (width / 14).max(1) as usize;
        for (i, part) in hint
            .graphemes(true)
            .take(3 * n)
            .collect::<Vec<_>>()
            .chunks(n)
            .enumerate()
        {
            s.text(
                Rect::new((w - width) / 2, r.y + r.h + 8 + 21 * i as i32, width, 21),
                part.concat(),
                14,
                if self.error { t.danger } else { t.secondary },
                Align::Center,
            );
        }
        s
    }
}
pub fn renderer(t: &Theme) -> Option<ses::render::Renderer> {
    let mut t = t.clone();
    t.media_cover = None;
    ses::render::Renderer::new(&t, false).ok().or_else(|| {
        ses::render::Renderer::embedded(include_bytes!("../fonts/JetBrainsMono-Regular.ttf"))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_key_unicode_and_clear() {
        let mut f = Field::default();
        f.insert("a");
        assert!(f.shown);
        f.insert("e\u{301}");
        f.edit(Key::Left);
        f.insert("中");
        assert_eq!(f.line(true, 320), "••│•");
        f.edit(Key::Delete);
        assert!(f.take().as_str() == "a中");
        f.insert(&"x".repeat(LIMIT));
        f.insert("z");
        assert_eq!(f.value.len(), LIMIT);
        f.edit(Key::Escape);
        assert!(f.empty() && !f.shown);
    }
    #[test]
    fn layout_stays_centered() {
        for (w, h) in [
            (1024, 768),
            (1280, 800),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
            (768, 1366),
            (512, 384),
        ] {
            let l = Layout::new(w, h, &Authentication::default());
            assert_eq!(l.input.x * 2 + l.input.w, w);
            assert!(l.input.y > l.clock.y + l.clock.h && l.input.y + l.input.h < h);
        }
    }
}

mod conversation;
mod desktop;
pub use conversation::*;
pub use desktop::{Mode, run};
