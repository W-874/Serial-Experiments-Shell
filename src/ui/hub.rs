use super::{Action, Page, Panel, Shell, View};
use crate::{
    backend::{Command, State, Track},
    config::{Color, Module::*},
    layout::Rect,
    render::{Align, Icon},
};
use chrono::{Datelike, Months, NaiveDate};

impl View<'_> {
    pub(super) fn hub(&mut self, shell: &Shell, p: &Panel, width: i32) -> i32 {
        let s = shell.state();
        let media = s.track.as_ref().filter(|_| shell.cfg.enabled(Media));
        let notifications = shell.cfg.enabled(Notifications);
        let calendar = shell.cfg.enabled(Calendar);
        let left = media.is_some() || notifications;
        let split = left && calendar && width >= 720;
        let w = width.min(360);
        if split {
            self.frame.scene.w = 720;
        }
        let mut h = 0;
        if let Some(track) = media {
            self.player(track, w);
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
                    .fill(Rect::new(359, 18, 1, 264), self.theme.track);
            } else if left {
                self.frame
                    .scene
                    .fill(Rect::new(18, h, w - 36, 1), self.theme.track);
            }
            self.calendar(p.month, shell.now.date(), x, y, w);
            h = y + 300;
        }
        if h == 0 {
            self.message(30, "暂无内容");
            return 60;
        }
        h
    }

    fn player(&mut self, track: &Track, w: i32) {
        let t = self.theme;
        // Local fallback artwork. The skyline is drawn in logical pixels.
        let cover = if w >= 320 { 72 } else { 0 };
        let start = if cover > 0 { 106 } else { 18 };
        if cover > 0 {
            self.frame
                .scene
                .fill(Rect::new(18, 19, 72, 72), Color(0x18364e));
            self.frame.scene.circle(54, 55, 50, t.accent);
            for (i, h) in [
                18, 23, 27, 29, 29, 27, 23, 18, 13, 10, 8, 6, 5, 6, 8, 12, 16, 21, 27,
            ]
            .into_iter()
            .enumerate()
            {
                let x = 18 + (i * 72 / 19) as i32;
                self.frame
                    .scene
                    .fill(Rect::new(x, 91 - h, 3, h), t.background);
            }
        }
        let first = w - 114;
        self.frame.scene.text(
            Rect::new(start, 17, first - start - 18, 28),
            &track.name,
            17,
            t.foreground,
            Align::Left,
        );
        self.frame.scene.text(
            Rect::new(start, 42, first - start - 18, 24),
            &track.artist,
            13,
            t.secondary,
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
            let focus = self.target(Rect::new(x - 18, 21, 36, 36), Action::Device(cmd), hint);
            let fg = self.color(focus, if i == 1 { t.accent } else { t.foreground });
            self.frame.scene.icon(x, 39, icon, 13, fg);
        }
        let bar = Rect::new(start, 78, (w - start - 74).max(1), 3);
        let focus = self.target(Rect::new(start, 67, bar.w, 24), Action::Seek, "播放进度");
        self.frame.targets.last_mut().unwrap().track = Some(bar);
        let fg = self.color(focus, t.accent);
        self.frame
            .scene
            .fill(bar, if focus { t.secondary } else { t.track });
        let fill =
            (bar.w as f64 * track.position as f64 / track.duration.max(1) as f64).round() as i32;
        self.frame
            .scene
            .fill(Rect::new(bar.x, bar.y, fill.min(bar.w), bar.h), fg);
        let pos = track.position;
        self.frame.scene.text(
            Rect::new(w - 70, 68, 50, 22),
            format!("{:02}:{:02}", pos / 60, pos % 60),
            12,
            t.secondary,
            Align::Right,
        );
    }

    fn notifications(&mut self, s: &State, p: &Panel, w: i32, media: bool) {
        let t = self.theme;
        let y = if media { 138 } else { 28 };
        if media {
            self.frame
                .scene
                .fill(Rect::new(18, 111, w - 38, 1), t.track);
        }
        self.frame.scene.icon(
            27,
            y,
            if s.quiet { Icon::BellOff } else { Icon::Bell },
            14,
            t.accent,
        );
        self.frame.scene.text(
            Rect::new(46, y - 12, 70, 24),
            s.notifications.len().to_string(),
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
                if s.quiet && cmd == Command::Quiet {
                    t.accent
                } else {
                    t.secondary
                },
            );
            self.frame.scene.icon(x, y, icon, 14, fg);
        }
        let count = if media { 2 } else { 4 };
        let step = if media { 64 } else { 60 };
        let first = y + 39;
        self.frame.notification_area = Some(Rect::new(0, first - 19, w, 300 - first + 19));
        let max = s.notifications.len().saturating_sub(count);
        self.frame.notification_limit = max;
        let offset = p.notification_offset.min(max);
        for (index, n) in s.notifications.iter().enumerate().skip(offset).take(count) {
            let y = first + step * (index - offset) as i32;
            let focus = self.target(
                Rect::new(10, y - 16, w - 20, 55),
                Action::Page(Page::Notice(index)),
                format!("{} · {}", n.app, n.message),
            );
            let accent = self.color(focus, t.accent);
            let fg = self.color(focus, t.foreground);
            let dim = self.color(focus, t.secondary);
            let icon = if n.app == "Bluetooth" {
                Icon::Bluetooth
            } else {
                Icon::Terminal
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
                &n.message,
                13,
                dim,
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
