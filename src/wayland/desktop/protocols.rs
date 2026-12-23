//! ext-workspace-v1 has a manager-wide transaction. The wlroots toplevel
//! protocol commits each window separately. Never display a partial update or
//! confuse a recycled Wayland object id with a previous click target.
use super::{App, Source};
use crate::backend::{
    compositor::{Compositor, Desktop, Workspace},
    label,
};
use serde_json::{Value, json};
use smithay_client_toolkit::{dispatch2::Dispatch2, registry::RegistryState};
use std::{io, sync::Arc};
use wayland_client::{
    Connection, QueueHandle, WEnum, backend::ObjectData, protocol::wl_output::WlOutput,
};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::{self as group, ExtWorkspaceGroupHandleV1 as Group},
    ext_workspace_handle_v1::{self as space, ExtWorkspaceHandleV1 as Space},
    ext_workspace_manager_v1::{self as manager, ExtWorkspaceManagerV1 as Manager},
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as window, ZwlrForeignToplevelHandleV1 as Window},
    zwlr_foreign_toplevel_manager_v1::{self as list, ZwlrForeignToplevelManagerV1 as List},
};

struct GroupState {
    handle: Group,
    outputs: Vec<WlOutput>,
    members: Vec<Space>,
}
struct SpaceState {
    handle: Space,
    data: Workspace,
    hidden: bool,
    coordinates: Vec<u32>,
}
struct Client {
    handle: Window,
    title: String,
    app_id: String,
    outputs: Vec<WlOutput>,
    activated: bool,
    current: Option<(Vec<WlOutput>, String)>,
}

impl Client {
    fn commit(&mut self) -> bool {
        let current = self.activated.then(|| {
            let name = if self.title.is_empty() {
                &self.app_id
            } else {
                &self.title
            };
            (self.outputs.clone(), name.clone())
        });
        let changed = current != self.current;
        self.current = current;
        changed
    }
}

#[derive(Default)]
pub(super) struct Wayland {
    manager: Option<Manager>,
    groups: Vec<GroupState>,
    spaces: Vec<SpaceState>,
    // Protocol transactions commit independently of wl_output/xdg-output.
    // Resolve names only when reading a committed snapshot. A late rename
    // must neither expose in-flight state nor require a second protocol Done.
    outputs: Vec<(WlOutput, String)>,
    published: Vec<(WlOutput, Vec<Workspace>)>,
    list: Option<List>,
    windows: Vec<Client>,
    requested: (bool, bool, bool),
    serial: u64,
}

fn enter<T: PartialEq>(items: &mut Vec<T>, item: T) {
    if !items.contains(&item) {
        items.push(item);
    }
}

impl Wayland {
    pub(super) fn diagnostics(&self) -> Value {
        json!({"adapter":"wayland","workspaces":self.manager.is_some(),"toplevels":self.list.is_some()})
    }
    fn clear_spaces(&mut self) {
        self.published.clear();
        for g in self.groups.drain(..) {
            g.handle.destroy();
        }
        for w in self.spaces.drain(..) {
            w.handle.destroy();
        }
        if let Some(m) = self.manager.take() {
            m.stop();
        }
    }
    fn clear_windows(&mut self) {
        for w in self.windows.drain(..) {
            w.handle.destroy();
        }
        if let Some(l) = self.list.take() {
            l.stop();
        }
    }
    pub(super) fn sync(
        &mut self,
        registry: &RegistryState,
        qh: &QueueHandle<App>,
        workspaces: bool,
        titles: bool,
        focus: bool,
    ) {
        if self.requested.0 != workspaces {
            self.clear_spaces();
            if workspaces {
                self.manager = registry.bind_one(qh, 1..=1, Listener).ok();
            }
        }
        // When only output focus is needed, never retain window titles. A
        // fresh binding supplies initial names when the title module returns.
        if self.requested.1 != titles || (!titles && self.requested.2 != focus) {
            self.clear_windows();
            if titles || focus {
                self.list = registry.bind_one(qh, 1..=3, Listener).ok();
            }
        }
        self.requested = (workspaces, titles, focus);
    }

    pub(super) fn update_output(&mut self, output: &WlOutput, name: &str) {
        if let Some((_, old)) = self.outputs.iter_mut().find(|(o, _)| o == output) {
            name.clone_into(old);
        } else {
            self.outputs.push((output.clone(), name.into()));
        }
    }

