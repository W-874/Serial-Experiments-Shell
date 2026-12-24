mod protocol;
mod settings;

use ses_auth_ui::{Action, Attempt, Client, Event, Key, Mode, Ping, View, edit, run};
use settings::Policy;
use std::{
    os::unix::net::UnixStream,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

struct Login {
    policy: Policy,
    socket: PathBuf,
    account: Option<String>,
    selected: String,
    choosing: Option<usize>,
    current: Option<Attempt>,
    running: Arc<AtomicBool>,
    committing: bool,
}
impl Login {
    fn prompt(&self, v: &mut View) {
        v.reset();
        v.visible = self.account.is_none();
        v.prompt = if v.visible { "Username" } else { "Password" }.into();
        v.status = match &self.account {
            Some(user) => format!("{user}   ·   {}   ·   F2 Sessions", self.selected),
            None => format!("{}   ·   F2 Sessions", self.selected),
        }
    }
    fn begin(&mut self, v: &mut View, wake: Ping) {
        let Some(user) = self.account.clone() else {
            return;
        };
        if self.running.swap(true, Ordering::AcqRel) {
            v.failure("Please wait");
            return;
        }
        self.prompt(v);
        v.field.shown = true;
        let socket = self.socket.clone();
        let command = self.policy.sessions[&self.selected].clone();
        let running = self.running.clone();
        self.current = Some(Attempt::start(wake, move |d| {
            let result = match UnixStream::connect(socket) {
                Ok(s) => protocol::login(d, s, user, command),
                Err(_) => Event::Disconnected,
            };
            running.store(false, Ordering::Release);
            result
        }));
    }
}
impl Client for Login {
    fn input(&mut self, action: Action<'_>, v: &mut View, wake: Ping) {
        if self.committing {
            return;
        }
        if matches!(action, Action::Timeout | Action::Key(Key::Escape)) {
            self.current = None;
            if self.choosing.take().is_none() && matches!(action, Action::Key(Key::Escape)) {
                self.account = None
            }
            self.prompt(v);
            v.field.shown = matches!(action, Action::Key(Key::Escape));
            return;
        }
        if matches!(action, Action::Key(Key::Sessions)) && self.choosing.is_none() {
            self.current = None;
            self.choosing = self
                .policy
                .sessions
                .keys()
                .position(|x| x == &self.selected);
        }
        if let Some(i) = &mut self.choosing {
            let n = self.policy.sessions.len();
            match action {
                Action::Key(Key::Next | Key::Right) => *i = (*i + 1) % n,
                Action::Key(Key::Previous | Key::Left) => *i = (*i + n - 1) % n,
                Action::Key(Key::Submit) => {
                    self.selected = self.policy.sessions.keys().nth(*i).unwrap().clone();
                    self.choosing = None;
                    self.prompt(v);
                    v.field.shown = true;
                    return;
                }
                _ => {}
            }
            v.reset();
            v.field.shown = true;
            v.prompt = format!("‹   {}   ›", self.policy.sessions.keys().nth(*i).unwrap());
            v.status = format!("{} / {n}   ·   ↑ ↓   Enter   Esc", *i + 1);
            return;
        }
        if self.account.is_none() {
            if matches!(action, Action::Key(Key::Submit)) {
                let user = v.field.take();
                if settings::valid(&user) {
                    self.account = Some(user.to_string());
                    self.begin(v, wake)
                } else {
                    self.prompt(v);
                    v.failure("Check the username");
                    v.visible = true;
                    v.prompt = "Username".into()
                }
            } else {
                edit(action, v)
            }
            return;
        }
        if self.current.is_none() {
            self.begin(v, wake);
        }
        if let Some(a) = &mut self.current {
            if matches!(action, Action::Key(Key::Submit)) {
                a.submit(v)
            } else {
                edit(action, v)
            }
        }
    }
    fn poll(&mut self, v: &mut View) -> Result<bool, &'static str> {
        let Some(event) = self.current.as_mut().and_then(|a| a.poll(v)) else {
            return Ok(false);
        };
        if let Event::Prepared(tx) = event {
            self.committing = true;
            v.field.clear();
            v.busy = true;
            let _ = tx.send(());
            return Ok(false);
        }
        self.current = None;
        let handoff = std::mem::take(&mut self.committing);
        match event {
            Event::Accepted if handoff => {
                if let Some(user) = &self.account {
                    self.policy.remember(user, &self.selected)
                }
                return Ok(true);
            }
            Event::Failed => v.failure(if handoff {
                "Session could not start"
            } else {
                "Authentication failed · Esc to switch user"
            }),
            _ if handoff => return Err("greetd disconnected during handoff"),
            _ => v.failure("Cannot reach greetd"),
        }
        v.prompt = "Password".into();
        Ok(false)
    }
}
fn start() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = match args.next().as_deref().and_then(|x| x.to_str()) {
        Some("--config") => PathBuf::from(args.next().ok_or("missing system policy")?),
        Some("--help" | "-h") => {
            println!(
                "ses-greeter [--config SYSTEM_POLICY] [--check]\nRun under greetd. F2 selects the session. Esc switches account."
            );
            return Ok(());
        }
        Some("--version") => {
            println!("ses-greeter {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        None => PathBuf::from("/etc/ses/greeter.toml"),
        _ => return Err("see --help".into()),
    };
    let (policy, config) = Policy::load(&path)?;
    if let Some(opt) = args.next() {
        if opt == "--check" && args.next().is_none() {
            return Ok(());
        }
        return Err("unexpected argument".into());
    }
    let socket = std::env::var_os("GREETD_SOCK")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("missing GREETD_SOCK")?;
    let (account, selected) = policy.previous();
    let mode = Mode::Greeter {
        config: Box::new(config),
        image: policy.wallpaper.clone(),
    };
    let login = Login {
        policy,
        socket,
        account,
        selected,
        choosing: None,
        current: None,
        running: Arc::default(),
        committing: false,
    };
    let mut v = View::default();
    login.prompt(&mut v);
    run(mode, Box::new(login), v)
}
fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("ses-greeter: {msg}");
            ExitCode::FAILURE
        }
    }
}
