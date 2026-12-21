//! Only this short-lived form and its one-shot reply own typed data. The
//! ordinary snapshot, command queue, hot-reload state and diagnostics never do.
use super::{
    Bus, Feedback, Provider, Result, Signals, agent,
    bus::{LOGIN, LOGIN_PATH, PROPS},
    revision,
};
use dbus::{
    arg::{PropMap, Variant},
    message::MatchRule,
};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::sync::{Mutex, MutexGuard};
use tokio::sync::oneshot;
use zeroize::Zeroizing;

pub(super) enum Challenge {
    WifiPsk,
    WifiSae,
    Pin,
    Passkey,
    Confirm(u32),
    DisplayPin(Zeroizing<String>),
    DisplayKey(u32, u16),
    Authorize,
    AuthorizeService(String),
}

pub(super) enum Answer {
    Rejected,
    Approved,
    Text(Zeroizing<String>),
}

/// No Clone, Debug or Serialize. Even the editable view only reports a mask.
/// Pairing numbers are received for the sole purpose of showing them locally.
pub struct Approval<'a> {
    pub token: u64,
    pub provider: Provider,
    pub target: &'a str,
    pub title: &'static str,
    pub detail: Zeroizing<String>,
    pub editable: bool,
    pub display_only: bool,
    pub invalid: bool,
}

pub(super) struct Form {
    token: u64,
    kind: Provider,
    label: String,
    challenge: Challenge,
    reply: oneshot::Sender<Answer>,
    text: Zeroizing<String>,
    invalid: bool,
}

impl Form {
    fn limit(&self) -> usize {
        match self.challenge {
            Challenge::WifiPsk => 64,
            Challenge::WifiSae => 256,
            Challenge::Pin => 16,
            Challenge::Passkey => 6,
            _ => 0,
        }
    }

    pub(super) fn view(&self) -> Approval<'_> {
        let (title, detail) = match &self.challenge {
            Challenge::WifiPsk => ("Wi-Fi 密码 · 临时使用", String::new()),
            Challenge::WifiSae => ("Wi-Fi SAE 密码 · 临时使用", String::new()),
            Challenge::Pin => ("输入蓝牙 PIN 码", String::new()),
            Challenge::Passkey => ("输入设备上的配对数字", String::new()),
            Challenge::Confirm(n) => ("请确认两端数字相同", format!("{n:06}")),
            Challenge::DisplayPin(pin) => ("在对端设备上输入 PIN 码", pin.to_string()),
            Challenge::DisplayKey(n, entered) => (
                "在对端设备上输入配对数字",
                format!("{n:06}   ·   已输入 {entered} 位"),
            ),
            Challenge::Authorize => ("允许与此设备配对？", "只批准本次请求".into()),
            Challenge::AuthorizeService(uuid) => ("允许此设备使用服务？", uuid.clone()),
        };
        let editable = self.limit() != 0;
        let detail = if editable {
            let count = self.text.chars().count();
            if count > 24 {
                format!("{}   {count}", "•".repeat(22))
            } else {
                "•".repeat(count)
            }
        } else {
            detail
        };
        Approval {
            token: self.token,
            provider: self.kind,
            target: &self.label,
            title,
            detail: Zeroizing::new(detail),
            editable,
            display_only: matches!(
                self.challenge,
                Challenge::DisplayKey(..) | Challenge::DisplayPin(_)
            ),
            invalid: self.invalid,
        }
    }

    pub(super) fn edit(&mut self, token: u64, text: Option<&str>) {
        let max = self.limit();
        if token != self.token || max == 0 {
            return;
        }
        self.invalid = false;
        match text {
            Some(chunk)
                if self.text.len() + chunk.len() <= max && !chunk.chars().any(char::is_control) =>
            {
                self.text.push_str(chunk);
            }
            Some(_) => self.invalid = true,
            None => {
                self.text.pop();
            }
        }
    }
}

#[derive(Default)]
struct Slot {
    allowed: Option<Provider>,
    epoch: u64,
    token: Option<u64>,
    incoming: Option<Form>,
}

pub(super) struct Prompts {
    ping: Ping,
    slot: Mutex<Slot>,
}

