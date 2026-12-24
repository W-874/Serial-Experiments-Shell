//! Parse the clock once per output. Never infer timer cadence by searching
//! the format string: "%%S" is literal and "%_S" is a padded second.
use super::{Config, Resolved};
use chrono::{
    Datelike, Local, NaiveDateTime, TimeZone, Timelike, Weekday,
    format::{Fixed, Item, Numeric, StrftimeItems},
};
use std::sync::OnceLock;

impl Resolved {
    pub(super) fn set_clock(&mut self, fmt: &str) -> Result<(), String> {
        // Even a syntactically valid chrono directive can be parser-only.
        // Exercise the formatter with an offset before accepting the setting.
        let mut example = String::new();
        if fmt.is_empty()
            || fmt.len() > 128
            || chrono::DateTime::UNIX_EPOCH
                .format(fmt)
                .write_to(&mut example)
                .is_err()
            || example.chars().any(char::is_control)
        {
            return Err("modules.clock.format expects a valid time format such as %H:%M".into());
        }
        self.clock_seconds = StrftimeItems::new(fmt).any(|item| {
            matches!(
                item,
                Item::Numeric(
                    Numeric::Second | Numeric::Timestamp | Numeric::Nanosecond,
                    _
                ) | Item::Fixed(
                    Fixed::Nanosecond
                        | Fixed::Nanosecond3
                        | Fixed::Nanosecond6
                        | Fixed::Nanosecond9
                        | Fixed::Internal(_)
                        | Fixed::RFC2822
                        | Fixed::RFC3339
                )
            )
        });
        self.clock = Some(fmt.into());
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    English,
    Chinese,
    Default,
}

fn language() -> Language {
    static LANGUAGE: OnceLock<Language> = OnceLock::new();
    *LANGUAGE.get_or_init(|| {
        let locale = ["LC_ALL", "LC_TIME", "LANG"]
            .into_iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        match locale.split(['_', '-', '.', '@']).next() {
            Some("zh") => Language::Chinese,
            Some("en") => Language::English,
            _ => Language::Default,
        }
    })
}

fn clock_text(now: NaiveDateTime, fmt: &str, lang: Language) -> String {
    if fmt == "%H:%M" {
        return format!("{:02}:{:02}", now.hour(), now.minute());
    }
    let items = StrftimeItems::new(fmt).map(|item| {
        if lang != Language::Chinese {
            return item;
        }
        let day = now.weekday().num_days_from_monday() as usize;
        let label = match item {
            Item::Fixed(Fixed::ShortWeekdayName) => {
                ["周一", "周二", "周三", "周四", "周五", "周六", "周日"][day]
            }
            Item::Fixed(Fixed::LongWeekdayName) => [
                "星期一",
                "星期二",
                "星期三",
                "星期四",
                "星期五",
                "星期六",
                "星期日",
            ][day],
            Item::Fixed(Fixed::ShortMonthName | Fixed::LongMonthName) => [
                "一月",
                "二月",
                "三月",
                "四月",
                "五月",
                "六月",
                "七月",
                "八月",
                "九月",
                "十月",
                "十一月",
                "十二月",
            ][now.month0() as usize],
            Item::Fixed(Fixed::LowerAmPm | Fixed::UpperAmPm) => {
                if now.hour() < 12 {
                    "上午"
                } else {
                    "下午"
                }
            }
            _ => return item,
        };
        Item::Literal(label)
    });
    // NaiveDateTime by itself cannot print %z, %Z or %+, and would
    // interpret a local time as UTC for %s.
    let local = Local
        .from_local_datetime(&now)
        .earliest()
        .map(|t| t.fixed_offset())
        .unwrap_or_else(|| now.and_utc().fixed_offset());
    let mut result = String::new();
    if local
        .format_with_items(items)
        .write_to(&mut result)
        .is_err()
    {
        return now.format("%H:%M").to_string();
    }
    result
}

impl Config {
    pub(crate) fn clock_text(&self, now: NaiveDateTime) -> String {
        clock_text(now, self.clock_format(), language())
    }

    pub(crate) fn week_start(&self) -> Weekday {
        if self.resolved.sunday_first {
            Weekday::Sun
        } else {
            Weekday::Mon
        }
    }

    pub(crate) fn weekdays(&self) -> [&'static str; 7] {
        let mut labels = if language() == Language::English {
            ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
        } else {
            ["一", "二", "三", "四", "五", "六", "日"]
        };
        labels.rotate_left(self.week_start().num_days_from_monday() as usize);
        labels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_follow_directives_not_substrings() {
        for fmt in [
            "%S", "%-S", "%_S", "%0S", "%X", "%r", "%c", "%T", "%+", "%s", "%f", "%.f", "%3f",
            "%.6f",
        ] {
            let mut r = Resolved::default();
            r.set_clock(fmt).unwrap();
            assert!(r.clock_seconds, "{fmt}");
        }
        for fmt in ["%H:%M", "%%S", "%F %a", "%%T", "%I:%M %p", "%z", "%R"] {
            let mut r = Resolved::default();
            r.set_clock(fmt).unwrap();
            assert!(!r.clock_seconds, "{fmt}");
        }
        for fmt in ["", "%", "%#z", "%n", "%H%t%M"] {
            assert!(Resolved::default().set_clock(fmt).is_err(), "{fmt}");
        }
    }

    #[test]
    fn dates_and_weekdays_follow_local_time_across_midnight() {
        let now = "2026-12-31T23:59:59".parse::<NaiveDateTime>().unwrap();
        let fmt = "%F %a %I:%M:%S %p";
        assert_eq!(
            clock_text(now, fmt, Language::English),
            "2026-12-31 Thu 11:59:59 PM"
        );
        assert_eq!(
            clock_text(now + chrono::Duration::seconds(1), fmt, Language::Chinese),
            "2027-01-01 周五 12:00:00 上午"
        );
        assert_eq!(
            clock_text(now, "%%a %A %B %R", Language::Chinese),
            "%a 星期四 十二月 23:59"
        );
        assert!(clock_text(now, "%+", Language::English).starts_with("2026-12-31T23:59:59"));
    }

    #[test]
    fn output_can_override_first_weekday_and_cadence() {
        let cfg = Config::parse("version=2\nlayout.center=['clock']\noutputs.A.modules.calendar.weekStart='sunday'\noutputs.A.modules.clock.format='%T'").unwrap();
        let a = cfg.screen("A");
        assert_eq!(cfg.week_start(), Weekday::Mon);
        assert_eq!(a.week_start(), Weekday::Sun);
        assert_eq!(cfg.weekdays()[6], a.weekdays()[0]);
        assert!(a.resolved.clock_seconds && !cfg.resolved.clock_seconds);
        assert!(Config::parse("modules.calendar.weekStart='never'").is_err());
    }
}
