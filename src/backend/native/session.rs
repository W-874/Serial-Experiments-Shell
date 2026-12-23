//! Confirmed requests target the same unlocked logind session that was visible
//! when the user selected the action. A service restart never replays a click.
use super::{
    Bus, Command, Feedback, Result, Service, SessionAction, SessionSnapshot, Signals, Status,
    bus::{LOGIN, LOGIN_PATH, PROPS},
    revision,
};
use dbus::{Path, arg::Variant, message::MatchRule};
use std::time::Duration;

const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";

async fn current(bus: &Bus, owner: &str) -> Result<Path<'static>> {
    let (path,): (Path<'static>,) = bus
        .call(owner, LOGIN_PATH, MANAGER, "GetSession", ("auto",))
        .await?;
    if !path.starts_with("/org/freedesktop/login1/session/") || path.ends_with("/auto") {
        return Err(Feedback::Denied);
    }
    Ok(path)
}

async fn flag(bus: &Bus, owner: &str, path: &str, key: &str) -> Result<bool> {
    let (value,): (Variant<bool>,) = bus.call(owner, path, PROPS, "Get", (SESSION, key)).await?;
    Ok(value.0)
}

async fn foreground(bus: &Bus, owner: &str, path: &str) -> Result<bool> {
    Ok(flag(bus, owner, path, "Active").await? && !flag(bus, owner, path, "LockedHint").await?)
}

async fn allowed(bus: &Bus, owner: &str, method: &str) -> bool {
    matches!(bus.call::<(String,)>(owner, LOGIN_PATH, MANAGER, method, ()).await,
        Ok((answer,)) if answer == "yes" || answer == "challenge")
}

async fn capabilities(bus: &Bus, owner: &str, path: &str) -> Result<SessionSnapshot> {
    let (active, suspend, hibernate, reboot, shutdown) = tokio::join!(
        foreground(bus, owner, path),
        allowed(bus, owner, "CanSuspend"),
        allowed(bus, owner, "CanHibernate"),
        allowed(bus, owner, "CanReboot"),
        allowed(bus, owner, "CanPowerOff")
    );
    Ok(SessionSnapshot {
        active: active?,
        suspend,
        hibernate,
        reboot,
        shutdown,
    })
}

async fn execute(bus: &Bus, owner: &str, path: &str, action: SessionAction) -> Result<()> {
    use SessionAction::*;
    if &*current(bus, owner).await? != path
        || !foreground(bus, owner, path).await?
        || bus.owner(LOGIN).await?.as_deref() != Some(owner)
    {
        return Err(Feedback::Stale);
    }
    let method = match action {
        Lock => return bus.call(owner, path, SESSION, "Lock", ()).await,
        Logout => return bus.call(owner, path, SESSION, "Terminate", ()).await,
        Sleep => "Suspend",
        Hibernate => "Hibernate",
        Reboot => "Reboot",
        Shutdown => "PowerOff",
    };
    // logind enforces policy and inhibitors. Allow its authentication service
    // to ask the user. Do not run a shell, override inhibitors or retry writes.
    bus.call_timeout(
        owner,
        LOGIN_PATH,
        MANAGER,
        method,
        (true,),
        Duration::from_secs(90),
    )
    .await
}

pub(super) async fn run(
    service: &mut Service<SessionSnapshot>,
    bus: &Bus,
    owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let path = current(bus, owner).await?;
    let rule = |interface, member| {
        MatchRule::new_signal(interface, member).with_strict_sender(owner.to_owned())
    };
    signals
        .add(
            rule(PROPS, "PropertiesChanged").with_path(path.clone()),
            None,
        )
        .await?;
    signals
        .add(rule(MANAGER, "SessionRemoved").with_path(LOGIN_PATH), None)
        .await?;
    let mut data = capabilities(bus, owner, &path).await?;
    let mut version = revision();
    let mut feedback = Feedback::Idle;
    loop {
        service.tx.publish(version, Status::Ready, data, feedback);
        tokio::select! {
            biased;
            message = signals.recv() => {
                let message = message?;
                if message.member().is_some_and(|m| &*m == "SessionRemoved") {
                    if message.get2::<String, Path<'_>>().1.as_ref() == Some(&path) {
                        return Err(Feedback::Stale);
                    }
                    continue;
                }
                let active = foreground(bus, owner, &path).await?;
                if data.active != active {
                    data.active = active;
                    version = revision();
                    feedback = Feedback::Idle;
                } else { continue; }
            }
            command = service.commands.recv() => {
                let Some(req) = command else { return Ok(()) };
                let Command::Session(action) = req.command else {continue};
                if req.revision != version || !data.supports(action) || service.settings.borrow().read_only {
                    feedback = Feedback::Stale;
                    continue;
                }
                version = revision();
                service.tx.publish(version,Status::Ready,data,Feedback::Applying);
                feedback = match execute(bus,owner,&path,action).await {
                    Ok(()) if action == SessionAction::Lock => {
                        // Lock() is only a request. Never claim protection on
                        // desktops that have no logind-aware session locker.
                        let confirmed = async {
                            while !flag(bus,owner,&path,"LockedHint").await? {
                                signals.recv().await?;
                            }
                            Ok::<(), Feedback>(())
                        };
                        match tokio::time::timeout(Duration::from_secs(3), confirmed).await {
                            Ok(Ok(())) => Feedback::Success,
                            Ok(Err(reason)) => reason,
                            Err(_) => Feedback::Timeout,
                        }
                    }
                    Ok(()) => Feedback::Success,
                    Err(reason) => reason,
                };
                data = capabilities(bus,owner,&path).await?;
                version = revision();
            }
        }
    }
}
