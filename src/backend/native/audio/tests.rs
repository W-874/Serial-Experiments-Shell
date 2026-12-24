use super::*;
use std::{
    env, fs,
    os::unix::{fs::DirBuilderExt, net::UnixListener},
    path::{Path, PathBuf},
    process::{Child, Command as Process, Stdio},
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};

fn request(revision: u64, command: Command) -> Request {
    Request {
        ticket: 0,
        command,
        revision,
    }
}

fn level(percent: u8) -> Command {
    Command::Set(Slider::Volume, percent)
}

fn device(id: &str, index: u32) -> Node {
    let mut volume = ChannelVolumes::default();
    volume.set(2, Volume(Volume::NORMAL.0 / 2));
    volume.get_mut()[1] = Volume(Volume::NORMAL.0 / 4);
    Node::device(index, id, Some("Same label"), volume, false).unwrap()
}

#[test]
fn command_queue_preserves_order_and_bounds() {
    let mut pending = Pending {
        settings: Settings::default(),
        requests: VecDeque::new(),
        stopping: false,
    };
    for volume in 0..=100 {
        pending.push(request(1, level(volume))).unwrap();
    }
    pending.push(request(1, Command::Mute)).unwrap();
    pending.push(request(1, level(50))).unwrap();
    pending.push(request(2, level(10))).unwrap();
    pending
        .push(request(2, Command::Set(Slider::App(0), 9)))
        .unwrap();
    assert_eq!(pending.requests.len(), 5);
    assert_eq!(pending.requests[0], request(1, level(100)));
    assert_eq!(pending.requests[1], request(1, Command::Mute));
    for _ in 5..CAPACITY {
        pending.push(request(2, Command::Mute)).unwrap();
    }
    assert!(pending.push(request(2, Command::Mute)).is_err());
    assert_eq!(pending.requests.len(), CAPACITY);
    let cancel = request(2, Command::Cancel(Module::Audio));
    pending.push(cancel).unwrap();
    assert_eq!(pending.requests.len(), 4);
    assert_eq!(pending.requests.back(), Some(&cancel));
    assert!(pending.requests.iter().take(3).all(|r| r.revision == 1));
}

#[test]
fn levels_use_the_loudest_channel_and_preserve_balance() {
    let node = device("speaker", 3);
    assert_eq!(node.percent(), 50);
    let scaled = node.scaled(90, 60).unwrap();
    assert_eq!(scaled.get()[0].0, Volume::NORMAL.0 * 60 / 100);
    assert_eq!(scaled.get()[1].0, scaled.get()[0].0 / 2);
    let mut silent = node;
    silent.channels = silent.scaled(0, 60).unwrap();
    assert_eq!(silent.percent(), 0);
    silent.channels = silent.scaled(42, 60).unwrap();
    assert_eq!(silent.percent(), 42);
    silent.channels.set(2, Volume(Volume::NORMAL.0 * 3 / 2));
    assert_eq!(silent.percent(), 150);
}

#[test]
fn topology_and_permissions_guard_every_write() {
    let mut devices = Devices {
        outputs: vec![device("A", 3), device("B", 8)],
        inputs: vec![device("C", 5)],
        apps: vec![device("D", 9)],
        defaults: (Some("B".into()), Some("C".into())),
    };
    let settings = Settings {
        panel: true,
        volume_limit: 65,
        ..Settings::default()
    };
    assert_eq!(devices.snapshot().output, Some(1));
    for command in [
        Command::Mute,
        Command::Mic,
        level(100),
        Command::SelectInput(0),
        Command::SelectOutput(0),
        Command::Set(Slider::App(0), 100),
    ] {
        assert!(matches!(
            devices.action(
                request(1, command),
                1,
                Settings {
                    read_only: true,
                    ..settings
                }
            ),
            Err(Feedback::Denied)
        ));
        assert!(matches!(
            devices.action(request(1, command), 2, settings),
            Err(Feedback::Stale)
        ));
    }
    let Action::Volume(id, volume) = devices.action(request(1, level(85)), 1, settings).unwrap()
    else {
        panic!("expected sink volume");
    };
    assert_eq!(id, "B");
    assert_eq!(volume.max().0, Volume::NORMAL.0 * 65 / 100);
    // Reordering or a new volume keeps the target valid. Reusing a name
    // with another index or an index with another name invalidates it.
    let mut a = device("A", 3);
    a.channels.set(2, Volume::NORMAL);
    assert!(!replace(&mut devices.outputs, vec![device("B", 8), a]));
    assert!(replace(
        &mut devices.outputs,
        vec![device("A", 3), device("B", 9)]
    ));
    assert!(replace(
        &mut devices.outputs,
        vec![device("A", 3), device("other", 9)]
    ));
    assert!(devices.snapshot().output.is_none());
    assert!(matches!(
        devices.action(request(1, Command::Mute), 1, settings),
        Err(Feedback::Stale)
    ));
}

