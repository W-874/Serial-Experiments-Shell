//! Hardware key bindings deliberately expose no device identifiers, arbitrary
//! values, credentials, application launch, or session management.
use super::{Command, Module, Provider, Slider, State};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shortcut {
    Louder,
    Quieter,
    Mute,
    MicMute,
    Brighter,
    Dimmer,
    PlayPause,
    Previous,
    Next,
}

impl Slider {
    pub(crate) fn step(self, current: u8, delta: i32, limit: u8) -> Option<Command> {
        let (min, max) = if self == Self::Brightness {
            (5, 100)
        } else {
            (0, limit.min(100))
        };
        let requested = i32::from(current).saturating_add(delta);
        let next = if delta > 0 {
            requested.min(i32::from(max)).max(i32::from(current))
        } else {
            requested.max(i32::from(min)).min(i32::from(current))
        } as u8;
        (next != current).then_some(if next > max {
            Command::Lower(self, next)
        } else {
            Command::Set(self, next)
        })
    }
}
impl Shortcut {
    const BINDINGS: &[(&str, Self)] = &[
        ("volume-up", Self::Louder),
        ("volume-down", Self::Quieter),
        ("mute", Self::Mute),
        ("mic-mute", Self::MicMute),
        ("brightness-up", Self::Brighter),
        ("brightness-down", Self::Dimmer),
        ("play-pause", Self::PlayPause),
        ("previous", Self::Previous),
        ("next", Self::Next),
    ];

    pub fn names() -> impl Iterator<Item = &'static str> {
        Self::BINDINGS.iter().map(|&(name, _)| name)
    }

    pub fn parse(id: &str) -> Result<Self, &'static str> {
        Self::BINDINGS
            .iter()
            .find_map(|&(name, key)| (name == id).then_some(key))
            .ok_or("invalid-key")
    }

    pub fn module(self) -> Module {
        use Shortcut::*;
        match self {
            Louder | Quieter | Mute => Module::Audio,
            MicMute => Module::Mic,
            Brighter | Dimmer => Module::Brightness,
            PlayPause | Previous | Next => Module::Media,
        }
    }

    pub fn provider(self) -> Provider {
        Provider::of(self.module()).expect("hardware keys have a provider")
    }

    pub(super) fn command(self, state: &State, limit: u8) -> Result<Option<Command>, &'static str> {
        use Shortcut::*;
        if state.read_only() {
            return Err("read-only");
        }
        if !state.ready(self.module()) {
            return Err("unavailable");
        }
        let supported = match self {
            Mute | Louder | Quieter => state.has_output(),
            MicMute => state.has_input(),
            Brighter | Dimmer => state.backlight.writable,
            PlayPause | Previous | Next => {
                state.media.track.is_some()
                    && match self {
                        PlayPause => state.media.can_toggle,
                        Previous => state.media.can_previous,
                        _ => state.media.can_next,
                    }
            }
        };
        if !supported {
            return Err("unavailable");
        }
        let slider = |kind: Slider, raise, limit| {
            let current = state.level(kind).ok_or("unavailable")?;
            Ok(kind.step(current, if raise { 5 } else { -5 }, limit))
        };
        match self {
            Louder | Quieter => slider(Slider::Volume, self == Louder, limit),
            Brighter | Dimmer => slider(Slider::Brightness, self == Brighter, 100),
            Mute => Ok(Some(Command::Mute)),
            MicMute => Ok(Some(Command::Mic)),
            PlayPause => Ok(Some(Command::PlayPause)),
            Previous => Ok(Some(Command::Skip(-1))),
            Next => Ok(Some(Command::Skip(1))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Shortcut::*, *};
    use crate::backend::{Mock, Status};

    #[test]
    fn no_arbitrary_command_names_or_values() {
        for id in [
            "",
            "volume-up 95",
            "connect",
            "quit",
            "lock",
            "session",
            "exec",
            "shutdown",
        ] {
            assert_eq!(Shortcut::parse(id), Err("invalid-key"));
        }
    }

    #[test]
    fn only_step_within_bounds_and_keep_direction() {
        let mut state = Mock::default().0;
        assert_eq!(
            Louder.command(&state, 66),
            Ok(Some(Command::Set(Slider::Volume, 66)))
        );
        assert_eq!(Louder.command(&state, 60), Ok(None));
        state.backlight.current = 6;
        assert_eq!(
            Dimmer.command(&state, 60),
            Ok(Some(Command::Set(Slider::Brightness, 5)))
        );
        state.backlight.current = 2;
        assert_eq!(Dimmer.command(&state, 60), Ok(None));
        state.audio.outputs.clear();
        assert_eq!(Mute.command(&state, 70), Err("unavailable"));
        assert_eq!(Next.command(&State::unobserved(true), 80), Err("read-only"));
        let mut state = State::unobserved(false);
        state.media.track = Mock::default().0.media.track;
        let sys = &mut state;
        sys.health[Provider::Media as usize].status = Status::Ready;
        state.media.can_next = true;
        assert_eq!(Next.command(&state, 100), Ok(Some(Command::Skip(1))));
        assert_eq!(Previous.command(&state, 100), Err("unavailable"));
        assert_eq!(PlayPause.command(&state, 100), Err("unavailable"));
    }
}

#[test]
fn relative_changes_never_reverse_or_snap_to_the_limit() {
    for slider in [Slider::Volume, Slider::App(2)] {
        for (current, delta, want) in [
            (90, 5, 90),
            (90, -5, 85),
            (85, -5, 80),
            (60, 5, 60),
            (58, 5, 60),
            (3, -5, 0),
            (150, -2, 148),
            (90, 2, 90),
        ] {
            let result = slider.step(current, delta, 60);
            assert_eq!(
                result,
                if current == want {
                    None
                } else if want > 60 {
                    Some(Command::Lower(slider, want))
                } else {
                    Some(Command::Set(slider, want))
                }
            );
        }
    }
    assert_eq!(Slider::Brightness.step(2, -2, 60), None);
}
