use super::{Action, Panel, Shell, View};
use crate::{
    backend::{Command, Provider, State, Track},
    config::Module::*,
    layout::Rect,
    render::{Align, Icon},
};
use chrono::{Datelike, Months, NaiveDate};

fn display_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl Shell {
    pub(crate) fn update_clock(&mut self, now: chrono::NaiveDateTime) {
        // Follow a month rollover only when viewing the current month.
        // Standalone calendars can also wake after weeks without a bar timer.
        if now.date() != self.now.date()
            && let Some(panel) = &mut self.panel
            && Some(panel.month) == self.now.date().with_day(1)
        {
            panel.month = now.date().with_day(1).unwrap();
        }
        self.now = now;
    }
}

impl View<'_> {
    pub(super) fn hub(&mut self, shell: &Shell, p: &Panel, width: i32) -> i32 {
        let s = shell.state();
        // Direct CLI panels share the same sections without inheriting the
        // other hub modules, their controls, or their subscriptions.
        let hub = p.root == Clock;
        let cfg = shell.cfg.screen(&p.output);
        let media = s
            .media
            .track
            .as_ref()
            .filter(|_| (hub || p.root == Media) && cfg.local(Media) && s.ready(Media));
        let notifications = hub
            && cfg.local(Notifications)
            && shell.available(Notifications)
            && s.ready(Notifications);
        let calendar =
            (hub || p.root == Calendar) && cfg.local(Calendar) || hub && cfg.clock_calendar();
        let left = media.is_some() || notifications;
        let split = left && calendar && width >= 720;
        let w = width.min(360);
        if split {
            self.frame.scene.w = 720;
        }
        let mut h = 0;
        if let Some(track) = media {
            self.player(s, track, w);
            h = 110;
        }
        if notifications {
            h = self.notifications(shell, p, w, media.is_some());
        }
        if calendar {
            let (x, y) = if split { (360, 0) } else { (0, h) };
            if split {
                self.frame
                    .scene
                    .fill(Rect::new(359, 18, 1, 264), self.theme.border);
            } else if left {
                self.frame
                    .scene
                    .fill(Rect::new(18, h, w - 36, 1), self.theme.border);
            }
            self.calendar(cfg, p.month, shell.now.date(), x, y, w);
            h = h.max(y + 300);
        }
        if h == 0 {
            let message = if cfg.local(Media) {
                s.media_status()
            } else {
                "暂无内容"
            };
            self.message(30, message);
            return 60;
        }
        h
    }

    fn player(&mut self, state: &State, track: &Track, w: i32) {
        let t = self.theme;
        let media = &state.media;
        let cover = if w >= 320 { 72 } else { 0 };
        let start = if cover > 0 { 106 } else { 18 };
        if cover > 0 {
            let art = state.artwork.clone();
            if t.media_cover.is_some() || art.is_some() {
                self.frame.scene.cover(Rect::new(18, 19, 72, 72), art);
            } else {
                self.frame.scene.icon(54, 55, Icon::Album, 50, t.accent);
            }
        }
        let first = w - 114;
        let mut artist = track.artist.clone();
        let mut title_focus = false;
        let mut auto_focus = false;
        if !media.player.is_empty() || !media.album.is_empty() || media.players > 1 || media.pinned
        {
            let m = media;
            artist = [track.artist.as_str(), m.album.as_str()]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            if artist.is_empty() {
                artist.clone_from(&m.player);
            }
            let selection = m.players > 1;
            let action = if selection {
                Action::Device(Command::CyclePlayer)
            } else {
                Action::Hint
            };
            let detail = if selection { "切换播放器 · " } else { "" };
            let mut hint = format!("{detail}{} · {} · {}", m.player, track.name, artist);
            if track.duration > 0 {
                hint.push_str(&format!(" · {}", display_time(track.duration)));
            }
            let width = (first - start - 14).max(1);
            title_focus = self.target(
                Rect::new(start - 4, 13, width, if m.pinned { 29 } else { 53 }),
                action,
                hint,
            );
            if m.pinned {
                auto_focus = self.target(
                    Rect::new(start - 4, 42, width, 24),
                    Action::Device(Command::AutoPlayer),
                    "恢复自动选择播放器",
                );
                artist = "恢复自动选择".into();
            }
            let feedback = state.health(Provider::Media).feedback;
            if feedback.failed() && !m.pinned {
                artist = feedback.label().to_owned();
            }
        }
        self.frame.scene.text(
            Rect::new(start, 17, first - start - 18, 28),
            if media.pinned && state.health(Provider::Media).feedback.failed() {
                state.health(Provider::Media).feedback.label()
            } else {
                &track.name
            },
            17,
            self.color(title_focus, t.foreground),
            Align::Left,
        );
        self.frame.scene.text(
            Rect::new(start, 42, first - start - 18, 24),
            &artist,
            13,
            if media.pinned {
                self.color(auto_focus, t.accent)
            } else {
                self.color(title_focus, t.secondary)
            },
            Align::Left,
        );
        for (i, (icon, cmd, hint)) in [
            (Icon::Prev, Command::Skip(-1), "上一首"),
            if track.playing {
                (Icon::Pause, Command::PlayPause, "暂停")
            } else {
                (Icon::Play, Command::PlayPause, "播放")
            },
            (Icon::Next, Command::Skip(1), "下一首"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = first + 39 * i as i32;
            let enabled = !state.read_only
                && match i {
                    0 => media.can_previous,
                    1 => media.can_toggle,
                    _ => media.can_next,
                };
            let focus =
                enabled && self.target(Rect::new(x - 18, 21, 36, 36), Action::Device(cmd), hint);
            let fg = self.color(
                focus,
                if !enabled {
                    t.disabled
                } else if i == 1 {
                    t.accent
                } else {
                    t.foreground
                },
            );
            self.frame.scene.icon(x, 39, icon, 13, fg);
        }
        let bar = Rect::new(start, 78, (w - start - 74).max(1), 3);
        let position = if media.has_position() {
            display_time(track.position)
        } else {
            "--:--".to_owned()
        };
        let focus = if media.can_seek && !state.read_only {
            let label = format!("播放进度 · {position} / {}", display_time(track.duration));
            let focus = self.target(Rect::new(start, 67, bar.w, 24), Action::Seek, label);
            self.frame.targets.last_mut().unwrap().track = Some(bar);
            focus
        } else {
            false
        };
        let fg = self.color(focus, t.accent);
        self.frame
            .scene
            .fill(bar, if focus { t.secondary } else { t.track });
        let fill = if track.duration == 0 {
            0
        } else {
            (bar.w as f64 * track.position as f64 / track.duration as f64).round() as i32
        };
        self.frame
            .scene
            .fill(Rect::new(bar.x, bar.y, fill.min(bar.w), bar.h), fg);
        self.frame.scene.text(
            Rect::new(w - 70, 68, 50, 22),
            position,
            12,
            t.secondary,
            Align::Right,
        );
    }

    pub(super) fn notifications(&mut self, shell: &Shell, p: &Panel, w: i32, media: bool) -> i32 {
        let s = shell.state();
        let t = self.theme;
        let y = if media { 138 } else { 28 };
        if media {
            self.frame
                .scene
                .fill(Rect::new(18, 111, w - 38, 1), t.border);
        }
        self.frame.scene.icon(
            27,
            y,
            if s.notices.quiet {
                Icon::BellOff
            } else {
                Icon::Bell
            },
            14,
            t.accent,
        );
        self.frame.scene.text(
            Rect::new(46, y - 12, 70, 24),
            s.notices.items.len().to_string(),
            14,
            t.accent,
            Align::Left,
        );
        for (x, icon, cmd, hint) in [
            (w - 69, Icon::Moon, Command::Quiet, "勿扰"),
            (w - 30, Icon::Delete, Command::Clear, "清空通知"),
        ] {
            let focus = self.target(Rect::new(x - 17, y - 17, 34, 34), Action::Device(cmd), hint);
            let fg = self.color(
                focus,
                if s.notices.quiet && cmd == Command::Quiet {
                    t.accent
                } else {
                    t.secondary
                },
            );
            self.frame.scene.icon(x, y, icon, 14, fg);
        }
        if !media && s.notices.items.is_empty() {
            self.message(y + 54, "暂无通知");
        }
        self.cards(shell, p, w, if media { 156 } else { y + 23 }, media)
    }

    fn calendar(
        &mut self,
        cfg: &crate::config::Config,
        month: NaiveDate,
        today: NaiveDate,
        x: i32,
        y: i32,
        w: i32,
    ) {
        let t = self.theme;
        let header = self.target(
            Rect::new(x + 10, y + 8, w - 110, 36),
            Action::Today,
            "回到今天",
        );
        let fg = self.color(header, t.foreground);
        self.frame.scene.text(
            Rect::new(x + 20, y + 10, w - 106, 32),
            month.format("%Y / %m").to_string(),
            17,
            fg,
            Align::Left,
        );
        for (cx, icon, delta, hint) in [
            (x + w - 66, Icon::Left, -1, "上月"),
            (x + w - 25, Icon::Right, 1, "下月"),
        ] {
            let focus = self.target(
                Rect::new(cx - 17, y + 9, 34, 34),
                Action::Month(delta),
                hint,
            );
            let fg = self.color(focus, t.secondary);
            self.frame.scene.icon(cx, y + 26, icon, 11, fg);
        }
        let center = |i: i32| x + 16 + (w - 31) * (2 * i + 1) / 14;
        for (i, day) in cfg.weekdays().into_iter().enumerate() {
            self.frame.scene.text(
                Rect::new(center(i as i32) - 12, y + 56, 24, 26),
                day,
                14,
                t.secondary,
                Align::Center,
            );
        }
        let leading = month.weekday().days_since(cfg.week_start()) as i32;
        let days = (month + Months::new(1) - month).num_days() as i32;
        let step = if leading + days > 35 { 33 } else { 40 };
        for n in 0..days {
            let cell = n + leading;
            let cx = center(cell % 7);
            let cy = y + 109 + step * (cell / 7);
            let current = month.year() == today.year()
                && month.month() == today.month()
                && n + 1 == today.day() as i32;
            if current {
                let side = 34.min((w - 31) / 7).min(step - 2);
                self.frame.scene.fill(
                    Rect::new(cx - side / 2, cy - side / 2, side, side),
                    t.accent,
                );
            }
            let color = if current {
                t.on_accent
            } else if (cell + cfg.week_start().num_days_from_monday() as i32) % 7 >= 5 {
                t.secondary
            } else {
                t.foreground
            };
            self.frame.scene.text(
                Rect::new(cx - 12, cy - 12, 24, 24),
                (n + 1).to_string(),
                14,
                color,
                Align::Center,
            );
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use crate::{backend::Mock, config::Config};
    use std::time::Instant;

    #[test]
    fn rollover_follows_today_but_preserves_browsing() {
        let cfg = Config::parse("version=2\nlayout.center=['clock']").unwrap();
        let mut shell = Shell::new(cfg, Mock::default(), crate::preview::time());
        assert!(shell.open("A", Clock, false));
        shell.update_clock("2027-01-01T00:00:00".parse().unwrap());
        let month = |s: &Shell| s.panel.as_ref().unwrap().month;
        assert_eq!(month(&shell), NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        shell.activate("A", Action::Month(-1), None, Instant::now());
        shell.update_clock("2027-02-01T00:00:00".parse().unwrap());
        assert_eq!(month(&shell), NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
    }
}