#[test]
fn callbacks_release_rows_on_disconnect_and_cap_large_lists() {
    thread::spawn(|| {
        let flight = InFlight::begin().unwrap();
        assert!(InFlight::begin().is_err());
        Callback::list(ListResult::Item(()), |_| {
            assert!(InFlight::begin().is_err());
            Callback::success(false); // A recursive callback cannot replace the active result.
            None
        });
        assert!(!flight.done());
        for i in 0..MAX_ROWS + 20 {
            Callback::list(ListResult::Item(i), |index| Some(device("D", index as u32)));
        }
        Callback::list(ListResult::<()>::End, |_| None);
        Callback::success(false); // Already completed.
        let reply = flight.finish().unwrap();
        assert_eq!(reply.done, Some(true));
        assert_eq!(reply.rows.len(), MAX_ROWS);

        let unfinished = InFlight::begin().unwrap();
        Callback::list(ListResult::Item(()), |_| Some(device("D", 1)));
        drop(unfinished);
        RESPONSE.with_borrow(|slot| assert!(matches!(slot, Slot::Retired)));
        Callback::list(ListResult::Item(()), |_| panic!("disconnected"));
        assert!(InFlight::begin().is_err());
    })
    .join()
    .unwrap();
}

#[test]
fn a_retired_listener_cannot_start_another_write() {
    use crate::backend::{
        Provider,
        native::{Inbox as UiInbox, Snapshot},
    };
    let (ping, _source) = smithay_client_toolkit::reexports::calloop::ping::make_ping().unwrap();
    let inbox = Arc::new(UiInbox {
        ping,
        pending: Mutex::default(),
    });
    let epoch = revision();
    let publisher = Publisher::new(inbox.clone(), Provider::Audio, epoch, Snapshot::Audio);
    let target = Destination::Ui(publisher);
    inbox.activate(Provider::Audio, epoch);
    let mut writes = 0;
    target.issue(|| writes += 1).unwrap();
    inbox.activate(Provider::Audio, 0);
    assert_eq!(target.issue(|| writes += 1), Err(Feedback::Cancelled));
    inbox.activate(Provider::Audio, revision());
    assert_eq!(target.issue(|| writes += 1), Err(Feedback::Cancelled));
    assert_eq!(writes, 1);
}

// All protocol tests run under a new HOME and runtime directory. The server
// loads no startup script, has no hardware modules, and every client gets an
// explicit private socket. Never invoke a host-wide shutdown command.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = PathBuf::from(format!("/tmp/ses-audio-{}-{stamp}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct PrivateChild(Child);

impl Drop for PrivateChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for<T>(mut check: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + TIMEOUT;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(Instant::now() < until, "isolated test peer did not respond");
        thread::sleep(Duration::from_millis(10));
    }
}

struct Pulse {
    server: String,
    _daemon: PrivateChild,
}

impl Pulse {
    fn start(root: &Path) -> Self {
        let socket = root.join("test.sock");
        let server = format!("unix:{}", socket.display());
        let mut daemon = PrivateChild(
            Process::new("pulseaudio")
                .args([
                    "-n",
                    "--daemonize=no",
                    "--exit-idle-time=-1",
                    "--use-pid-file=no",
                    "--high-priority=no",
                    "--realtime=no",
                    "--disable-shm=yes",
                    "--log-level=error",
                    "-L",
                ])
                .arg(format!(
                    "module-native-protocol-unix socket={}",
                    socket.display()
                ))
                .env_remove("PULSE_SERVER")
                .spawn()
                .unwrap(),
        );
        wait_for(|| {
            assert!(
                daemon.0.try_wait().unwrap().is_none(),
                "private Pulse server exited"
            );
            socket.exists().then_some(())
        });
        Self {
            server,
            _daemon: daemon,
        }
    }

    fn ctl(&self, args: &[&str]) -> String {
        let output = Process::new("pactl")
            .args(["--server", &self.server])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "private pactl {:?} failed", args);
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn devices(&self) {
        for suffix in ["a", "b"] {
            self.ctl(&[
                "load-module",
                "module-null-sink",
                &format!("sink_name=out_{suffix}"),
                "channels=2",
                &format!("sink_properties=device.description=Speaker_{suffix}"),
            ]);
            self.ctl(&[
                "load-module",
                "module-null-source",
                &format!("source_name=in_{suffix}"),
                &format!("description=Mic_{suffix}"),
            ]);
        }
        self.ctl(&["set-default-sink", "out_a"]);
        self.ctl(&["set-default-source", "in_a"]);
        self.ctl(&["set-sink-volume", "out_a", "50%", "25%"]);
        self.ctl(&["set-source-volume", "in_a", "41%"]);
    }

