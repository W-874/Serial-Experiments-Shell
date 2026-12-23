//! Select a desktop source and own its subscriptions. Only one source can
//! produce a given output's title, focus and workspace identities.
mod protocols;

use super::{
    App, Generic, Interest, LoopHandle, Mode, Module, PostAction, RegistrationToken, Result,
};
use crate::{
    backend::compositor::{Compositor, Desktop, MockDesktop, Niri},
    config::Adapter,
};
use protocols::Wayland;
use serde_json::{Value, json};
use std::{
    io,
    os::unix::fs::FileTypeExt,
    path::PathBuf,
    time::{Duration, Instant},
};

enum Source {
    Mock(MockDesktop),
    Niri(Ipc),
    Wayland(Wayland),
}

pub(super) struct Feed {
    requested: Adapter,
    source: Source,
}

impl Feed {
    pub fn new(mock: bool, requested: Adapter) -> Self {
        let path = || {
            std::env::var_os("NIRI_SOCKET")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let source = if mock {
            Source::Mock(MockDesktop::default())
        } else if requested != Adapter::Wayland
            && let Some(path) = path()
            && (requested == Adapter::Niri
                || path.metadata().is_ok_and(|m| m.file_type().is_socket()))
        {
            Source::Niri(Ipc {
                client: Niri::new(path),
                token: None,
                deadline: None,
                confirmed: false,
                delay: 1,
            })
        } else {
            Source::Wayland(Wayland::default())
        };
        Self { requested, source }
    }
    pub(super) fn update_output(&mut self, output: &super::WlOutput, name: &str) {
        if let Source::Wayland(w) = &mut self.source {
            w.update_output(output, name);
        }
    }
    pub(super) fn remove_output(&mut self, output: &super::WlOutput) {
        if let Source::Wayland(w) = &mut self.source {
            w.remove_output(output);
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        match &self.source {
            Source::Niri(ipc) => ipc.deadline,
            _ => None,
        }
    }
    pub fn ipc_connected(&self) -> bool {
        matches!(&self.source,Source::Niri(ipc) if ipc.client.connected())
    }
    pub fn ipc_listening(&self) -> bool {
        matches!(&self.source,Source::Niri(ipc) if ipc.token.is_some())
    }
    pub fn diagnostics(&self) -> Value {
        match &self.source {
            Source::Mock(_) => json!({"adapter":"mock"}),
            Source::Niri(_) => json!({"adapter":"niri","connected":self.ipc_connected()}),
            Source::Wayland(feed) => feed.diagnostics(),
        }
    }
}

impl Compositor for Feed {
    fn desktop(&self, output: &str) -> Desktop {
        match &self.source {
            Source::Mock(m) => m.desktop(output),
            Source::Niri(n) => n.client.desktop(output),
            Source::Wayland(w) => w.desktop(output),
        }
    }
    fn focused_output(&self) -> Option<&str> {
        match &self.source {
            Source::Mock(m) => m.focused_output(),
            Source::Niri(n) => n.client.focused_output(),
            Source::Wayland(w) => w.focused_output(),
        }
    }
    fn focus(&mut self, output: &str, id: u64) -> io::Result<()> {
        match &mut self.source {
            Source::Mock(m) => m.focus(output, id),
            Source::Niri(n) => n.client.focus(output, id),
            Source::Wayland(w) => w.focus(output, id),
        }
    }
}

impl App {
    pub(super) fn sync_desktop(
        &mut self,
        handle: LoopHandle<'_, Self>,
        now: Instant,
    ) -> Result<()> {
        let cfg = &self.shell.cfg;
        if self.feed.requested != cfg.compositor.adapter {
            if let Source::Niri(ipc) = &mut self.feed.source {
                ipc.stop(&handle);
            }
            self.feed = Feed::new(self.shell.state().is_mock(), cfg.compositor.adapter);
            for screen in &self.screens {
                self.feed.update_output(&screen.output, &screen.name);
            }
            self.dirty = true;
        }
        if matches!(self.feed.source, Source::Mock(_)) {
            return Ok(());
        }
        if !self.dirty && self.feed.deadline().is_none_or(|at| at > now) {
            return Ok(());
        }
        let mut workspaces = false;
        let mut titles = false;
        for screen in &self.screens {
            let bar = cfg.bar_for(&screen.name);
            if bar.enable {
                workspaces |= bar.entries().any(|m| m == Module::Workspaces)
                    && cfg.on_output(&screen.name, Module::Workspaces);
                titles |= bar.entries().any(|m| m == Module::Title)
                    && cfg.on_output(&screen.name, Module::Title);
            }
        }
        let focus = self.wants_osd() && cfg.osd.output == "active";
        if let Source::Niri(ipc) = &mut self.feed.source {
            if ipc.client.request_titles(titles) {
                ipc.stop(&handle);
            }
            ipc.sync(handle, now, workspaces || titles || focus)?;
            // A stale or silent socket is not evidence of a niri desktop.
            // Only an explicitly selected or previously confirmed adapter
            // should keep retrying. Bind generic globals in the same pass.
            if self.feed.requested == Adapter::Auto
                && !ipc.confirmed
                && ipc.token.is_none()
                && ipc.deadline.is_some()
            {
                self.feed.source = Source::Wayland(Wayland::default());
                for screen in &self.screens {
                    self.feed.update_output(&screen.output, &screen.name);
                }
                self.dirty = true;
            }
        }
        if let Source::Wayland(w) = &mut self.feed.source {
            w.sync(&self.registry, &self.wl.qh, workspaces, titles, focus);
        }
        Ok(())
    }
}

struct Ipc {
    client: Niri,
    token: Option<RegistrationToken>,
    // Handshake timeout while registered, retry deadline while disconnected.
    deadline: Option<Instant>,
    confirmed: bool,
    delay: u64,
}
impl Ipc {
    fn stop(&mut self, handle: &LoopHandle<'_, App>) {
        if let Some(token) = self.token.take() {
            handle.remove(token);
        }
        self.client.disconnect();
        self.deadline = None;
        self.delay = 1;
    }
    fn disconnected(&mut self) {
        self.client.disconnect();
        self.token = None;
        self.deadline = Some(Instant::now() + Duration::from_secs(self.delay));
        self.delay = (self.delay * 2).min(60);
    }
    fn sync(&mut self, handle: LoopHandle<'_, App>, now: Instant, wanted: bool) -> Result<()> {
        if !wanted {
            if self.token.is_some() || self.deadline.is_some() {
                self.stop(&handle);
            }
            return Ok(());
        }
        if self.deadline.is_some_and(|at| at > now) {
            return Ok(());
        }
        if self.token.is_some() {
            if self.deadline.is_some()
                && let Some(token) = self.token.take()
            {
                handle.remove(token);
                self.disconnected();
            }
            return Ok(());
        }
        self.deadline = None;
        let Ok(socket) = self.client.connect() else {
            self.disconnected();
            return Ok(());
        };
        let token = handle
            .insert_source(
                Generic::new(socket, Interest::READ, Mode::Level),
                |_, fd, app| {
                    let Source::Niri(ipc) = &mut app.feed.source else {
                        return Ok(PostAction::Remove);
                    };
                    match ipc.client.read(&**fd) {
                        Ok(changed) => {
                            app.dirty |= changed;
                            if ipc.client.connected() {
                                ipc.deadline = None;
                                ipc.confirmed = true;
                                ipc.delay = 1;
                            }
                            Ok(PostAction::Continue)
                        }
                        Err(_) => {
                            ipc.disconnected();
                            app.dirty = true;
                            Ok(PostAction::Remove)
                        }
                    }
                },
            )
            .map_err(|e| e.to_string())?;
        self.token = Some(token);
        self.deadline = Some(now + Duration::from_secs(2));
        Ok(())
    }
}
