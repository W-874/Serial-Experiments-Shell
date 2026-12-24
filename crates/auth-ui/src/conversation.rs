//! Each attempt has fresh channels. Dropping its receiver retires every late result.
use super::*;
pub use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
pub enum Event {
    Prepared(std::sync::mpsc::SyncSender<()>),
    Prompt { visible: bool, label: String },
    Message(String, bool),
    Accepted,
    Failed,
    Disconnected,
}
pub struct Dialog {
    events: mpsc::Sender<Event>,
    replies: Receiver<Secret>,
    wake: Ping,
}
impl Dialog {
    pub fn send(&self, e: Event) -> bool {
        let ok = self.events.send(e).is_ok();
        self.wake.ping();
        ok
    }
    pub fn question(&self, label: String, visible: bool) -> Option<Secret> {
        if !self.send(Event::Prompt { visible, label }) {
            return None;
        }
        self.replies.recv().ok()
    }
    pub fn cancelled(&self) -> bool {
        matches!(self.replies.try_recv(), Err(TryRecvError::Disconnected))
    }
}
pub struct Attempt {
    events: Receiver<Event>,
    replies: SyncSender<Secret>,
    awaiting: bool,
    early: Option<Secret>,
    first: bool,
}
impl Attempt {
    pub fn start(wake: Ping, worker: impl FnOnce(&Dialog) -> Event + Send + 'static) -> Self {
        let (tx, events) = mpsc::channel();
        let (replies, rx) = mpsc::sync_channel(1);
        let dialog = Dialog {
            events: tx,
            replies: rx,
            wake: wake.clone(),
        };
        let _ = std::thread::Builder::new()
            .name("ses-auth".into())
            .spawn(move || {
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| worker(&dialog)))
                        .unwrap_or(Event::Disconnected);
                dialog.send(result);
                drop(dialog);
                wake.ping();
            });
        Self {
            events,
            replies,
            awaiting: false,
            early: None,
            first: true,
        }
    }
    pub fn submit(&mut self, v: &mut View) {
        if v.busy {
            return;
        }
        if self.awaiting {
            self.awaiting = false;
            let _ = self.replies.try_send(v.field.take());
        } else if self.first {
            self.early = Some(v.field.take());
        } else {
            return;
        }
        v.busy = true;
        v.visible = false;
        v.status.clear();
        v.error = false;
    }
    pub fn poll(&mut self, v: &mut View) -> Option<Event> {
        loop {
            match self.events.try_recv() {
                Ok(Event::Prompt { visible, label }) => {
                    // Never expose text typed ahead for a different prompt.
                    if visible {
                        v.field.clear();
                        self.early = None;
                    }
                    v.prompt = label.chars().filter(|c| !c.is_control()).take(96).collect();
                    v.visible = visible;
                    v.busy = false;
                    v.field.shown = true;
                    self.awaiting = true;
                    self.first = false;
                    if let Some(answer) = self.early.take() {
                        let _ = self.replies.try_send(answer);
                        self.awaiting = false;
                        v.busy = true;
                    }
                }
                Ok(Event::Message(text, error)) => {
                    v.status = text.chars().filter(|c| !c.is_control()).take(108).collect();
                    v.error = error;
                    v.field.shown = true;
                }
                Ok(done) => return Some(done),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => return Some(Event::Disconnected),
            }
        }
    }
}
pub enum Action<'a> {
    Key(Key),
    Text(&'a str),
    Timeout,
}
pub trait Client {
    fn input(&mut self, action: Action<'_>, view: &mut View, wake: Ping);
    fn poll(&mut self, view: &mut View) -> Result<bool, &'static str>;
}
pub fn edit(action: Action<'_>, v: &mut View) {
    if v.busy {
        return;
    }
    match action {
        Action::Text(s) => v.field.insert(s),
        Action::Key(k) => v.field.edit(k),
        Action::Timeout => v.reset(),
    }
}