    pub(super) fn remove_output(&mut self, output: &WlOutput) {
        // OutputLeave is not guaranteed for an already destroyed output.
        self.outputs.retain(|(o, _)| o != output);
        self.published.retain(|(o, _)| o != output);
        for group in &mut self.groups {
            group.outputs.retain(|o| o != output);
        }
        for window in &mut self.windows {
            window.outputs.retain(|o| o != output);
            if let Some((outputs, _)) = &mut window.current {
                outputs.retain(|o| o != output);
            }
        }
    }

    fn output(&self, name: &str) -> Option<&WlOutput> {
        self.outputs.iter().find(|(_, n)| n == name).map(|(o, _)| o)
    }

    fn publish(&mut self) {
        self.published.clear();
        // Group membership may arrive before the first valid mode or name.
        for output in self.groups.iter().flat_map(|g| &g.outputs) {
            if self.published.iter().any(|(o, _)| o == output) {
                continue;
            }
            let mut rows: Vec<_> = self
                .spaces
                .iter()
                .filter(|space| {
                    !space.hidden
                        && self.groups.iter().any(|group| {
                            group.outputs.contains(output) && group.members.contains(&space.handle)
                        })
                })
                .collect();
            rows.sort_by_key(|r| &r.coordinates);
            self.published.push((
                output.clone(),
                rows.into_iter().map(|r| r.data.clone()).collect(),
            ));
        }
    }
}

impl Drop for Wayland {
    fn drop(&mut self) {
        self.clear_spaces();
        self.clear_windows();
    }
}

impl Compositor for Wayland {
    fn desktop(&self, output: &str) -> Desktop {
        let Some(output) = self.output(output) else {
            return Desktop::default();
        };
        let workspaces = self
            .published
            .iter()
            .find(|(handle, _)| handle == output)
            .map(|(_, ws)| ws.clone())
            .unwrap_or_default();
        let title = self
            .windows
            .iter()
            .filter_map(|w| w.current.as_ref())
            .find(|(outputs, title)| !title.is_empty() && outputs.contains(output))
            .map(|(_, title)| title.clone());
        Desktop { workspaces, title }
    }
    fn focused_output(&self) -> Option<&str> {
        let mut active = self.windows.iter().filter_map(|w| w.current.as_ref());
        let (outputs, _) = active.next()?;
        if active.next().is_some() || outputs.len() != 1 {
            return None;
        }
        self.outputs
            .iter()
            .find(|(o, _)| o == &outputs[0])
            .map(|(_, name)| name.as_str())
    }
    fn focus(&mut self, output: &str, id: u64) -> io::Result<()> {
        if let Some(output) = self.output(output)
            && let Some(manager) = &self.manager
            && self.published.iter().any(|(handle, rows)| {
                handle == output && rows.iter().any(|r| r.id == id && r.can_activate)
            })
            && let Some(row) = self
                .spaces
                .iter()
                .find(|w| w.data.id == id && !w.hidden && w.data.can_activate)
            // Reject a click on a workspace already leaving this output,
            // even before the next manager-wide Done.
            && self.groups.iter().any(|g| {
                g.outputs.contains(output) && g.members.contains(&row.handle)
            })
        {
            row.handle.activate();
            manager.commit();
            return Ok(());
        }
        Err(io::Error::other("workspace unavailable"))
    }
}

