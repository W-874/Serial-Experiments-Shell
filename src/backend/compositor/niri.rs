//! Optional compositor-specific IPC. No JSON type escapes this adapter.
use super::{Compositor, Desktop, Workspace};
use rustix::net::{self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

// Only the public JSON fields used in the Bar are decoded. Other fields
// (including geometry, window layout and backend additions) are skipped by
// serde. See manual/development/provenance.md for the tested protocol and licensing decision.
#[derive(Deserialize)]
struct WorkspaceState {
    id: u64,
    output: Option<String>,
    idx: u32,
    name: Option<String>,
    is_active: bool,
    is_focused: bool,
    #[serde(default)]
    is_urgent: bool,
    active_window_id: Option<u64>,
}

#[derive(Deserialize)]
struct WindowLabel {
    id: u64,
    title: Option<String>,
    app_id: Option<String>,
}

#[derive(Deserialize)]
enum Event {
    WorkspacesChanged {
        workspaces: Vec<WorkspaceState>,
    },
    WorkspaceActivated {
        id: u64,
        focused: bool,
    },
    WorkspaceActiveWindowChanged {
        workspace_id: u64,
        active_window_id: Option<u64>,
    },
    WorkspaceUrgencyChanged {
        id: u64,
        urgent: bool,
    },
    WindowsChanged {
        windows: Vec<WindowLabel>,
    },
    WindowOpenedOrChanged {
        window: WindowLabel,
    },
    WindowClosed {
        id: u64,
    },
}

#[derive(Default)]
pub struct Niri {
    path: PathBuf,
    workspaces: Vec<WorkspaceState>,
    titles: HashMap<u64, String>,
    workspaces_only: bool,
    handshake: bool,
    partial: Vec<u8>,
}

fn request(path: &Path, request: Value) -> io::Result<UnixStream> {
    // Nonblocking even when the compositor is restarting with a full accept queue.
    let fd = net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    net::connect(&fd, &SocketAddrUnix::new(path)?)?;
    let mut stream = UnixStream::from(fd);
    let mut line = serde_json::to_vec(&request)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    Ok(stream)
}

fn title(window: WindowLabel) -> (u64, String) {
    let raw = window
        .title
        .filter(|s| !s.is_empty())
        .or(window.app_id)
        .unwrap_or_default();
    (window.id, crate::backend::label(&raw))
}

impl Niri {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            ..Self::default()
        }
    }
    /// The event stream cannot select event types. Forget labels when the
    /// last consumer leaves. Regaining one needs a fresh window snapshot.
    pub(crate) fn request_titles(&mut self, enabled: bool) -> bool {
        let refresh = self.workspaces_only && enabled && self.handshake;
        if !enabled && !self.workspaces_only {
            self.titles = HashMap::new();
        }
        self.workspaces_only = !enabled;
        refresh
    }
    pub fn connected(&self) -> bool {
        self.handshake
    }
    pub fn connect(&mut self) -> io::Result<UnixStream> {
        self.disconnect();
        request(&self.path, json!("EventStream"))
    }
    pub fn disconnect(&mut self) {
        self.workspaces.clear();
        self.titles.clear();
        self.handshake = false;
        self.partial = Vec::new();
    }
    pub fn read(&mut self, mut stream: impl Read) -> io::Result<bool> {
        let mut buf = [0u8; 16384];
        let mut changed = false;
        // A bounded drain gives Wayland input a chance to run during a burst.
        for _ in 0..16 {
            let count = match stream.read(&mut buf) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            };
            changed |= self.feed(&buf[..count])?;
        }
        Ok(changed)
    }

    fn feed(&mut self, buf: &[u8]) -> io::Result<bool> {
        let mut changed = false;
        for part in buf.split_inclusive(|&b| b == b'\n') {
            if self.partial.len() + part.len() > 4 * 1024 * 1024 {
                return Err(io::Error::other("niri event exceeded 4 MiB"));
            }
            self.partial.extend_from_slice(part);
            if part.ends_with(b"\n") {
                if self.handshake {
                    // Unknown event types from another niri release are harmless.
                    if let Ok(event) = serde_json::from_slice::<Event>(&self.partial) {
                        changed |= self.apply(event);
                    }
                } else {
                    let reply = serde_json::from_slice::<Value>(&self.partial)?;
                    if reply.get("Ok").and_then(Value::as_str) != Some("Handled") {
                        return Err(io::Error::other("niri declined the event stream"));
                    }
                    self.handshake = true;
                }
                self.partial.clear();
                if self.partial.capacity() > 65536 {
                    self.partial.shrink_to(4096);
                }
            }
        }
        Ok(changed)
    }
    // Events for unrelated clients and changing window layouts never trigger a redraw.
    fn apply(&mut self, event: Event) -> bool {
        if self.workspaces_only
            && matches!(
                &event,
                Event::WorkspaceActiveWindowChanged { .. }
                    | Event::WindowsChanged { .. }
                    | Event::WindowOpenedOrChanged { .. }
                    | Event::WindowClosed { .. }
            )
        {
            return false;
        }
        match event {
            Event::WorkspacesChanged { mut workspaces } => {
                for ws in &mut workspaces {
                    ws.name = ws
                        .name
                        .as_deref()
                        .map(crate::backend::label)
                        .filter(|name| !name.is_empty());
                }
                workspaces.sort_by_key(|ws| ws.idx);
                self.workspaces = workspaces;
            }
            Event::WorkspaceActivated { id, focused } => {
                let Some(ws) = self.workspaces.iter().find(|w| w.id == id) else {
                    return false;
                };
                let output = ws.output.clone();
                for w in &mut self.workspaces {
                    if w.output == output {
                        w.is_active = w.id == id;
                    }
                    if focused {
                        w.is_focused = w.id == id;
                    }
                }
            }
            Event::WorkspaceActiveWindowChanged {
                workspace_id,
                active_window_id,
            } => {
                let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == workspace_id) else {
                    return false;
                };
                ws.active_window_id = active_window_id;
                return ws.is_active;
            }
            Event::WorkspaceUrgencyChanged { id, urgent } => {
                if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == id) {
                    ws.is_urgent = urgent;
                }
            }
            Event::WindowsChanged { windows } => {
                self.titles = windows.into_iter().map(title).collect();
            }
            Event::WindowOpenedOrChanged { window } => {
                let (id, label) = title(window);
                if self.titles.get(&id) == Some(&label) {
                    return false;
                }
                self.titles.insert(id, label);
                return self.showing(id);
            }
            Event::WindowClosed { id } => {
                self.titles.remove(&id);
                return self.showing(id);
            }
        }
        true
    }
    fn showing(&self, id: u64) -> bool {
        self.workspaces
            .iter()
            .any(|ws| ws.is_active && ws.active_window_id == Some(id))
    }
}
impl Compositor for Niri {
    fn desktop(&self, output: &str) -> Desktop {
        let mut desktop = Desktop::default();
        for ws in self
            .workspaces
            .iter()
            .filter(|w| w.output.as_deref() == Some(output))
        {
            if ws.is_active && !self.workspaces_only {
                desktop.title = ws
                    .active_window_id
                    .and_then(|id| self.titles.get(&id))
                    .filter(|s| !s.is_empty())
                    .cloned();
            }
            desktop.workspaces.push(Workspace {
                id: ws.id,
                name: ws.name.clone().unwrap_or_else(|| ws.idx.to_string()),
                active: ws.is_active,
                urgent: ws.is_urgent,
                can_activate: true,
            });
        }
        desktop
    }
    fn focused_output(&self) -> Option<&str> {
        self.workspaces
            .iter()
            .find(|w| w.is_focused)?
            .output
            .as_deref()
    }
    fn focus(&mut self, output: &str, id: u64) -> io::Result<()> {
        if !self
            .workspaces
            .iter()
            .any(|w| w.id == id && w.output.as_deref() == Some(output))
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "workspace no longer present",
            ));
        }
        // Use another connection. State changes only when the event stream confirms them.
        request(
            &self.path,
            json!({"Action":{"FocusWorkspace":{"reference":{"Id":id}}}}),
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_outputs_and_disconnect() {
        let mut n = Niri::default();
        let mut writer = Vec::new();
        writer.write_all(br#"{"Ok":"Hand"#).unwrap();
        assert!(!n.feed(&writer).unwrap());
        writer.clear();
        writer.write_all(b"led\"}\n{\"Unknown\":{}}\n").unwrap();
        let workspaces = [
            ("DP-1", 12, 1, true),
            ("eDP-1", 9, 2, false),
            ("eDP-1", 30, 1, true),
        ]
        .map(|(output, id, idx, active)| {
            json!({
                "output":output, "id":id, "idx":idx, "is_active":active,
                "is_focused":id==30, "active_window_id":id+1, "future_field":42
            })
        });
        serde_json::to_writer(
            &mut writer,
            &json!({"WorkspacesChanged":{"workspaces":workspaces}}),
        )
        .unwrap();
        writer.write_all(b"\n").unwrap();
        assert!(n.feed(&writer).unwrap());
        let labels = json!({"WindowsChanged":{"windows":[
            {"id":31,"title":"编辑器","layout":{"ignored":true}}, {"id":13,"app_id":"Terminal"}
        ]}});
        assert!(n.feed(format!("{labels}\n").as_bytes()).unwrap());
        assert_eq!(n.desktop("eDP-1").title.as_deref(), Some("编辑器"));
        assert_eq!(n.desktop("DP-1").title.as_deref(), Some("Terminal"));
        assert_eq!(n.desktop("eDP-1").workspaces[0].id, 30);
        assert!(!n.apply(Event::WorkspaceActivated {
            id: 999,
            focused: true
        }));
        n.apply(Event::WorkspaceActivated {
            id: 9,
            focused: true,
        });
        assert!(n.desktop("eDP-1").title.is_none());
        n.apply(Event::WindowOpenedOrChanged {
            window: WindowLabel {
                id: 10,
                title: Some("Desktop".into()),
                app_id: None,
            },
        });
        assert_eq!(n.desktop("eDP-1").title.as_deref(), Some("Desktop"));
        n.apply(Event::WorkspaceActiveWindowChanged {
            workspace_id: 9,
            active_window_id: None,
        });
        assert!(n.desktop("eDP-1").title.is_none());
        assert_eq!(n.focused_output(), Some("eDP-1"));
        assert!(n.desktop("DP-1").workspaces[0].active);
        assert!(!n.request_titles(false));
        assert!(n.titles.is_empty());
        assert!(n.desktop("DP-1").title.is_none());
        assert!(!n.feed(format!("{labels}\n").as_bytes()).unwrap());
        assert!(n.titles.is_empty());
        assert_eq!(n.focused_output(), Some("eDP-1"));
        assert!(n.request_titles(true));
        assert!(!n.request_titles(true));
        assert!(n.read(io::empty()).is_err());
        n.disconnect();
        assert_eq!(n.desktop("eDP-1"), Desktop::default());
    }
}
