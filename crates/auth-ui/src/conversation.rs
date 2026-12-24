//! Each attempt has fresh channels. Dropping its receiver retires every late result.
use super::*;
pub use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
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
    cancelled: Arc<AtomicBool>,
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
        self.cancelled.load(Ordering::Acquire)
    }
}
pub struct Attempt {
    events: Receiver<Event>,
    replies: SyncSender<Secret>,
    awaiting: bool,
    early: Option<Secret>,
    first: bool,
    cancelled: Arc<AtomicBool>,
}
impl Drop for Attempt {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release)
    }
}
/// Serialize attempts even if a retired worker is still draining a PAM
/// failure delay or waiting for a cancellation acknowledgement.
#[derive(Default)]
pub struct Workers(Arc<AtomicBool>);
struct Reservation(Arc<AtomicBool>);
impl Drop for Reservation {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release)
    }
}
impl Workers {
    pub fn begin(
        &self,
        wake: Ping,
        worker: impl FnOnce(&Dialog) -> Event + Send + 'static,
    ) -> Option<Attempt> {
        if self.0.swap(true, Ordering::AcqRel) {
            return None;
        }
        let reservation = Reservation(self.0.clone());
        Some(Attempt::start(wake, move |d| {
            let _guard = reservation;
            worker(d)
        }))
    }
}
impl Attempt {
    pub fn start(wake: Ping, worker: impl FnOnce(&Dialog) -> Event + Send + 'static) -> Self {
        let (tx, events) = mpsc::channel();
        let (replies, rx) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let dialog = Dialog {
            cancelled: cancelled.clone(),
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
            cancelled,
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

#[cfg(test)]
mod tests {
    use super::*;
    use smithay_client_toolkit::reexports::calloop::ping::make_ping;
    use std::time::Duration;
    #[test]
    fn cancelled_and_panicked_workers_cannot_grant_access() {
        let (wake, _rx) = make_ping().unwrap();
        let workers = Workers::default();
        let (tx, ready) = mpsc::channel();
        let (go, rx) = mpsc::channel();
        let first = workers
            .begin(wake.clone(), move |d| {
                tx.send(()).unwrap();
                rx.recv().unwrap();
                assert!(d.cancelled());
                Event::Accepted
            })
            .unwrap();
        ready.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(workers.begin(wake.clone(), |_| Event::Accepted).is_none());
        drop(first);
        go.send(()).unwrap();
        let mut second = (0..100)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(4));
                workers.begin(wake.clone(), |_| panic!("worker failure"))
            })
            .unwrap();
        let mut view = View::default();
        let event = (0..100).find_map(|_| {
            std::thread::sleep(Duration::from_millis(4));
            second.poll(&mut view)
        });
        assert!(matches!(event, Some(Event::Disconnected)));
    }
    #[test]
    fn typed_ahead_secret_never_becomes_visible() {
        let (wake, _rx) = make_ping().unwrap();
        let mut a = Attempt::start(wake, |d| {
            d.question("Account".into(), true);
            Event::Failed
        });
        let mut v = View::default();
        v.field.insert("X");
        a.submit(&mut v);
        a.submit(&mut v);
        for _ in 0..100 {
            if v.visible {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
            a.poll(&mut v);
        }
        assert!(v.visible && v.field.empty() && !v.busy);
        v.field.insert("Y");
        edit(Action::Timeout, &mut v);
        assert!(!v.field.shown && v.field.empty());
    }
}
