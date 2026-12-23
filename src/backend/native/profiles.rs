//! Power Profiles daemon on the system bus. A manual selection writes
//! ActiveProfile once. Never hold a profile or replay a click after restart.
use super::{
    Bus, Command, Feedback, PowerMode, ProfilesSnapshot, Result, Service, Signals, Status,
    bus::{Arg, PROPS},
    revision,
};
use dbus::{
    arg::{Array, Dict, Iter, ReadAll, TypeMismatchError, Variant},
    message::MatchRule,
};

pub(super) const NAME: &str = "org.freedesktop.UPower.PowerProfiles";
pub(super) const LEGACY: &str = "net.hadess.PowerProfiles";
const PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
const OLD_PATH: &str = "/net/hadess/PowerProfiles";

type Properties<'a> = Dict<'a, &'a str, Variant<Iter<'a>>, Iter<'a>>;

fn mode(name: &str) -> Option<PowerMode> {
    use PowerMode::*;
    [Saver, Balanced, Performance]
        .into_iter()
        .find(|m| m.id() == name)
}

// Iterate on the wire. In particular, don't copy application names or
// potentially private reasons from ActiveProfileHolds into the snapshot.
impl ReadAll for ProfilesSnapshot {
    fn read(iter: &mut Iter<'_>) -> std::result::Result<Self, TypeMismatchError> {
        let mut data = Self::default();
        for (key, Variant(mut value)) in iter.read::<Properties<'_>>()?.take(64) {
            match key {
                "ActiveProfile" => data.active = value.get::<&str>().and_then(mode),
                "PerformanceDegraded" => {
                    data.degraded = value.get::<&str>().is_some_and(|s| !s.is_empty());
                }
                "Profiles" => {
                    if let Some(profiles) = value.get::<Array<'_, Properties<'_>, Iter<'_>>>() {
                        for profile in profiles.take(16) {
                            if let Some((_, Variant(mut field))) =
                                profile.take(16).find(|(k, _)| *k == "Profile")
                                && let Some(item) = field.get::<&str>().and_then(mode)
                                && !data.modes.contains(&item)
                            {
                                data.modes.push(item);
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        data.active = data.active.filter(|m| data.modes.contains(m));
        Ok(data)
    }
}

async fn selected(bus: &Bus, owner: &str) -> Result<&'static str> {
    match bus.owner(NAME).await? {
        Some(unique) if unique == owner => Ok(NAME),
        None if bus.owner(LEGACY).await?.as_deref() == Some(owner) => Ok(LEGACY),
        _ => Err(Feedback::Stale),
    }
}

struct Endpoint<'a> {
    bus: &'a Bus,
    owner: &'a str,
    interface: &'static str,
    path: &'static str,
}

impl Endpoint<'_> {
    async fn read(&self) -> Result<ProfilesSnapshot> {
        self.bus
            .call(self.owner, self.path, PROPS, "GetAll", (self.interface,))
            .await
    }

    async fn set(
        &self,
        signals: &mut Signals,
        expected: &ProfilesSnapshot,
        target: PowerMode,
    ) -> Result<()> {
        // A driver can withdraw a profile while the user is selecting it.
        // Check the advertised choices and the preferred owner right before
        // dispatch. A signal during this check invalidates the old selection.
        let check = async {
            let fresh = self.read().await?;
            if fresh.modes != expected.modes
                || fresh.active != expected.active
                || selected(self.bus, self.owner).await? != self.interface
            {
                return Err(Feedback::Stale);
            }
            Ok(())
        };
        tokio::select! {
            biased;
            event = changed(signals) => { event?; return Err(Feedback::Stale); }
            result = check => result?,
        }
        if expected.active == Some(target) {
            return Ok(());
        }
        self.bus
            .call(
                self.owner,
                self.path,
                PROPS,
                "Set",
                (self.interface, "ActiveProfile", Variant(target.id())),
            )
            .await
    }
}

async fn changed(signals: &mut Signals) -> Result<()> {
    let relevant = |key: &str| matches!(key, "ActiveProfile" | "Profiles" | "PerformanceDegraded");
    loop {
        let msg = signals.recv().await?;
        let mut iter = msg.iter_init();
        let _ = iter.read::<&str>().map_err(|_| Feedback::Failed)?;
        let fields = iter
            .read::<Properties<'_>>()
            .map_err(|_| Feedback::Failed)?;
        if fields.take(64).any(|(key, _)| relevant(key))
            || iter
                .read::<Array<'_, &str, Iter<'_>>>()
                .map_err(|_| Feedback::Failed)?
                .take(64)
                .any(relevant)
        {
            return Ok(());
        }
    }
}

fn publish(
    service: &Service<ProfilesSnapshot>,
    version: u64,
    data: &ProfilesSnapshot,
    feedback: Feedback,
) {
    let status = if data.modes.is_empty() {
        Status::Unsupported
    } else {
        Status::Ready
    };
    service.tx.publish(version, status, data.clone(), feedback);
}

pub(super) async fn run(
    service: &mut Service<ProfilesSnapshot>,
    bus: &Bus,
    owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let interface = selected(bus, owner).await?;
    let path = if interface == NAME { PATH } else { OLD_PATH };
    let endpoint = Endpoint {
        bus,
        owner,
        interface,
        path,
    };
    signals
        .add(
            MatchRule::new_signal(PROPS, "PropertiesChanged")
                .with_strict_sender(owner.to_owned())
                .with_path(path),
            Some(Arg::Exact(interface)),
        )
        .await?;
    let mut data = endpoint.read().await?;
    let mut version = revision();
    publish(service, version, &data, Feedback::Idle);
    loop {
        let selection = tokio::select! {
            biased;
            event = changed(signals) => { event?; None }
            request = service.commands.recv() => {
                let Some(request) = request else { return Ok(()) };
                let Command::Profile(target) = request.command else { continue };
                if service.settings.borrow().read_only {
                    publish(service, version, &data, Feedback::Denied);
                    continue;
                }
                if request.revision != version || !data.modes.contains(&target) {
                    publish(service, version, &data, Feedback::Stale);
                    continue;
                }
                publish(service, revision(), &data, Feedback::Applying);
                Some((target, endpoint.set(signals, &data, target).await))
            }
        };
        // Read back even on a refused or timed-out write. A successful
        // method reply alone does not establish the active profile.
        signals.discard_pending();
        let fresh = endpoint.read().await?;
        let feedback = match selection {
            None if fresh == data => continue,
            None => Feedback::Idle,
            Some((_, Err(reason))) => reason,
            Some((target, Ok(()))) if fresh.active == Some(target) => Feedback::Success,
            Some(_) => Feedback::Failed,
        };
        data = fresh;
        version = revision();
        publish(service, version, &data, feedback);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::{
        Message,
        arg::{PropMap, RefArg},
    };

    fn v(value: impl RefArg + 'static) -> Variant<Box<dyn RefArg>> {
        Variant(Box::new(value))
    }

    #[test]
    fn accept_only_known_advertised_profiles_and_ignore_private_fields() {
        let profiles = ["balanced", "future", "balanced", "power-saver"]
            .map(|id| PropMap::from([("Profile".into(), v(id.to_owned()))]));
        let props = PropMap::from([
            ("ActiveProfile".into(), v("performance".to_owned())),
            ("Profiles".into(), v(Vec::from(profiles))),
            ("PerformanceDegraded".into(), v("future-reason".to_owned())),
            ("ActiveProfileHolds".into(), v(vec!["private".to_owned()])),
        ]);
        let msg = Message::new_signal(PATH, PROPS, "PropertiesChanged")
            .unwrap()
            .append1(props);
        let data: ProfilesSnapshot = msg.read_all().unwrap();
        assert_eq!(data.modes, [PowerMode::Balanced, PowerMode::Saver]);
        assert_eq!(data.active, None);
        assert!(data.degraded);
    }
}
