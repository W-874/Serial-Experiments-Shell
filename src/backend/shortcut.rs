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
        let system = state.system.as_deref();
        let supported = match self {
            Mute | Louder | Quieter => state.has_output(),
            MicMute => state.has_input(),
            Brighter | Dimmer => system.is_none_or(|sys| sys.backlight.writable),
            PlayPause | Previous | Next => {
                state.track.is_some()
                    && system.is_none_or(|sys| match self {
                        PlayPause => sys.media.can_toggle,
                        Previous => sys.media.can_previous,
                        _ => sys.media.can_next,
                    })
            }
        };
        if !supported {
            return Err("unavailable");
        }
        let slider = |kind, raise, min, max| {
            let current = state.level(kind).ok_or("unavailable")?;
            if (raise && current >= max) || (!raise && current <= min) {
                return Ok(None);
            }
            let level = if raise {
                current.saturating_add(5)
            } else {
                current.saturating_sub(5)
            };
            Ok(Some(Command::Set(kind, level.clamp(min, max))))
        };
        match self {
            Louder | Quieter => slider(Slider::Volume, self == Louder, 0, limit.min(100)),
            Brighter | Dimmer => slider(Slider::Brightness, self == Brighter, 5, 100),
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
        state.brightness = 6;
        assert_eq!(
            Dimmer.command(&state, 60),
            Ok(Some(Command::Set(Slider::Brightness, 5)))
        );
        state.brightness = 2;
        assert_eq!(Dimmer.command(&state, 60), Ok(None));
        state.outputs.clear();
        assert_eq!(Mute.command(&state, 70), Err("unavailable"));
        assert_eq!(Next.command(&State::unobserved(true), 80), Err("read-only"));
        let mut state = State::unobserved(false);
        state.track = Mock::default().0.track;
        let sys = state.system.as_mut().unwrap();
        sys.health[Provider::Media as usize].status = Status::Ready;
        sys.media.can_next = true;
        assert_eq!(Next.command(&state, 100), Ok(Some(Command::Skip(1))));
        assert_eq!(Previous.command(&state, 100), Err("unavailable"));
        assert_eq!(PlayPause.command(&state, 100), Err("unavailable"));
    }
}
