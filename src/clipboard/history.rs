use super::{Artwork, Item, MIB, Settings, ShortNumberFilter, Snapshot, Status};
use crate::{backend::label, image};
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use zeroize::Zeroizing;

pub(super) const MARKER: &str = "application/x-ses-clipboard-source";
pub(super) type Bytes = Arc<Zeroizing<Vec<u8>>>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Format {
    Text,
    Png,
    Jpeg,
}

impl Format {
    pub fn types(self) -> &'static [&'static str] {
        match self {
            Self::Text => &["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"],
            Self::Png => &["image/png"],
            Self::Jpeg => &["image/jpeg"],
        }
    }

    pub fn limit(self, settings: &Settings) -> usize {
        settings
            .max_bytes
            .min(if self == Self::Text { MIB } else { 8 * MIB })
    }
}

/// Collect MIME metadata only. Never request a payload before the complete
/// offer, including any password-manager hint, has arrived.
#[derive(Default)]
pub(super) struct Formats {
    best: Option<(u8, Format, String)>,
    count: usize,
    blocked: bool,
}

impl Formats {
    pub fn add(&mut self, name: String) {
        if self.blocked || self.count >= 64 || name.len() > 256 {
            self.blocked = true;
            return;
        }
        self.count += 1;
        let lower = name.to_ascii_lowercase().replace([' ', '\t'], "");
        if lower.split(';').next() == Some(MARKER)
            || [
                "password",
                "sensitive",
                "secret",
                "keepass",
                "bitwarden",
                "credential",
                "passphrase",
                "kwallet",
                "concealed",
                "lastpass",
                "protonpass",
            ]
            .iter()
            .any(|tag| lower.contains(tag))
        {
            self.blocked = true;
            return;
        }
        let (rank, format) = match lower.as_str() {
            "image/png" => (5, Format::Png),
            "image/jpeg" => (4, Format::Jpeg),
            "text/plain;charset=utf-8" | "text/plain;charset=utf8" => (3, Format::Text),
            "utf8_string" => (2, Format::Text),
            "text/plain" | "text" | "string" => (1, Format::Text),
            _ => return,
        };
        if self.best.as_ref().is_none_or(|(old, _, _)| *old < rank) {
            self.best = Some((rank, format, name));
        }
    }

    pub fn take(self) -> Option<(Format, String)> {
        if self.blocked {
            return None;
        }
        self.best.map(|(_, format, name)| (format, name))
    }
}

fn sensitive_number(text: &str, numbers: ShortNumberFilter) -> bool {
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    if (13..=19).contains(&digits) {
        return true;
    }
    // A complete, valid YYYY-MM-DD date is distinguishable from
    // an 8-digit code. Leave compact 8-digit forms protected.
    if digits == 8
        && text.len() == 10
        && text.as_bytes()[4] == b'-'
        && text.as_bytes()[7] == b'-'
        && chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
    {
        return false;
    }
    match numbers {
        ShortNumberFilter::Strict => (4..=8).contains(&digits),
        ShortNumberFilter::Otp => matches!(digits, 6 | 8),
        ShortNumberFilter::Off => false,
    }
}

// Deliberately conservative, local heuristics. No entropy estimate or list
// of patterns can certify arbitrary unmarked text as safe.
fn sensitive(value: &str, numbers: ShortNumberFilter) -> bool {
    let text = value.trim();
    if text.len() <= 32
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b' ' | b'-'))
    {
        return sensitive_number(text, numbers);
    }
    let lower = Zeroizing::new(text.to_ascii_lowercase());
    if [
        "private key-----",
        "otpauth://",
        "bearer ",
        "authorization:",
        "set-cookie:",
        "password=",
        "passwd=",
        "token=",
        "secret=",
        "api_key=",
        "api-key=",
        "密码：",
        "验证码",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        return true;
    }
    if lower.bytes().any(|c| c.is_ascii_digit())
        && [
            "otp ",
            "otp:",
            "otp=",
            "verification code",
            "one-time code",
            "动态码",
            "一次性密码",
        ]
        .iter()
        .any(|hint| lower.contains(hint))
    {
        return true;
    }
    if lower.lines().any(|line| {
        line.split_once(['=', ':']).is_some_and(|(key, _)| {
            let key = key.trim_end_matches([' ', '\t', '"', '\'']);
            [
                "password",
                "passphrase",
                "passwd",
                "secret",
                "token",
                "api_key",
                "api-key",
                "apikey",
            ]
            .iter()
            .any(|suffix| key.ends_with(suffix))
        })
    }) {
        return true;
    }
    if lower.split_ascii_whitespace().any(|s| {
        [
            "ghp_",
            "github_pat_",
            "glpat-",
            "sk-",
            "xoxb-",
            "xoxp-",
            "akia",
        ]
        .iter()
        .any(|prefix| s.starts_with(prefix) && s.len() >= 16)
            || s.starts_with("eyj") && s.matches('.').count() == 2
            || s.split_once("://").is_some_and(|(_, rest)| {
                rest.split('/')
                    .next()
                    .is_some_and(|host| host.contains('@') && host.contains(':'))
            })
    }) {
        return true;
    }
    if (12..=256).contains(&text.len())
        && text.is_ascii()
        && !text.contains(char::is_whitespace)
        && !text.contains("://")
        && !text.starts_with('/')
    {
        return text.bytes().any(|c| c.is_ascii_lowercase())
            && text.bytes().any(|c| c.is_ascii_uppercase())
            && text.bytes().any(|c| c.is_ascii_digit())
            && (text.len() >= 20 || text.bytes().any(|c| c.is_ascii_punctuation()));
    }
    false
}