    fn playback(&self) -> PrivateChild {
        let mut child = PrivateChild(
            Process::new("pacat")
                .args([
                    "--server",
                    &self.server,
                    "--playback",
                    "--raw",
                    "--device=out_a",
                    "--client-name=SESFixture",
                    "--stream-name=PrivateStream",
                ])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        child
            .0
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&[0; 4096])
            .unwrap();
        child
    }

    fn observe(&self, settings: Settings) -> (Worker, Events, oneshot::Receiver<Result<()>>) {
        let (tx, rx) = mpsc::channel();
        let target = Destination::Test(Box::new(move |r, data, f| {
            let _ = tx.send((r, data, f));
        }));
        let (worker, stopped) = Worker::start(settings, Some(self.server.clone()), target).unwrap();
        (worker, Events(rx), stopped)
    }
}

struct Events(mpsc::Receiver<(u64, AudioSnapshot, Feedback)>);

impl Events {
    #[track_caller]
    fn until(&self, predicate: impl Fn(&AudioSnapshot, Feedback) -> bool) -> (u64, AudioSnapshot) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let (rev, data, feedback) = self
                .0
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("missing private Pulse snapshot");
            if predicate(&data, feedback) {
                return (rev, data);
            }
        }
    }
}

fn exercise_devices() -> u64 {
    let root = Scratch::new();
    let pulse = Pulse::start(&root.0);
    let settings = Settings {
        volume_limit: 62,
        ..Settings::default()
    };
    let (worker, events, mut stopped) = pulse.observe(settings);
    let (_, empty) = events.until(|_, _| true);
    assert_eq!(empty, AudioSnapshot::default());
    pulse.devices();
    let (rev, view) = events.until(|s, _| {
        s.outputs.len() == 2 && s.inputs.len() == 2 && s.volume == 50 && s.mic_volume == 41
    });
    assert_eq!(view.outputs[view.output.unwrap()], "Speaker_a");
    assert_eq!(view.inputs[view.input.unwrap()], "Mic_a");
    assert!(view.mic_on && !view.muted);
    let dummy = pulse.ctl(&["load-module", "module-null-sink", "sink_name=auto_null"]);
    pulse.ctl(&["set-default-sink", "auto_null"]);
    let (_, disconnected) = events.until(|s, _| s.output.is_none());
    assert_eq!(disconnected.outputs, view.outputs);
    pulse.ctl(&["set-default-sink", "out_a"]);
    pulse.ctl(&["unload-module", &dummy]);
    let (new_rev, _) = events.until(|s, _| s.output == Some(0));
    assert_ne!(rev, new_rev);
    let rev = new_rev;
    pulse.ctl(&["set-sink-volume", "out_a", "40%", "20%"]);
    let (same, _) = events.until(|s, _| s.volume == 40);
    assert_eq!(same, rev);
    worker.submit(request(rev, level(95))).unwrap();
    events.until(|s, f| s.volume == 62 && f == Feedback::Success);
    let actual = pulse.ctl(&["get-sink-volume", "out_a"]);
    assert!(actual.contains("62%") && actual.contains("31%"));
    worker.submit(request(rev, Command::Mute)).unwrap();
    events.until(|s, _| s.muted);
    pulse.ctl(&["set-sink-mute", "out_a", "0"]);
    events.until(|s, _| !s.muted);
    worker.submit(request(rev, Command::Mic)).unwrap();
    events.until(|s, _| !s.mic_on);
    worker
        .submit(request(rev, Command::SelectInput(1)))
        .unwrap();
    let (mic_rev, _) = events.until(|s, _| s.input == Some(1));
    assert_ne!(mic_rev, rev);
    assert_eq!(pulse.ctl(&["get-default-source"]), "in_b");
    worker.submit(request(rev, Command::Mic)).unwrap();
    events.until(|s, f| s.mic_on && f == Feedback::Stale);
    worker
        .submit(request(mic_rev, Command::SelectOutput(1)))
        .unwrap();
    events.until(|s, _| s.output == Some(1));
    assert_eq!(pulse.ctl(&["get-default-sink"]), "out_b");
    pulse.ctl(&["set-default-sink", "out_a"]);
    let (rev, _) = events.until(|s, _| s.output == Some(0));
    for target in 1..=43 {
        worker.submit(request(rev, level(target))).unwrap();
    }
    events.until(|s, f| s.volume == 43 && f == Feedback::Success);
    let stream = pulse.playback();
    worker
        .configure(Settings {
            panel: true,
            ..settings
        })
        .unwrap();
    let (app_rev, view) = events.until(|s, _| s.apps.len() == 1);
    assert_eq!(view.apps[0].0, "SESFixture");
    worker
        .submit(request(app_rev, Command::Set(Slider::App(0), 29)))
        .unwrap();
    events.until(|s, _| s.apps.first().is_some_and(|app| app.1 == 29));
    worker.configure(settings).unwrap();
    events.until(|s, _| s.apps.is_empty());
    drop(stream);
    let extra = pulse.ctl(&["load-module", "module-null-sink", "sink_name=extra"]);
    let (added, _) = events.until(|s, _| s.outputs.len() == 3);
    pulse.ctl(&["unload-module", &extra]);
    let (removed, _) = events.until(|s, _| s.outputs.len() == 2);
    assert_ne!(added, removed);
    worker
        .submit(request(added, Command::SelectOutput(2)))
        .unwrap();
    events.until(|_, f| f == Feedback::Stale);
    worker
        .configure(Settings {
            resume: 1,
            ..settings
        })
        .unwrap();
    let (resumed, _) = events.until(|_, f| f == Feedback::Idle);
    assert_ne!(resumed, removed);
    drop(pulse);
    assert!(wait_for(|| stopped.try_recv().ok()).is_err());
    resumed
}

