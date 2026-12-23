//! Feedback follows observed levels, never pending commands or initial snapshots.
use super::{App, Module, Rect, Scene, Screen};
use crate::{
    backend::State,
    config::{Config, Position},
    render::{Align, Icon},
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub(super) const SOURCES: [Module; 3] = [Module::Audio, Module::Mic, Module::Brightness];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Level {
    percent: u8,
    muted: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Levels([Option<Level>; 3]);

impl Levels {
    pub(super) fn observed(state: &State) -> Self {
        let audio = state.has_output().then_some(Level {
            percent: state.audio.volume,
            muted: state.audio.muted,
        });
        let mic = state.has_input().then_some(Level {
            percent: state.audio.mic_volume,
            muted: !state.audio.mic_on,
        });
        let light = state
            .ready(Module::Brightness)
            .then(|| state.backlight.percent())
            .flatten()
            .map(|percent| Level {
                percent,
                muted: false,
            });
        Self([audio, mic, light])
    }

    fn changed(self, before: Self, cfg: &Config) -> Option<(Module, Level)> {
        SOURCES
            .into_iter()
            .zip(before.0)
            .zip(self.0)
            .find_map(|((kind, last), level)| {
                let last = last?;
                let level = level?;
                (last != level && cfg.enabled(kind)).then_some((kind, level))
            })
    }
}

pub(super) struct Osd {
    kind: Module,
    level: Level,
    pub(super) until: Instant,
}

impl App {
    pub(super) fn wants_osd(&self) -> bool {
        // Track the levels even when focus is temporarily on a screen
        // that opted out. Switching focus must not generate an initial OSD.
        self.screens
            .iter()
            .any(|s| self.shell.cfg.osd_for(&s.name, true).is_some())
    }

    pub(super) fn update_osd(&mut self, before: Levels) {
        let cfg = &self.shell.cfg;
        if !self.wants_osd() {
            self.osd = None;
            return;
        }
        let after = Levels::observed(self.shell.state());
        if let Some((kind, level)) = after.changed(before, cfg) {
            self.osd = Some(Osd {
                kind,
                level,
                until: Instant::now()
                    + Duration::from_millis(
                        self.screens
                            .get(self.active_screen())
                            .map_or(cfg, |s| cfg.screen(&s.name))
                            .osd
                            .timeout_ms
                            .into(),
                    ),
            });
            self.dirty = true;
        } else if self.osd.as_ref().is_some_and(|o| {
            SOURCES
                .into_iter()
                .zip(after.0)
                .any(|(kind, level)| kind == o.kind && level.is_none())
        }) {
            self.osd = None;
            self.dirty = true;
        }
    }
}

impl Osd {
    pub(super) fn diagnostics(&self) -> Value {
        json!({"kind":self.kind.id(), "percent":self.level.percent, "muted":self.level.muted})
    }

    pub(super) fn view(
        &self,
        cfg: &Config,
        screen: &Screen,
        active: bool,
        bar: i32,
    ) -> Option<(Rect, Scene)> {
        let (position, margin) = cfg.osd_for(&screen.name, active)?;
        if !cfg.on_output(&screen.name, self.kind) {
            return None;
        }
        let rect = placement(screen.w, screen.h, bar, position, margin);
        let theme = &cfg.theme;
        let mut scene = Scene::new(rect.w, rect.h, theme.surface);
        let Level { percent, muted } = self.level;
        let icon = match self.kind {
            Module::Audio if muted => Icon::Mute,
            Module::Audio => Icon::Volume,
            Module::Mic if muted => Icon::MicOff,
            Module::Mic => Icon::Mic,
            _ => Icon::Sun,
        };
        let mid = rect.h / 2;
        let fg = if muted { theme.secondary } else { theme.accent };
        if rect.w >= 90 {
            scene.icon(27, mid, icon, 18, fg);
        }
        if rect.w >= 128 {
            let count = (rect.w - 54 - 65) / 8;
            scene.meter(
                Rect::new(54, mid - 5, count * 8 - 2, 10),
                if muted { 0 } else { percent },
                fg,
                theme.track,
            );
        }
        scene.text(
            Rect::new((rect.w - 62).max(0), mid - 13, 44, 26),
            format!("{percent}%"),
            14,
            if muted {
                theme.secondary
            } else {
                theme.foreground
            },
            Align::Right,
        );
        Some((rect, scene))
    }
}

fn placement(width: i32, height: i32, bar: i32, position: Position, margin: i32) -> Rect {
    use Position::*;
    let w = width.min(300);
    let bar = bar.clamp(0, height - 1);
    let h = (height - bar).min(58);
    let x = match position {
        TopLeft | BottomLeft => margin,
        TopRight | BottomRight => width - w - margin,
        _ => (width - w) / 2,
    };
    let y = match position {
        TopLeft | Top | TopRight => margin,
        Center => (height - h) / 2,
        _ => height - h - margin,
    };
    Rect::new(x.clamp(0, width - w), y.clamp(bar, height - h), w, h)
}

impl App {
    pub(super) fn failure_view(&self, index: usize) -> Option<(Rect, Scene)> {
        let (_, message) = self.failure.as_ref()?;
        let screen = &self.screens[index];
        let cfg = self.shell.cfg.screen(&screen.name);
        if index != self.active_screen() || cfg.resolved.off {
            return None;
        }
        let w = screen.w.min(660);
        let h = screen.h.min(94);
        let rect = Rect::new((screen.w - w) / 2, (screen.h - h - 32).max(0), w, h);
        let t = &cfg.theme;
        let mut scene = Scene::new(w, h, t.surface);
        scene.text(
            Rect::new(14, 7, w - 28, 24),
            "SES · Reload failed. Previous settings kept.",
            14,
            t.accent,
            Align::Left,
        );
        let split = message
            .char_indices()
            .nth(((w - 28).max(8) / 8) as usize)
            .map_or(message.len(), |p| p.0);
        for (n, line) in [&message[..split], &message[split..]].iter().enumerate() {
            scene.text(
                Rect::new(14, 34 + n as i32 * 24, w - 28, 24),
                *line,
                12,
                t.foreground,
                Align::Left,
            );
        }
        Some((rect, scene))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_overlay_bar_or_overflow_tiny_outputs() {
        for pos in [
            Position::TopRight,
            Position::Bottom,
            Position::Center,
            Position::TopLeft,
        ] {
            assert_eq!(placement(140, 60, 32, pos, 4096), Rect::new(0, 32, 140, 28));
        }
    }
    #[test]
    fn skips_priming_disappearing_and_disabled_devices() {
        let level = |percent| {
            Some(Level {
                percent,
                muted: false,
            })
        };
        let mut cfg = Config::default();
        let start = Levels([None; 3]);
        let first = Levels([level(10), None, None]);
        assert!(first.changed(start, &cfg).is_none());
        assert!(first.changed(first, &cfg).is_none());
        assert!(start.changed(first, &cfg).is_none());
        let second = Levels([level(11), None, None]);
        assert_eq!(second.changed(first, &cfg).unwrap().0, Module::Audio);
        cfg.modules.insert(Module::Audio, false);
        assert!(second.changed(first, &cfg).is_none());
    }
}