struct Listener;
impl Dispatch2<Manager, App> for Listener {
    fn event_created_child(op: u16, qh: &QueueHandle<App>) -> Arc<dyn ObjectData> {
        match op {
            manager::EVT_WORKSPACE_GROUP_OPCODE => qh.make_data::<Group, _>(Listener),
            manager::EVT_WORKSPACE_OPCODE => qh.make_data::<Space, _>(Listener),
            _ => unreachable!(),
        }
    }
    fn event(
        &self,
        app: &mut App,
        proxy: &Manager,
        event: manager::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        use manager::Event::*;
        let feed = match &mut app.feed.source {
            Source::Wayland(w) if w.manager.as_ref() == Some(proxy) => w,
            _ => {
                match event {
                    WorkspaceGroup { workspace_group } => workspace_group.destroy(),
                    Workspace { workspace } => workspace.destroy(),
                    _ => {}
                }
                return;
            }
        };
        match event {
            WorkspaceGroup { workspace_group } => feed.groups.push(GroupState {
                handle: workspace_group,
                outputs: Vec::new(),
                members: Vec::new(),
            }),
            Workspace { workspace } => {
                feed.serial = feed.serial.wrapping_add(1);
                feed.spaces.push(SpaceState {
                    handle: workspace,
                    hidden: false,
                    coordinates: vec![],
                    data: crate::backend::compositor::Workspace {
                        id: feed.serial,
                        name: feed.serial.to_string(),
                        active: false,
                        urgent: false,
                        can_activate: false,
                    },
                });
            }
            Done => {
                feed.publish();
                for screen in &mut app.screens {
                    if let Some(bar) = &mut screen.bar {
                        bar.stale_targets = true;
                    }
                }
                app.dirty = true;
            }
            Finished => {
                feed.manager = None;
                feed.clear_spaces();
                app.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch2<Group, App> for Listener {
    fn event(
        &self,
        app: &mut App,
        proxy: &Group,
        event: group::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        use group::Event::*;
        let Source::Wayland(w) = &mut app.feed.source else {
            return;
        };
        let Some(row) = w.groups.iter_mut().find(|g| g.handle == *proxy) else {
            return;
        };
        match event {
            OutputEnter { output } => enter(&mut row.outputs, output),
            OutputLeave { output } => row.outputs.retain(|o| *o != output),
            WorkspaceEnter { workspace } => enter(&mut row.members, workspace),
            WorkspaceLeave { workspace } => row.members.retain(|s| *s != workspace),
            Removed => {
                w.groups.retain(|g| g.handle != *proxy);
                proxy.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch2<Space, App> for Listener {
    fn event(
        &self,
        app: &mut App,
        proxy: &Space,
        event: space::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        use space::Event::*;
        let Source::Wayland(w) = &mut app.feed.source else {
            return;
        };
        let Some(row) = w.spaces.iter_mut().find(|s| s.handle == *proxy) else {
            return;
        };
        match event {
            Name { name } if !name.is_empty() => row.data.name = label(&name),
            Coordinates { coordinates } => {
                row.coordinates = coordinates
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .copied()
                    .take(8)
                    .map(u32::from_ne_bytes)
                    .collect()
            }
            State { state } => {
                let flags = match state {
                    WEnum::Value(bits) => bits,
                    WEnum::Unknown(bits) => space::State::from_bits_truncate(bits),
                };
                row.data.active = flags.contains(space::State::Active);
                row.data.urgent = flags.contains(space::State::Urgent);
                row.hidden = flags.contains(space::State::Hidden);
            }
            Capabilities { capabilities } => {
                row.data.can_activate = matches!(capabilities,WEnum::Value(bits) if bits.contains(space::WorkspaceCapabilities::Activate))
            }
            Removed => {
                w.spaces.retain(|s| s.handle != *proxy);
                for group in &mut w.groups {
                    group.members.retain(|s| *s != *proxy);
                }
                proxy.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch2<List, App> for Listener {
    fn event_created_child(_: u16, qh: &QueueHandle<App>) -> Arc<dyn ObjectData> {
        qh.make_data::<Window, _>(Listener)
    }
    fn event(
        &self,
        app: &mut App,
        proxy: &List,
        event: list::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let feed = match &mut app.feed.source {
            Source::Wayland(w) if w.list.as_ref() == Some(proxy) => w,
            _ => {
                if let list::Event::Toplevel { toplevel } = event {
                    toplevel.destroy();
                }
                return;
            }
        };
        match event {
            list::Event::Toplevel { toplevel } => feed.windows.push(Client {
                handle: toplevel,
                title: String::new(),
                app_id: String::new(),
                outputs: Vec::new(),
                activated: false,
                current: None,
            }),
            list::Event::Finished => {
                feed.list = None;
                feed.clear_windows();
                app.dirty = true;
            }
            _ => {}
        }
    }
}
impl Dispatch2<Window, App> for Listener {
    fn event(
        &self,
        app: &mut App,
        proxy: &Window,
        event: window::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        use window::Event::*;
        let Source::Wayland(w) = &mut app.feed.source else {
            return;
        };
        let Some(row) = w.windows.iter_mut().find(|s| s.handle == *proxy) else {
            return;
        };
        match event {
            Title { title } if w.requested.1 => row.title = label(&title),
            AppId { app_id } if w.requested.1 => row.app_id = label(&app_id),
            OutputEnter { output } => enter(&mut row.outputs, output),
            OutputLeave { output } => row.outputs.retain(|o| *o != output),
            State { state } => {
                row.activated = state
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|v| u32::from_ne_bytes(*v) == window::State::Activated as u32)
            }
            Done => {
                app.dirty |= row.commit();
            }
            Closed => {
                app.dirty |= row.current.is_some();
                w.windows.retain(|s| s.handle != *proxy);
                proxy.destroy();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::Silent;
    use std::os::unix::net::UnixStream;

    #[test]
    fn delayed_names_resolve_only_committed_workspace_and_window_state() {
        // Allocate distinct client proxies without ever connecting to a session.
        let (socket, _peer) = UnixStream::pair().unwrap();
        let conn = Connection::from_socket(socket).unwrap();
        let qh = conn.new_event_queue::<App>().handle();
        let registry = conn.display().get_registry(&qh, Silent);
        let a: WlOutput = registry.bind(1, 4, &qh, Silent);
        let b: WlOutput = registry.bind(2, 4, &qh, Silent);
        let mut feed = Wayland::default();
        let space: Space = registry.bind(3, 1, &qh, Silent);
        feed.groups.push(GroupState {
            handle: registry.bind(4, 1, &qh, Silent),
            outputs: vec![a.clone()],
            members: vec![space.clone()],
        });
        feed.spaces.push(SpaceState {
            handle: space,
            data: Workspace {
                id: 1,
                name: "one".into(),
                active: true,
                urgent: false,
                can_activate: true,
            },
            hidden: false,
            coordinates: vec![],
        });
        feed.windows.push(Client {
            handle: registry.bind(5, 1, &qh, Silent),
            title: "old".into(),
            app_id: String::new(),
            outputs: vec![a.clone()],
            activated: true,
            current: None,
        });

        feed.publish();
        assert!(feed.windows[0].commit());
        assert_eq!(feed.focused_output(), None);
        feed.update_output(&a, "wl-1");
        let first = feed.desktop("wl-1");
        assert_eq!(first.title.as_deref(), Some("old"));
        assert_eq!(first.workspaces[0].name, "one");

        // The two streams may be mid-transaction when xdg-output names arrive.
        feed.groups[0].outputs = vec![b.clone()];
        feed.windows[0].outputs = vec![b.clone()];
        feed.windows[0].title = "new".into();
        feed.update_output(&a, "A");
        feed.update_output(&b, "B");
        assert_eq!(feed.desktop("A"), first);
        assert_eq!(feed.desktop("wl-1"), Desktop::default());
        assert_eq!(feed.desktop("B"), Desktop::default());
        assert_eq!(feed.focused_output(), Some("A"));

        feed.publish();
        assert_eq!(feed.desktop("B").workspaces, first.workspaces);
        assert_eq!(feed.focused_output(), Some("A"));
        assert!(feed.windows[0].commit());
        assert_eq!(feed.desktop("A"), Desktop::default());
        assert_eq!(feed.desktop("B").title.as_deref(), Some("new"));
        assert_eq!(feed.focused_output(), Some("B"));

        // Spanning windows are ambiguous until one output disappears.
        enter(&mut feed.windows[0].outputs, a.clone());
        assert!(feed.windows[0].commit());
        assert_eq!(feed.focused_output(), None);
        feed.remove_output(&a);
        assert_eq!(feed.focused_output(), Some("B"));
        feed.windows[0].activated = false;
        assert!(feed.windows[0].commit());
        assert_eq!(feed.focused_output(), None);
        feed.windows[0].activated = true;
        assert!(feed.windows[0].commit());

        // No OutputLeave. A new object with the same name starts empty.
        feed.remove_output(&b);
        let replacement: WlOutput = registry.bind(2, 4, &qh, Silent);
        feed.update_output(&replacement, "B");
        assert_eq!(feed.desktop("B"), Desktop::default());
        assert_eq!(feed.focused_output(), None);
        assert!(feed.windows[0].outputs.is_empty());
        assert!(feed.groups[0].outputs.is_empty());
        enter(&mut feed.groups[0].outputs, replacement.clone());
        enter(&mut feed.windows[0].outputs, replacement);
        feed.publish();
        assert!(feed.windows[0].commit());
        assert_eq!(feed.focused_output(), Some("B"));
        assert_eq!(feed.desktop("B").workspaces, first.workspaces);
    }
}