fn exercise_drain(pulse: &Pulse) {
    let server = pulse.server.clone();
    thread::spawn(move || {
        let inbox = Inbox::new(Settings::default());
        let mainloop = Mainloop::new().unwrap();
        let context = Context::new(&mainloop, "SES test").unwrap();
        let mut session = Session {
            context,
            mainloop,
            inbox: &inbox,
            closed: Rc::new(Cell::new(false)),
            dirty: Rc::new(Cell::new(Mask::NULL)),
        };
        session
            .context
            .connect(Some(&server), FlagSet::NOAUTOSPAWN, None)
            .unwrap();
        session.wait(|ctx| ctx.get_state() == State::Ready).unwrap();

        // Stop after sending a real list request and before dispatching any
        // response. The final EOL callback should run on the healthy peer.
        let flight = InFlight::begin().unwrap();
        session.context.introspect().get_sink_info_list(|item| {
            Callback::list(item, |s| Some(device("private", s.index)));
        });
        assert!(!flight.done());
        inbox.lock().unwrap().stopping = true;
        assert_eq!(session.wait(|_| flight.done()), Err(Feedback::Cancelled));
        assert_eq!(flight.finish().unwrap().rows.len(), 2);
        assert!(matches!(
            session.query(|_| panic!("query after stop")),
            Err(Feedback::Cancelled)
        ));

        // A peer that never completes cannot impose the ordinary 4s timeout.
        let start = Instant::now();
        assert_eq!(session.wait(|_| false), Err(Feedback::Timeout));
        assert!(start.elapsed() < Duration::from_secs(1));
    })
    .join()
    .unwrap();
}

