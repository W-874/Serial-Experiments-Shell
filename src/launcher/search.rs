use super::Entry;
use std::cmp::Reverse;

pub(super) struct Terms {
    pub name: String,
    original: String,
    aliases: Vec<String>,
    description: String,
}

fn fold(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if ('\u{ff01}'..='\u{ff5e}').contains(&c) {
                char::from_u32(c as u32 - 0xfee0).unwrap_or(c)
            } else {
                c
            }
        })
        .flat_map(char::to_lowercase)
        .collect()
}

impl Terms {
    pub fn new(name: &str, original: &str, other: &[String], description: &str, id: &str) -> Self {
        let name = fold(name);
        let mut original = fold(original);
        if original == name {
            original.clear();
        }
        let mut aliases = vec![fold(id.trim_end_matches(".desktop"))];
        for word in other {
            if word.is_empty() {
                continue;
            }
            let alias = fold(&word.chars().take(128).collect::<String>());
            if !aliases.contains(&alias) {
                aliases.push(alias);
            }
        }
        Self {
            name,
            original,
            aliases,
            description: fold(description),
        }
    }

    fn relevance(&self, word: &str) -> Option<i32> {
        let mut best = score(&self.name, word).max(score(&self.original, word));
        if best == Some(1000) {
            return best;
        }
        for alias in &self.aliases {
            best = best.max(score(alias, word).map(|s| s - 210));
        }
        if self.description.contains(word) {
            best = best.max(Some(150));
        }
        best
    }
}

// Match Unicode scalars, never byte positions on display strings. A compact
// ordered subsequence or initials beat a match with many skipped characters.
fn score(text: &str, word: &str) -> Option<i32> {
    if text == word {
        return Some(1000);
    }
    if text.starts_with(word) {
        return Some(880);
    }
    if let Some((left, _)) = text.split_once(word) {
        return Some(if left.ends_with(|c: char| !c.is_alphanumeric()) {
            810
        } else {
            740
        });
    }
    let mut input = word.chars();
    let mut want = input.next()?;
    let mut boundary = true;
    let mut bonus = 0;
    let mut skipped = 0;
    for c in text.chars() {
        if c == want {
            if boundary {
                bonus += 30;
            }
            let Some(next) = input.next() else {
                return Some(520 + bonus.min(150) - skipped.min(150));
            };
            want = next;
        } else {
            skipped += 1;
        }
        boundary = !c.is_alphanumeric();
    }
    None
}

pub(super) fn rank(entries: &[Entry], query: &str) -> Vec<usize> {
    let query = query.trim();
    if query.is_empty() {
        return (0..entries.len()).collect();
    }
    if query.chars().count() > 256 {
        return Vec::new();
    }
    let query = fold(query);
    let words: Vec<_> = query.split_whitespace().take(17).collect();
    if words.len() > 16 {
        return Vec::new();
    }
    let mut matches = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let t = &entry.terms;
        if let Some(score) = words.iter().map(|w| t.relevance(w)).sum::<Option<i32>>() {
            let exact = t.name == query || t.original == query;
            matches.push((Reverse((exact, score)), index));
        }
    }
    // Input order already accounts for frequency, recency, name, then ID.
    matches.sort_unstable();
    matches.into_iter().map(|(_, index)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_and_default_names_keywords_initials_and_chinese_subsequences() {
        let terms = Terms::new(
            "视频编辑器",
            "Video Studio",
            &["影片".into()],
            "剪辑软件",
            "org.Example.desktop",
        );
        for q in [
            "编辑",
            "视器",
            "studio",
            "vs",
            "影片",
            "剪辑",
            "org.example",
        ] {
            assert!(terms.relevance(q).is_some(), "{q}");
        }
        assert_eq!(fold("ＶｉＤＥＯ"), "video");
        assert!(terms.relevance("器视").is_none());
        assert!(score("code", "code") > score("code tools", "code"));
        assert!(score("video studio", "vs") > score("videos", "vs"));
    }
}