impl Prompts {
    pub(super) fn new(ping: Ping) -> Self {
        Self {
            ping,
            slot: Mutex::default(),
        }
    }
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(super) fn allows(&self, kind: Provider) -> bool {
        self.lock().allowed == Some(kind)
    }

    pub(super) fn epoch(&self) -> u64 {
        self.lock().epoch
    }

    /// Called on the UI thread. Closing or switching the originating panel
    /// invalidates even a challenge that has not yet reached the UI.
    pub(super) fn scope(&self, allowed: Option<Provider>, form: &mut Option<Form>) {
        let mut slot = self.lock();
        if slot.allowed != allowed {
            *slot = Slot {
                allowed,
                epoch: revision(),
                ..Slot::default()
            };
            *form = None;
        }
    }

    pub(super) fn ask(
        &self,
        kind: Provider,
        label: String,
        challenge: Challenge,
    ) -> Result<(u64, oneshot::Receiver<Answer>)> {
        let mut slot = self.lock();
        if slot.allowed != Some(kind) || slot.token.is_some() {
            return Err(Feedback::Denied);
        }
        let token = revision();
        let (reply, rx) = oneshot::channel();
        slot.token = Some(token);
        slot.incoming = Some(Form {
            token,
            kind,
            label,
            challenge,
            reply,
            text: Zeroizing::new(String::with_capacity(257)),
            invalid: false,
        });
        drop(slot);
        self.ping.ping();
        Ok((token, rx))
    }

    pub(super) fn dismiss(&self, token: u64) {
        let mut slot = self.lock();
        if slot.token == Some(token) {
            slot.token = None;
            slot.incoming = None;
            drop(slot);
            self.ping.ping();
        }
    }

    pub(super) fn sync(&self, form: &mut Option<Form>) -> bool {
        let mut slot = self.lock();
        if form.as_ref().map(|f| f.token) == slot.token {
            return false;
        }
        *form = slot.incoming.take();
        true
    }

    pub(super) fn answer(&self, form: &mut Option<Form>, token: u64, accept: bool) {
        let mut slot = self.lock();
        if slot.token != Some(token) {
            return;
        }
        let Some(active) = form.as_mut().filter(|f| f.token == token) else {
            return;
        };
        let text = active.limit() != 0;
        if accept
            && text
            && (!agent::valid_input(&active.challenge, &active.text) || active.invalid)
        {
            active.invalid = true;
            return;
        }
        if accept
            && matches!(
                active.challenge,
                Challenge::DisplayKey(..) | Challenge::DisplayPin(_)
            )
        {
            return;
        }
        slot.token = None;
        let Some(form) = form.take() else {
            return;
        };
        drop(slot);
        let response = if !accept {
            Answer::Rejected
        } else if text {
            Answer::Text(form.text)
        } else {
            Answer::Approved
        };
        let _ = form.reply.send(response);
    }
}

/// Only an explicit opt-in operation installs these extra signal watches.
/// Convenience paths do not receive Lock or PropertiesChanged. Resolve the
/// actual session before installing filters and checking its initial state.
pub(super) struct Foreground {
    owner: Signals,
    signals: Signals,
    path: dbus::Path<'static>,
}

const SESSION: &str = "org.freedesktop.login1.Session";
const MANAGER: &str = "org.freedesktop.login1.Manager";