fn preview(format: Format, bytes: &[u8], settings: &Settings) -> Option<Item> {
    let (title, search, thumbnail) = if format == Format::Text {
        let text = std::str::from_utf8(bytes).ok()?;
        if text.contains('\0')
            || text.trim().is_empty()
            || settings.filter_sensitive && sensitive(text, settings.short_number_filter)
        {
            return None;
        }
        let title = Zeroizing::new(
            text.trim()
                .chars()
                .take(100)
                .map(|c| if c.is_whitespace() { ' ' } else { c })
                .collect::<String>(),
        );
        let title = label(&title);
        if title.is_empty() {
            return None;
        }
        let search = text
            .chars()
            .take(4096)
            .flat_map(char::to_lowercase)
            .collect();
        (title, search, None)
    } else {
        let name = match format {
            Format::Png if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => "PNG",
            Format::Jpeg if bytes.starts_with(&[0xff, 0xd8, 0xff]) => "JPEG",
            _ => return None,
        };
        let pixels = image::decode(bytes, 4096, 8_388_608)?;
        let title = format!("{name} · {} × {}", pixels.width(), pixels.height());
        let search = format!("图片 image {}", title.to_lowercase());
        let thumbnail = Artwork::private(image::private_thumbnail(pixels, 64)?);
        (title, search, Some(thumbnail))
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Some(Item {
        id: NEXT.fetch_add(1, Ordering::Relaxed),
        label: title,
        thumbnail,
        search: Arc::new(Zeroizing::new(search)),
    })
}

struct Record {
    item: Item,
    format: Format,
    bytes: Bytes,
    cost: usize,
}

pub(super) struct History {
    settings: Settings,
    entries: VecDeque<Record>,
    used: usize,
}

impl History {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            entries: VecDeque::new(),
            used: 0,
        }
    }

    pub fn configure(&mut self, settings: Settings) {
        if self.settings.filter_sensitive != settings.filter_sensitive
            || self.settings.short_number_filter != settings.short_number_filter
        {
            self.clear();
        }
        self.settings = settings;
        self.trim();
    }
    pub fn limit(&self, format: Format) -> usize {
        format.limit(&self.settings)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            status: Status::Ready,
            items: self.entries.iter().map(|r| r.item.clone()).collect(),
        }
    }

    pub fn payload(&self, id: u64) -> Option<(Format, Bytes)> {
        let record = self.entries.iter().find(|r| r.item.id == id)?;
        Some((record.format, record.bytes.clone()))
    }

    pub fn promote(&mut self, id: u64) -> bool {
        let Some(index) = self.entries.iter().position(|r| r.item.id == id) else {
            return false;
        };
        if index == 0 {
            return false;
        }
        let record = self.entries.remove(index).unwrap();
        self.entries.push_front(record);
        true
    }

    pub fn insert(&mut self, format: Format, mut bytes: Zeroizing<Vec<u8>>) -> bool {
        if bytes.is_empty() || bytes.len() > self.limit(format) {
            return false;
        }
        if let Some(record) = self
            .entries
            .iter()
            .find(|r| r.format == format && r.bytes.as_slice() == bytes.as_slice())
        {
            return self.promote(record.item.id);
        }
        let Some(item) = preview(format, &bytes, &self.settings) else {
            return false;
        };
        // As on transfer growth, erase the old allocation when trimming.
        if bytes.capacity() > bytes.len() {
            bytes = Zeroizing::new(bytes.to_vec());
        }
        let cost = bytes.capacity()
            + item.label.capacity()
            + item.search.capacity()
            + item
                .thumbnail
                .as_ref()
                .map_or(0, |thumb| thumb.0.data().len());
        if cost > self.settings.max_bytes {
            return false;
        }
        self.used += cost;
        self.entries.push_front(Record {
            item,
            format,
            bytes: Arc::new(bytes),
            cost,
        });
        self.trim();
        true
    }
    fn trim(&mut self) {
        while self.entries.len() > self.settings.history_limit
            || self.used > self.settings.max_bytes
        {
            self.used -= self.entries.pop_back().unwrap().cost;
        }
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let Some(index) = self.entries.iter().position(|r| r.item.id == id) else {
            return false;
        };
        self.used -= self.entries.remove(index).unwrap().cost;
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.used = 0;
    }
}
