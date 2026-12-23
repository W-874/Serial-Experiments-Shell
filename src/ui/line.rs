//! Single-line, bounded UTF-8 editor. All persistent offsets are byte indices
//! at grapheme boundaries. No authentication text enters this component.
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroizing;
const LIMIT: usize = 512;

#[derive(Default)]
pub(super) struct Line {
    pub query: Zeroizing<String>,
    pub preedit: Zeroizing<String>,
    pub caret: Option<usize>,
    pub cursor: usize,
    pub anchor: usize,
}

impl Line {
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
    fn boundary(&self, i: usize) -> bool {
        i == self.query.len() || self.query.grapheme_indices(true).any(|(pos, _)| pos == i)
    }
    pub fn position(&mut self, at: usize, extend: bool) {
        self.cursor = at;
        if !extend {
            self.anchor = at
        }
    }
    pub fn word(&mut self, at: usize) {
        if let Some((i, s)) = self
            .query
            .split_word_bound_indices()
            .find(|(i, s)| at < i + s.len() || (at == self.query.len() && at == i + s.len()))
        {
            self.anchor = i;
            self.cursor = i + s.len();
        }
    }
    pub fn step(&self, right: bool, word: bool) -> usize {
        let pos = self.cursor;
        if right {
            let tail = &self.query[pos..];
            if word {
                pos + tail
                    .unicode_word_indices()
                    .next()
                    .map_or(tail.len(), |(i, s)| i + s.len())
            } else {
                pos + tail.graphemes(true).next().map_or(0, str::len)
            }
        } else {
            let prefix = &self.query[..pos];
            if word {
                prefix
                    .unicode_word_indices()
                    .next_back()
                    .map_or(0, |(i, _)| i)
            } else {
                prefix
                    .grapheme_indices(true)
                    .next_back()
                    .map_or(0, |(i, _)| i)
            }
        }
    }
    pub fn change(&mut self, text: &str, preedit: &str, before: usize, after: usize) -> bool {
        let range = self.selection();
        let Some(start) = range.start.checked_sub(before) else {
            return false;
        };
        let end = range.end.saturating_add(after);
        if !self.boundary(start) || !self.boundary(end) {
            return false;
        }
        self.caret = None;
        self.preedit = Zeroizing::new(String::with_capacity(LIMIT));
        for g in preedit.graphemes(true) {
            if self.preedit.len() + g.len() > LIMIT {
                break;
            }
            if !g.chars().any(char::is_control) {
                self.preedit.push_str(g);
            }
        }
        if text.is_empty() && before == 0 && after == 0 {
            return false;
        }
        let mut next = Zeroizing::new(String::with_capacity(LIMIT));
        next.push_str(&self.query[..start]);
        let tail = &self.query[end..];
        for g in text.graphemes(true) {
            if g.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            }) {
                continue;
            }
            if next.len() + g.len() + tail.len() > LIMIT {
                break;
            }
            next.push_str(g);
        }
        let pos = next.len();
        if !text.is_empty() && pos == start {
            return false;
        }
        next.push_str(tail);
        self.query = next;
        // Inserting a joiner or removing a separator can fuse two clusters.
        let pos = self
            .query
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|i| *i >= pos)
            .unwrap_or(self.query.len());
        self.position(pos, false);
        true
    }
    pub fn erase(&mut self, right: bool, word: bool) -> bool {
        let range = self.selection();
        let (a, b) = if range.is_empty() {
            let other = self.step(right, word);
            (other.min(self.cursor), other.max(self.cursor))
        } else {
            (range.start, range.end)
        };
        self.anchor = a;
        self.cursor = a;
        self.change("", "", 0, b - a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_clusters_and_replace_selected_word() {
        let mut l = Line::default();
        l.change("中e\u{301}👩‍💻 hello world", "", 0, 0);
        l.position(l.step(false, true), true);
        assert_eq!(&l.query[l.selection()], "world");
        l.change("中文", "", 0, 0);
        assert!(l.query.ends_with("hello 中文"));
        l.word(l.query.find("hello").unwrap());
        l.erase(false, false);
        l.position("中".len(), false);
        assert!(!l.change("", "", 0, 1));
        l.erase(true, false);
        assert_eq!(&l.query[l.cursor..].graphemes(true).next().unwrap(), &"👩‍💻");
        l.erase(true, false);
        assert_eq!(l.query.as_str(), "中  中文");
        l.change("", "拼音", 0, 0);
        l.change("好", "", 0, 0);
        assert_eq!(l.query.as_str(), "中好  中文");
    }
    #[test]
    fn long_paste_and_deletes_never_split_utf8() {
        let mut l = Line::default();
        l.change(&"👨‍👧‍👦".repeat(100), "", 0, 0);
        assert!(l.cursor <= LIMIT);
        assert!(l.query.graphemes(true).all(|g| g == "👨‍👧‍👦"));
        while l.erase(false, false) {}
        assert_eq!(l.cursor, 0);
    }
}