impl Foreground {
    pub(super) async fn acquire(bus: &Bus) -> Result<Self> {
        let owner = bus.watch_owner(LOGIN).await?;
        let name = bus.owner(LOGIN).await?.ok_or(Feedback::Denied)?;
        let (path,): (dbus::Path<'static>,) = bus
            .call(&name, LOGIN_PATH, MANAGER, "GetSession", ("auto",))
            .await?;
        if !path.starts_with("/org/freedesktop/login1/session/") {
            return Err(Feedback::Denied);
        }
        let mut signals = Signals::new(bus);
        let rule =
            |iface, member| MatchRule::new_signal(iface, member).with_strict_sender(name.clone());
        signals
            .add(rule(SESSION, "Lock").with_path(path.clone()), None)
            .await?;
        signals
            .add(
                rule(PROPS, "PropertiesChanged").with_path(path.clone()),
                None,
            )
            .await?;
        signals
            .add(rule(MANAGER, "PrepareForSleep").with_path(LOGIN_PATH), None)
            .await?;
        signals
            .add(rule(MANAGER, "SessionRemoved").with_path(LOGIN_PATH), None)
            .await?;
        for (key, expected) in [("Active", true), ("LockedHint", false)] {
            let (observed,): (Variant<bool>,) =
                bus.call(&name, &path, PROPS, "Get", (SESSION, key)).await?;
            if observed.0 != expected {
                return Err(Feedback::Denied);
            }
        }
        Ok(Self {
            owner,
            signals,
            path,
        })
    }

    pub(super) async fn revoked(&mut self) {
        loop {
            let msg = tokio::select! {
                _ = self.owner.recv() => return,
                msg = self.signals.recv() => match msg { Ok(m) => m, Err(_) => return },
            };
            match msg.member().as_deref() {
                Some("SessionRemoved") => {
                    let (_, removed): (Option<&str>, Option<dbus::Path<'_>>) = msg.get2();
                    if removed.as_ref() == Some(&self.path) {
                        return;
                    }
                }
                Some("PropertiesChanged") => {
                    let Ok((iface, map, invalid)) =
                        msg.read_all::<(String, PropMap, Vec<String>)>()
                    else {
                        return;
                    };
                    if iface == SESSION
                        && ["Active", "LockedHint"]
                            .iter()
                            .any(|key| map.contains_key(*key) || invalid.iter().any(|v| v == key))
                    {
                        return;
                    }
                }
                _ => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay_client_toolkit::reexports::calloop::ping::make_ping;

    #[test]
    fn scopes_and_tokens_do_not_cross_operations() {
        let (ping, _source) = make_ping().unwrap();
        let prompts = Prompts::new(ping);
        let ask = || prompts.ask(Provider::Bluetooth, String::new(), Challenge::Authorize);
        let mut form = None;
        assert!(ask().is_err());
        prompts.scope(Some(Provider::Bluetooth), &mut form);
        let (first, mut lost) = ask().unwrap();
        assert!(ask().is_err());
        assert!(prompts.sync(&mut form));
        prompts.dismiss(first);
        let (second, mut current) = ask().unwrap();
        assert!(prompts.sync(&mut form));
        assert!(lost.try_recv().is_err());
        prompts.answer(&mut form, first, true);
        prompts.dismiss(first);
        assert!(form.is_some());
        prompts.answer(&mut form, second, true);
        assert!(matches!(current.try_recv(), Ok(Answer::Approved)));
        assert!(form.is_none());
        let (_, mut abandoned) = ask().unwrap();
        let before = prompts.epoch();
        prompts.scope(None, &mut form);
        prompts.scope(Some(Provider::Bluetooth), &mut form);
        assert_ne!(prompts.epoch(), before);
        assert!(matches!(
            abandoned.try_recv(),
            Err(oneshot::error::TryRecvError::Closed)
        ));
        assert!(!prompts.sync(&mut form));
    }

    #[test]
    fn editable_form_only_exposes_masks_and_never_submits_overflow() {
        let (ping, _source) = make_ping().unwrap();
        let prompts = Prompts::new(ping);
        let mut form = None;
        prompts.scope(Some(Provider::Network), &mut form);
        assert!(
            prompts
                .ask(Provider::Bluetooth, String::new(), Challenge::Pin)
                .is_err()
        );
        let (id, mut answer) = prompts
            .ask(Provider::Network, String::new(), Challenge::WifiPsk)
            .unwrap();
        assert!(prompts.sync(&mut form));
        prompts.answer(&mut form, id, true);
        assert!(form.as_ref().unwrap().view().invalid);
        let current = form.as_mut().unwrap();
        current.edit(id, Some(&"x".repeat(12)));
        let view = current.view();
        assert!(view.editable && view.detail.chars().all(|c| c == '•'));
        current.edit(id, Some(&"x".repeat(100)));
        prompts.answer(&mut form, id, true);
        assert!(answer.try_recv().is_err());
        form.as_mut().unwrap().edit(id, None);
        prompts.answer(&mut form, id, true);
        assert!(matches!(answer.try_recv(),Ok(Answer::Text(t)) if t.len()==11));
    }
}
