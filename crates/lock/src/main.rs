//! No account selection, session sockets, signal handlers or grace period.
use ses_auth_ui::{Action, Attempt, Client, Dialog, Event, Key, Mode, Ping, View, edit, run};
use std::{
    io::{Read, Write},
    process::{Command, ExitCode, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
unsafe extern "C" {
    fn ses_pam_worker() -> std::ffi::c_int;
}

fn converse(child: &mut std::process::Child, d: &Dialog) -> Option<bool> {
    let output = child.stdout.as_mut()?;
    let input = child.stdin.as_mut()?;
    for _ in 0..128 {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let mut header = [0; 3];
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: 150_000_000,
        };
        while poll(&mut [PollFd::new(&*output, PollFlags::IN)], Some(&timeout)).ok()? == 0 {
            if d.cancelled() {
                return None;
            }
        }
        output.read_exact(&mut header).ok()?;
        let size = u16::from_le_bytes([header[1], header[2]]) as usize;
        if size > 1024 {
            return None;
        }
        let mut bytes = vec![0; size];
        output.read_exact(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        match header[0] {
            0 if size == 0 => return Some(true),
            1 | 2 => {
                let answer = d.question(text, header[0] == 2)?;
                input.write_all(&(answer.len() as u16).to_le_bytes()).ok()?;
                input.write_all(answer.as_bytes()).ok()?;
            }
            3 | 4 => {
                if !d.send(Event::Message(text, header[0] == 3)) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}
fn authenticate(d: &Dialog) -> Event {
    let Ok(mut child) = Command::new("/proc/self/exe")
        .arg("--pam-worker")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Event::Disconnected;
    };
    let accepted = converse(&mut child, d) == Some(true);
    drop(child.stdin.take());
    if !accepted && d.cancelled() {
        // Give PAM time to finish failure accounting before reaping a blocked module.
        for _ in 0..30 {
            if child.try_wait().ok().flatten().is_some() {
                return Event::Failed;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
    }
    match child.wait().ok().and_then(|s| s.code()) {
        Some(0) if accepted => Event::Accepted,
        Some(1) => Event::Failed,
        _ => Event::Disconnected,
    }
}
#[derive(Default)]
struct Lock {
    current: Option<Attempt>,
    running: Arc<AtomicBool>,
}
impl Client for Lock {
    fn input(&mut self, action: Action<'_>, view: &mut View, wake: Ping) {
        if matches!(action, Action::Timeout | Action::Key(Key::Escape)) {
            self.current = None;
            view.reset();
            view.prompt = "Password".into();
            return;
        }
        if self.current.is_none() {
            if self.running.swap(true, Ordering::AcqRel) {
                view.failure("Please wait");
                return;
            }
            view.reset();
            view.prompt = "Password".into();
            let running = self.running.clone();
            self.current = Some(Attempt::start(wake, move |d| {
                let result = authenticate(d);
                running.store(false, Ordering::Release);
                result
            }));
        }
        if matches!(action, Action::Key(Key::Submit)) {
            if let Some(a) = &mut self.current {
                a.submit(view)
            }
        } else {
            edit(action, view)
        }
    }
    fn poll(&mut self, view: &mut View) -> Result<bool, &'static str> {
        let Some(event) = self.current.as_mut().and_then(|a| a.poll(view)) else {
            return Ok(false);
        };
        self.current = None;
        match event {
            Event::Accepted => return Ok(true),
            Event::Failed => view.failure("Authentication failed"),
            _ => view.failure("PAM unavailable"),
        }
        view.prompt = "Password".into();
        Ok(false)
    }
}
fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (mut config, mut ready) = (None, false);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--pam-worker") if config.is_none() && !ready && args.next().is_none() => {
                // SAFETY: isolated process, fixed ABI, no borrowed state or callbacks to Rust.
                return ExitCode::from(unsafe { ses_pam_worker() } as u8);
            }
            Some("--config") if config.is_none() => {
                let Some(p) = args.next() else {
                    return ExitCode::from(2);
                };
                config = Some(p.into())
            }
            Some("--ready") => ready = true,
            Some("--help" | "-h") => {
                println!(
                    "ses-lock [--config PATH] [--ready]\nPrint locked to stdout only after compositor confirmation with --ready."
                );
                return ExitCode::SUCCESS;
            }
            Some("--version") => {
                println!("ses-lock {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("ses-lock: see --help");
                return ExitCode::from(2);
            }
        }
    }
    let view = View {
        prompt: "Password".into(),
        ..View::default()
    };
    if let Err(e) = run(Mode::Lock { config, ready }, Box::<Lock>::default(), view) {
        eprintln!("ses-lock: {e}");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
