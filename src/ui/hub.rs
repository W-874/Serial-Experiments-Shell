use super::{Action, Page, Panel, Shell, View};
use crate::{
    backend::{Command, Provider, State, Status, Track},
    config::Module::*,
    layout::Rect,
    render::{Align, Icon},
};
use chrono::{Datelike, Months, NaiveDate};

fn display_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl View<'_> {
    pub(super) fn hub(&mut self, shell: &Shell, p: &Panel, width: i32) -> i32 {
        let s = shell.state();
        // Direct CLI panels share the same sections without inheriting the
        // other hub modules, their controls, or their subscriptions.
        let hub = p.root == Clock;
        let media = s
            .media
            .track
            .as_ref()
            .filter(|_| (hub || p.root == Media) && shell.cfg.enabled(Media) && s.ready(Media));
        let notifications = hub && shell.available(Notifications) && s.ready(Notifications);
        let calendar = (hub || p.root == Calendar) && shell.cfg.enabled(Calendar);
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
            self.notifications(s, p, w, media.is_some());
            h = 300;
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
            self.calendar(p.month, shell.now.date(), x, y, w);
            h = y + 300;
        }
        if h == 0 {
            let message = if shell.cfg.enabled(Media) {
                let health = s.health(Provider::Media);
                if matches!(health.status, Status::Ready | Status::Unavailable) {
                    "暂无正在播放的媒体"
                } else {
                    health.label()
                }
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
        if !media.player.is_empty() || !media.album.is_empty() || media.players > 1 {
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
            let hint = format!(
                "{detail}{} · {} · {} · {}",
                m.player,
                track.name,
                artist,
                display_time(track.duration)
            );
            title_focus = self.target(
                Rect::new(start - 4, 13, (first - start - 14).max(1), 53),
                action,
                hint,
            );
            let feedback = state.health(Provider::Media).feedback;
            if feedback.failed() {
                artist = feedback.label().to_owned();
            }
        }
        self.frame.scene.text(
            Rect::new(start, 17, first - start - 18, 28),
            &track.name,
            17,
            self.color(title_focus, t.foreground),
            Align::Left,
        );
        self.frame.scene.text(
            Rect::new(start, 42, first - start - 18, 24),
            &artist,
            13,
            self.color(title_focus, t.secondary),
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
        let focus = if media.can_seek && !state.read_only {
            let label = format!(
                "播放进度 · {} / {}",
                display_time(track.position),
                display_time(track.duration)
            );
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
        let pos = track.position;
        self.frame.scene.text(
            Rect::new(w - 70, 68, 50, 22),
            if !media.has_position() {
                "--:--".to_owned()
            } else {
                display_time(pos)
            },
            12,
            t.secondary,
            Align::Right,
        );
    }

    pub(super) fn notifications(&mut self, s: &State, p: &Panel, w: i32, media: bool) {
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
        let count = if media { 2 } else { 4 };
        let step = if media { 64 } else { 60 };
        let first = y + 39;
        self.frame.notification_area = Some(Rect::new(0, first - 19, w, 300 - first + 19));
        let max = s.notices.items.len().saturating_sub(count);
        self.frame.notification_limit = max;
        let offset = p.notification_offset.min(max);
        for (index, n) in s.notices.items.iter().enumerate().skip(offset).take(count) {
            let y = first + step * (index - offset) as i32;
            let focus = self.target(
                Rect::new(10, y - 16, w - 20, 55),
                Action::Page(Page::Notice(index)),
                format!("{} · {}", n.app, n.headline()),
            );
            let accent = self.color(focus, n.urgency.tint(t, t.accent));
            let fg = self.color(focus, n.urgency.tint(t, t.foreground));
            let dim = self.color(focus, t.secondary);
            let icon = match n.app.as_str() {
                "Bluetooth" => Icon::Bluetooth,
                "Alacritty" | "foot" | "kitty" => Icon::Terminal,
                _ => Icon::Bell,
            };
            self.frame.scene.icon(
                27,
                y,
                icon,
                if icon == Icon::Bluetooth { 17 } else { 14 },
                accent,
            );
            self.frame.scene.text(
                Rect::new(48, y - 12, w - 128, 24),
                &n.app,
                14,
                fg,
                Align::Left,
            );
            self.frame.scene.text(
                Rect::new(w - 70, y - 12, 50, 24),
                &n.time,
                12,
                dim,
                Align::Right,
            );
            self.frame.scene.text(
                Rect::new(48, y + 12, w - 68, 24),
                n.headline(),
                13,
                self.color(focus, n.urgency.tint(t, t.secondary)),
                Align::Left,
            );
        }
    }

    fn calendar(&mut self, month: NaiveDate, today: NaiveDate, x: i32, y: i32, w: i32) {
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
        for (i, day) in ["一", "二", "三", "四", "五", "六", "日"]
            .into_iter()
            .enumerate()
        {
            self.frame.scene.text(
                Rect::new(center(i as i32) - 12, y + 56, 24, 26),
                day,
                14,
                t.secondary,
                Align::Center,
            );
        }
        let leading = month.weekday().num_days_from_monday() as i32;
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
            } else if cell % 7 >= 5 {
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
