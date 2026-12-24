//! Only ext-session-lock may own a lock. A greeter is an ordinary xdg window.
use super::*;
use chrono::Timelike;
use sctk::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{EventLoop, ping::make_ping},
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    session_lock::{
        SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface,
        SessionLockSurfaceConfigure,
    },
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use ses::{
    backend::Artwork,
    render::{Renderer, scale_rect},
    wayland::Buffers,
};
use smithay_client_toolkit as sctk;
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    globals::registry_queue_init,
    protocol::{
        wl_keyboard::WlKeyboard,
        wl_output::{Transform, WlOutput},
        wl_pointer::WlPointer,
        wl_seat::WlSeat,
        wl_shm::Format,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
type Q = QueueHandle<App>;
pub enum Mode {
    Lock {
        config: Option<PathBuf>,
        ready: bool,
    },
    Greeter {
        config: Box<Config>,
        image: Option<PathBuf>,
    },
}
struct Screen {
    wl: WlSurface,
    output: Option<WlOutput>,
    _role: Option<SessionLockSurface>,
    size: (u32, u32),
    scale: u32,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    buffers: Option<Buffers>,
    pixels: Rect,
    frame: bool,
    dirty: bool,
    covered: bool,
    requested: bool,
    wall: Option<Artwork>,
}
impl Drop for Screen {
    fn drop(&mut self) {
        if let Some(f) = self.fractional.take() {
            f.destroy()
        }
        if let Some(v) = self.viewport.take() {
            v.destroy()
        }
    }
}
struct App {
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    compositor: CompositorState,
    shm: Shm,
    vp: Option<WpViewporter>,
    frac: Option<WpFractionalScaleManagerV1>,
    keyboards: Vec<(WlSeat, WlKeyboard)>,
    pointers: Vec<(WlSeat, WlPointer)>,
    mods: Modifiers,
    lock: Option<SessionLock>,
    window: Option<Window>,
    confirmed: bool,
    failed: bool,
    screens: Vec<Screen>,
    active: Option<WlSurface>,
    view: View,
    wake: Ping,
    client: Box<dyn Client>,
    deadline: Option<Duration>,
    timeout: Duration,
    dirty: bool,
}
fn now() -> Duration {
    let ts = rustix::time::clock_gettime(rustix::time::ClockId::Boottime);
    Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}
fn protect() -> Result<(), String> {
    use rustix::process::*;
    if getuid() != geteuid() || getuid().is_root() {
        return Err("requires a non-root account without setuid".into());
    }
    setrlimit(
        Resource::Core,
        Rlimit {
            current: Some(0),
            maximum: Some(0),
        },
    )
    .map_err(|_| "cannot disable core dumps")?;
    set_dumpable_behavior(DumpableBehavior::NotDumpable)
        .map_err(|_| "cannot disable core dumps".into())
}
struct Ignore;
impl<I: Proxy> Dispatch2<I, App> for Ignore {
    fn event(&self, _: &mut App, _: &I, _: I::Event, _: &Connection, _: &Q) {}
}
struct Scale(WlSurface);
impl Dispatch2<WpFractionalScaleV1, App> for Scale {
    fn event(
        &self,
        a: &mut App,
        _: &WpFractionalScaleV1,
        e: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &Q,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e
            && let Some(s) = a.screen(&self.0)
        {
            s.scale = scale.clamp(60, 960);
            s.dirty = true;
        }
    }
}
impl App {
    fn screen(&mut self, w: &WlSurface) -> Option<&mut Screen> {
        self.screens.iter_mut().find(|s| s.wl == *w)
    }
    fn add(
        &mut self,
        wl: WlSurface,
        output: Option<WlOutput>,
        role: Option<SessionLockSurface>,
        q: &Q,
    ) {
        let viewport = self.vp.as_ref().map(|v| v.get_viewport(&wl, q, Ignore));
        let fractional = viewport
            .as_ref()
            .and(self.frac.as_ref())
            .map(|f| f.get_fractional_scale(&wl, q, Scale(wl.clone())));
        if self.active.is_none() {
            self.active = Some(wl.clone())
        }
        self.screens.push(Screen {
            wl,
            output,
            _role: role,
            size: (0, 0),
            scale: 120,
            viewport,
            fractional,
            buffers: None,
            pixels: Rect::new(0, 0, 0, 0),
            frame: false,
            dirty: true,
            covered: false,
            requested: false,
            wall: None,
        });
    }
    fn cover(&mut self, out: WlOutput, q: &Q) {
        if self.screens.iter().any(|s| s.output.as_ref() == Some(&out)) {
            return;
        }
        if let Some(lock) = &self.lock {
            let role = lock.create_lock_surface(self.compositor.create_surface(q), &out, q);
            self.add(role.wl_surface().clone(), Some(out), Some(role), q);
        }
    }
    fn focus(&mut self, w: &WlSurface) {
        if self.active.as_ref() != Some(w) && self.screen(w).is_some() {
            self.active = Some(w.clone());
            self.dirty = true
        }
    }
    fn expire(&mut self) {
        if self.deadline.is_some_and(|t| t <= now()) {
            self.deadline = None;
            self.client
                .input(Action::Timeout, &mut self.view, self.wake.clone());
            self.dirty = true;
        }
    }
    fn input(&mut self, action: Action<'_>) {
        if !self.confirmed || self.failed {
            return;
        }
        self.expire();
        self.deadline = Some(now() + self.timeout);
        self.client.input(action, &mut self.view, self.wake.clone());
        self.dirty = true;
    }
}
impl Screen {
    fn paint(
        &mut self,
        shm: &Shm,
        q: &Q,
        frame: Option<(&mut Renderer, Scene)>,
    ) -> Result<(), String> {
        let (w, h) = self.size;
        if w == 0 || h == 0 || w > 32768 || h > 32768 {
            return Err("invalid output dimensions".into());
        }
        let mut scale = self.scale as f32 / 120.;
        if self.viewport.is_some() {
            while w as f32 * h as f32 * scale * scale > 20_000_000. && scale > 0.5 {
                scale = (scale * 0.75).max(0.5)
            }
        }
        let size = scale_rect(Rect::new(0, 0, w as i32, h as i32), scale);
        if size.w < 1 || size.h < 1 || i64::from(size.w) * i64::from(size.h) > 32 * 1024 * 1024 {
            return Err("output exceeds buffer budget".into());
        }
        if let Some(v) = &self.viewport {
            v.set_destination(w as i32, h as i32)
        } else if self.wl.version() >= 3 {
            self.wl.set_buffer_scale(scale as i32)
        }
        if self.pixels != size {
            self.pixels = size;
            self.buffers = None
        }
        if let Some((r, scene)) = frame {
            if self.buffers.is_none() {
                self.buffers = Some(Buffers::new(shm, size)?)
            }
            if self
                .buffers
                .as_mut()
                .unwrap()
                .render(r, &self.wl, scene, scale)?
                .is_none()
            {
                return Ok(());
            }
            if !self.frame {
                self.wl.frame(q, FrameCallbackData(self.wl.clone()));
                self.frame = true;
            }
        } else {
            self.buffers = None;
            // First configure must never wait on fonts, images or authentication.
            let mut pool = SlotPool::new((size.w * size.h * 4) as usize, shm)
                .map_err(|_| "cannot allocate cover")?;
            let (buf, data) = pool
                .create_buffer(size.w, size.h, size.w * 4, Format::Xrgb8888)
                .map_err(|_| "cannot create cover")?;
            data.fill(0);
            buf.attach_to(&self.wl).map_err(|_| "cover busy")?;
        }
        self.wl.damage(0, 0, i32::MAX, i32::MAX);
        self.wl.commit();
        self.covered = true;
        Ok(())
    }
}
impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers![OutputState, SeatState];
}
impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, q: &Q, o: WlOutput) {
        self.cover(o, q)
    }
    fn update_output(&mut self, _: &Connection, _: &Q, o: WlOutput) {
        for s in &mut self.screens {
            if s.output.as_ref() == Some(&o) {
                s.requested = false;
                s.dirty = true
            }
        }
    }
    fn output_destroyed(&mut self, _: &Connection, _: &Q, o: WlOutput) {
        self.screens.retain(|s| s.output.as_ref() != Some(&o));
        if !self
            .screens
            .iter()
            .any(|s| self.active.as_ref() == Some(&s.wl))
        {
            self.active = self.screens.first().map(|s| s.wl.clone());
            self.dirty = true;
        }
    }
}
impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &Q, w: &WlSurface, factor: i32) {
        if let Some(s) = self.screen(w)
            && s.fractional.is_none()
        {
            s.scale = factor.clamp(1, 8) as u32 * 120;
            s.dirty = true;
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &Q, w: &WlSurface, _: u32) {
        if let Some(s) = self.screen(w) {
            s.frame = false
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: &WlOutput) {}
}
impl SessionLockHandler for App {
    fn locked(&mut self, _: &Connection, _: &Q, _: SessionLock) {
        self.confirmed = true;
        self.dirty = true;
    }
    fn finished(&mut self, _: &Connection, _: &Q, _: SessionLock) {
        self.confirmed = false;
        self.failed = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &Q,
        role: SessionLockSurface,
        c: SessionLockSurfaceConfigure,
        _: u32,
    ) {
        if let Some(s) = self.screen(role.wl_surface()) {
            s.size = c.new_size;
            s.dirty = true;
            s.frame = false;
            s.covered = false;
        }
    }
}
impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &Q, _: &Window) {
        self.failed = true;
    }
    fn configure(&mut self, _: &Connection, _: &Q, w: &Window, c: WindowConfigure, _: u32) {
        if let Some(s) = self.screen(w.wl_surface()) {
            s.size = (
                c.new_size.0.map_or(1024, |v| v.get()),
                c.new_size.1.map_or(768, |v| v.get()),
            );
            s.dirty = true;
            s.frame = false;
            s.covered = false;
        }
    }
}
impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &Q, _: WlSeat) {}
    fn remove_seat(&mut self, c: &Connection, q: &Q, s: WlSeat) {
        self.remove_capability(c, q, s.clone(), Capability::Keyboard);
        self.remove_capability(c, q, s, Capability::Pointer);
    }
    fn new_capability(&mut self, _: &Connection, q: &Q, s: WlSeat, c: Capability) {
        if c == Capability::Keyboard
            && let Ok(k) = self.seats.get_keyboard(q, &s, None)
        {
            self.keyboards.push((s.clone(), k))
        }
        if c == Capability::Pointer
            && let Ok(p) = self.seats.get_pointer(q, &s)
        {
            self.pointers.push((s, p))
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &Q, s: WlSeat, c: Capability) {
        if c == Capability::Keyboard {
            self.keyboards.retain(|(seat, k)| {
                if *seat == s && k.version() >= 3 {
                    k.release()
                }
                *seat != s
            })
        }
        if c == Capability::Pointer {
            self.pointers.retain(|(seat, p)| {
                if *seat == s && p.version() >= 3 {
                    p.release()
                }
                *seat != s
            })
        }
    }
}
impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &Q,
        _: &WlKeyboard,
        w: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.focus(w)
    }
    fn leave(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: &WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: u32, mut e: KeyEvent) {
        let text = e.utf8.take().map(Zeroizing::new);
        let key = match e.keysym {
            Keysym::Escape => Key::Escape,
            Keysym::Return | Keysym::KP_Enter => Key::Submit,
            Keysym::BackSpace => Key::Backspace,
            Keysym::Delete => Key::Delete,
            Keysym::Left => Key::Left,
            Keysym::Right => Key::Right,
            Keysym::Home => Key::Home,
            Keysym::End => Key::End,
            Keysym::F2 => Key::Sessions,
            Keysym::Up => Key::Previous,
            Keysym::Down => Key::Next,
            Keysym::Tab => Key::Reveal,
            _ => {
                if !self.mods.ctrl
                    && !self.mods.logo
                    && !self.mods.alt
                    && let Some(s) = text
                    && !s.is_empty()
                    && !s.chars().any(char::is_control)
                {
                    self.input(Action::Text(&s));
                }
                return;
            }
        };
        self.input(Action::Key(key))
    }
    fn repeat_key(&mut self, c: &Connection, q: &Q, k: &WlKeyboard, s: u32, e: KeyEvent) {
        if matches!(
            e.keysym,
            Keysym::BackSpace | Keysym::Delete | Keysym::Left | Keysym::Right
        ) {
            self.press_key(c, q, k, s, e)
        }
    }
    fn release_key(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &Q,
        _: &WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        if self.view.caps != m.caps_lock {
            self.view.caps = m.caps_lock;
            self.dirty = true
        }
        self.mods = m;
    }
}
impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &Q, _: &WlPointer, events: &[PointerEvent]) {
        for e in events {
            if matches!(e.kind, PointerEventKind::Press { button: 0x110, .. }) {
                self.focus(&e.surface);
                self.input(Action::Key(Key::Reveal))
            }
        }
    }
}
sctk::delegate_registry!(App);
sctk::delegate_dispatch2!(App);
// Compatible with Type=notify. Ignore a missing supervisor in normal use.
fn notify_ready() -> std::io::Result<()> {
    use std::os::{
        linux::net::SocketAddrExt,
        unix::{
            ffi::OsStrExt,
            net::{SocketAddr, UnixDatagram},
        },
    };
    let Some(path) = std::env::var_os("NOTIFY_SOCKET") else {
        return Ok(());
    };
    let addr = if let Some(name) = path.as_bytes().strip_prefix(b"@") {
        SocketAddr::from_abstract_name(name)?
    } else if path.as_bytes().starts_with(b"/") {
        SocketAddr::from_pathname(path)?
    } else {
        return Err(std::io::ErrorKind::InvalidInput.into());
    };
    let socket = UnixDatagram::unbound()?;
    socket.set_nonblocking(true)?;
    socket.send_to_addr(b"READY=1", &addr)?;
    Ok(())
}
fn settings(path: Option<PathBuf>) -> Config {
    let Some(path) = path.or_else(Config::default_path) else {
        return Config::default();
    };
    let Ok(mut c) = Config::read(&path, true, true) else {
        eprintln!("ses-lock: invalid configuration, using built-in appearance");
        return Config::default();
    };
    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    fn join(c: &mut Config, dir: &std::path::Path) {
        if let Some(i) = &mut c.wallpaper.image {
            *i = dir.join(&*i)
        }
        for o in c.outputs.values_mut() {
            if let Some(i) = o.wallpaper.as_mut().and_then(|v| v.image.as_mut()) {
                *i = dir.join(&*i)
            }
        }
    }
    join(&mut c, dir);
    for s in c.resolved.screens.values_mut() {
        join(s, dir)
    }
    c
}
pub fn run(mode: Mode, client: Box<dyn Client>, view: View) -> Result<(), String> {
    protect()?;
    let conn = Connection::connect_to_env().map_err(|_| "cannot connect to Wayland")?;
    let (globals, queue) =
        registry_queue_init::<App>(&conn).map_err(|_| "Wayland registry unavailable")?;
    let q = queue.handle();
    let mut el: EventLoop<App> = EventLoop::try_new().map_err(|_| "cannot create event loop")?;
    let (wake, ping) = make_ping().map_err(|_| "cannot create event channel")?;
    el.handle()
        .insert_source(ping, |_, _, a| a.dirty = true)
        .map_err(|_| "cannot register wakeup")?;
    let compositor = CompositorState::bind(&globals, &q).map_err(|_| "no compositor")?;
    let shm = Shm::bind(&globals, &q).map_err(|_| "no shared memory")?;
    let greeter = matches!(mode, Mode::Greeter { .. });
    let lock = if greeter {
        None
    } else {
        Some(
            SessionLockState::new(&globals, &q)
                .lock(&q)
                .map_err(|_| "ext-session-lock-v1 unavailable")?,
        )
    };
    let mut a = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &q),
        seats: SeatState::new(&globals, &q),
        compositor,
        shm,
        lock,
        confirmed: greeter,
        failed: false,
        vp: globals.bind(&q, 1..=1, Ignore).ok(),
        frac: globals.bind(&q, 1..=1, Ignore).ok(),
        window: None,
        keyboards: vec![],
        pointers: vec![],
        mods: Modifiers::default(),
        screens: vec![],
        active: None,
        view,
        wake,
        client,
        deadline: None,
        timeout: Duration::from_secs(30),
        dirty: true,
    };
    let _shell = if greeter {
        let shell = XdgShell::bind(&globals, &q).map_err(|_| "xdg shell unavailable")?;
        let window =
            shell.create_window(a.compositor.create_surface(&q), WindowDecorations::None, &q);
        window.set_app_id("ses-greeter");
        window.set_fullscreen(None);
        a.add(window.wl_surface().clone(), None, None, &q);
        window.commit();
        a.window = Some(window);
        Some(shell)
    } else {
        for out in a.outputs.outputs().collect::<Vec<_>>() {
            a.cover(out, &q)
        }
        None
    };
    WaylandSource::new(conn.clone(), queue)
        .insert(el.handle())
        .map_err(|_| "cannot register Wayland")?;
    conn.flush().map_err(|_| "cannot submit Wayland request")?;
    let (jobs, requests) = mpsc::sync_channel::<(WlSurface, String)>(16);
    let (tx, rx) = mpsc::channel();
    let ping = a.wake.clone();
    let signal = matches!(mode, Mode::Lock { ready: true, .. });
    let (config_tx, config_rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("ses-background".into())
        .spawn(move || {
            let (c, login) = match mode {
                Mode::Lock { config, .. } => (Arc::new(settings(config)), None),
                Mode::Greeter { config, image } => (Arc::from(config), Some(image)),
            };
            let _ = config_tx.send(c.clone());
            ping.ping();
            let mut cache = background::Cache::default();
            while let Ok((surface, name)) = requests.recv() {
                let path = login.clone().unwrap_or_else(|| {
                    ses::wallpaper::effective(&c, &name, |p| p.is_file()).and_then(|w| w.image)
                });
                let art = path.and_then(|p| cache.get(&p, &c));
                if tx.send((surface, art)).is_err() {
                    break;
                }
                ping.ping()
            }
        })
        .map_err(|_| "cannot create appearance worker")?;
    let mut config = Arc::new(Config::default());
    let mut loaded = false;
    let mut render = None;
    let mut last = String::new();
    let mut last_date = String::new();
    let mut announced = false;
    let started = Instant::now();
    let mut delay = Duration::ZERO;
    loop {
        el.dispatch(delay, &mut a)
            .map_err(|_| "Wayland dispatch failed")?;
        if a.failed {
            return Err("session lock refused, revoked or greeter closed".into());
        }
        if !a.confirmed && started.elapsed() > Duration::from_secs(15) {
            return Err("session lock confirmation timed out".into());
        }
        for s in &mut a.screens {
            if s.size != (0, 0) && !s.covered {
                s.paint(&a.shm, &q, None)?;
            }
        }
        conn.flush().map_err(|_| "Wayland disconnected")?;
        if !a.confirmed {
            delay = Duration::from_millis(500);
            continue;
        }
        if !announced {
            announced = true;
            if !greeter && notify_ready().is_err() {
                eprintln!("ses-lock: failed to notify supervisor")
            }
            if signal {
                use std::io::Write;
                let _ = writeln!(std::io::stdout().lock(), "locked");
            }
        }
        if let Ok(c) = config_rx.try_recv() {
            loaded = true;
            config = c;
            let timeout = Duration::from_secs(config.resolved.authentication.input.timeout.into());
            if let Some(t) = a.deadline.as_mut() {
                *t = t.saturating_sub(a.timeout) + timeout
            }
            a.timeout = timeout;
            render = renderer(&config.theme);
            a.dirty = true;
        }
        if !loaded && started.elapsed() > Duration::from_secs(2) {
            loaded = true;
            render = renderer(&config.theme);
            a.dirty = true
        }
        while let Ok((surface, art)) = rx.try_recv() {
            if let Some(s) = a.screen(&surface) {
                s.wall = art;
                s.dirty = true;
            }
        }
        a.expire();
        if a.client.poll(&mut a.view)? {
            a.view.reset();
            if let Some(lock) = &a.lock {
                if !lock.is_locked() {
                    return Err("lock no longer active".into());
                }
                lock.unlock();
                conn.roundtrip()
                    .map_err(|_| "unlock not confirmed by display roundtrip")?;
            }
            return Ok(());
        }
        let clock = &config.resolved.authentication.clock;
        let t = chrono::Local::now();
        let time = t.format(&clock.format).to_string();
        let date = t.format("%Y-%m-%d").to_string();
        if time != last || (clock.show_date && date != last_date) {
            last_date.clone_from(&date);
            last = time;
            a.dirty = true
        }
        for s in &mut a.screens {
            if !s.requested {
                let name = s
                    .output
                    .as_ref()
                    .and_then(|o| a.outputs.info(o))
                    .and_then(|v| v.name)
                    .unwrap_or_default();
                s.requested = jobs.try_send((s.wl.clone(), name)).is_ok();
            }
            s.dirty |= a.dirty;
            if !s.dirty || s.frame || !s.covered {
                continue;
            }
            let (w, h) = s.size;
            if let Some(r) = &mut render {
                let mut scene = a.view.scene(
                    &config,
                    w as i32,
                    h as i32,
                    a.active.as_ref() == Some(&s.wl),
                    &last,
                    &date,
                );
                if let Some(art) = s.wall.clone() {
                    scene.backdrop(art)
                }
                s.paint(&a.shm, &q, Some((r, scene)))?;
            }
            s.dirty = false;
        }
        a.dirty = false;
        let secs = if clock.seconds { 1 } else { 60 - t.second() };
        delay = Duration::from_millis(u64::from(secs * 1000 - t.timestamp_subsec_millis()));
        if !loaded {
            delay = delay.min(Duration::from_secs(1))
        }
        if let Some(at) = a.deadline {
            delay = delay
                .min(at.saturating_sub(now()))
                .min(Duration::from_secs(1))
        }
    }
}