fn exercise_restart_and_shutdown(previous: u64) {
    let root = Scratch::new();
    let pulse = Pulse::start(&root.0);
    pulse.devices();
    exercise_drain(&pulse);
    let (worker, events, _) = pulse.observe(Settings {
        volume_limit: 100,
        ..Settings::default()
    });
    let (rev, _) = events.until(|s, _| s.volume == 50);
    assert_ne!(rev, previous);
    worker.submit(request(previous, level(10))).unwrap();
    events.until(|s, f| f == Feedback::Stale && s.volume == 50);
    drop(worker);
    let (worker, events, _) = pulse.observe(Settings {
        read_only: true,
        ..Settings::default()
    });
    let (rev, _) = events.until(|_, _| true);
    worker.submit(request(rev, Command::Mute)).unwrap();
    events.until(|s, f| !s.muted && f == Feedback::Denied);
    assert_eq!(pulse.ctl(&["get-sink-mute", "out_a"]), "Mute: no");
    drop(worker);
    drop(pulse);

    let path = root.0.join("silent.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let target = Destination::Test(Box::new(|_, _, _| panic!("silent peer published a device")));
    let (worker, _) = Worker::start(
        Settings::default(),
        Some(format!("unix:{}", path.display())),
        target,
    )
    .unwrap();
    let _peer = wait_for(|| listener.accept().ok());
    let before = Instant::now();
    drop(worker);
    assert!(before.elapsed() < Duration::from_secs(1));
}

#[test]
#[ignore = "requires the private PulseAudio server from nix develop .#test"]
fn private_pulse_server() {
    // Re-exec this test to isolate the Pulse client's configuration and cookie
    // without mutating global process environment in a multi-threaded harness.
    if let Some(child_dir) = env::var_os("SES_AUDIO_CHILD") {
        let child_dir = PathBuf::from(child_dir);
        assert_eq!(env::current_dir().unwrap(), child_dir);
        assert_eq!(env::var_os("HOME").as_deref(), Some(child_dir.as_os_str()));
        assert!(child_dir.to_string_lossy().starts_with("/tmp/ses-audio-"));
        exercise_restart_and_shutdown(exercise_devices());
        fs::File::create_new(child_dir.join("passed")).unwrap();
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0;
    let bus = format!("unix:path={}/no-bus", root.display());
    let test = concat!(module_path!(), "::private_pulse_server")
        .split_once("::")
        .unwrap()
        .1;
    let mut child = Process::new(env::current_exe().unwrap());
    child
        .env_clear()
        .env("SES_AUDIO_CHILD", root)
        .env("PATH", env::var_os("PATH").unwrap())
        .env("HOME", root)
        .env("XDG_RUNTIME_DIR", root)
        .env("XDG_CONFIG_HOME", root)
        .env("PULSE_RUNTIME_PATH", root.join("runtime"))
        .env("PULSE_STATE_PATH", root.join("state"))
        .env("PULSE_COOKIE", root.join("cookie"))
        .env(
            "PULSE_SERVER",
            format!("unix:{}/no-default-server", root.display()),
        )
        .env("DBUS_SYSTEM_BUS_ADDRESS", &bus)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus)
        .current_dir(root)
        .args(["--exact", test, "--ignored", "--nocapture"]);
    if let Some(path) = env::var_os("LD_LIBRARY_PATH") {
        child.env("LD_LIBRARY_PATH", path);
    }
    assert!(child.status().unwrap().success());
    assert!(root.join("passed").exists());
}

#[test]
fn external_gain_can_step_down_but_not_up_after_a_route_change() {
    let mut output = device("A", 3);
    output.channels.set(2, Volume(Volume::NORMAL.0 * 90 / 100));
    let mut devices = Devices {
        outputs: vec![output],
        defaults: (Some("A".into()), None),
        ..Default::default()
    };
    let settings = Settings {
        volume_limit: 60,
        ..Settings::default()
    };
    let down = || request(4, Command::Lower(Slider::Volume, 85));
    let Action::Volume(_, result) = devices.action(down(), 4, settings).unwrap() else {
        panic!()
    };
    assert_eq!(result.max().0, Volume::NORMAL.0 * 85 / 100);
    assert!(matches!(
        devices.action(down(), 5, settings),
        Err(Feedback::Stale)
    ));
    devices.outputs[0]
        .channels
        .set(2, Volume(Volume::NORMAL.0 / 2));
    assert!(matches!(
        devices.action(down(), 4, settings),
        Err(Feedback::Stale)
    ));
}

#[test]
fn stale_server_defaults_cannot_keep_an_unplugged_device_alive() {
    let mut devices = Devices {
        defaults: (Some("speaker".into()), Some("mic".into())),
        outputs: vec![device("speaker", 1)],
        inputs: vec![device("mic", 2)],
        ..Default::default()
    };
    assert_eq!(devices.snapshot().mic_volume, 50);
    assert_eq!(devices.snapshot().volume, 50);
    assert!(replace(&mut devices.outputs, vec![device("headset", 3)]));
    assert!(replace(&mut devices.inputs, vec![]));
    let unplugged = devices.snapshot();
    assert_eq!((unplugged.output, unplugged.input), (None, None));
    assert!(unplugged.inputs.is_empty());
    assert!(!unplugged.mic_on);
    assert_eq!((unplugged.volume, unplugged.mic_volume), (0, 0));
    devices.defaults.0 = Some("headset".into());
    assert_eq!(devices.snapshot().output, Some(0));
    assert_eq!(devices.snapshot().volume, 50);
}

#[test]
fn a_headphone_jack_switch_refreshes_the_existing_sink() {
    assert!(headphones(Some("headset"), None));
    assert!(!headphones(Some("internal"), Some("analog-output-speaker")));
    let mut outputs = vec![device("analog", 1)];
    let mut plugged = device("analog", 1);
    plugged.headphones = headphones(Some("internal"), Some("analog-output-headphones"));
    assert!(replace(&mut outputs, vec![plugged]));
    assert!(outputs[0].headphones);
}
