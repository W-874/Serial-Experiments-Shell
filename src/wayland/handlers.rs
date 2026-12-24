use super::{App, Role, Screen};
use smithay_client_toolkit::{
    compositor::CompositorHandler,
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::SeatState,
    shell::{
        WaylandSurface,
        wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
    shm::{Shm, ShmHandler},
};
use wayland_client::{
    Connection, QueueHandle,
    protocol::{
        wl_output::{Transform, WlOutput},
        wl_surface::WlSurface,
    },
};

delegate_dispatch2!(App);
delegate_registry!(App);
impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.wl.shm
    }
}
impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &WlSurface,
        scale: i32,
    ) {
        if let Some(s) = self.surface_mut(surface) {
            s.integer_scale(scale);
            self.dirty = true;
        }
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: Transform,
    ) {
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        if let Some(s) = self.surface_mut(surface) {
            s.frame_pending = false;
            if std::mem::take(&mut s.queued) {
                self.dirty = true;
            }
        }
    }
}
impl LayerShellHandler for App {
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        cfg: LayerSurfaceConfigure,
        _: u32,
    ) {
        for screen in &mut self.screens {
            if let Some(s) = screen.layers_mut().find(|s| &s.layer == layer) {
                s.configured = true;
            } else {
                continue;
            }
            if screen.bar.as_ref().is_some_and(|s| &s.layer == layer) && cfg.new_size.0 > 0 {
                screen.w = cfg.new_size.0 as i32;
            }
            self.dirty = true;
            break;
        }
    }
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        let Some(role) = self.surface_mut(layer.wl_surface()).map(|s| s.role) else {
            return;
        };
        if role == Role::Panel {
            self.shell.close();
            self.clear_input();
        }
        for screen in &mut self.screens {
            for slot in [
                &mut screen.bar,
                &mut screen.panel,
                &mut screen.tooltip,
                &mut screen.popup,
                &mut screen.osd,
                &mut screen.wallpaper,
            ] {
                if slot.as_ref().is_some_and(|s| &s.layer == layer) {
                    *slot = None;
                }
            }
        }
        self.dirty = true;
    }
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, conn: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        self.update_output(conn, qh, output);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        let Some(info) = self.outputs.info(&output) else {
            return;
        };
        let name = info.name.unwrap_or_else(|| format!("wl-{}", info.id));
        let scale = info.scale_factor.max(1);
        let size = info.logical_size.or_else(|| {
            let (x, y) = info.modes.iter().find(|m| m.current)?.dimensions;
            let swap = matches!(
                info.transform,
                Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270
            );
            Some(if swap {
                (y / scale, x / scale)
            } else {
                (x / scale, y / scale)
            })
        });
        let Some((w, h)) = size.filter(|&(w, h)| w > 0 && h > 0) else {
            return;
        };
        // A newly connected output may be the only clock showing seconds.
        self.next_minute = None;
        self.feed.update_output(&output, &name);
        if let Some(screen) = self.screens.iter_mut().find(|s| s.output == output) {
            if screen.name != name {
                if let Some(panel) = self
                    .shell
                    .panel
                    .as_mut()
                    .filter(|p| p.output == screen.name)
                {
                    panel.output.clone_from(&name);
                }
                if self.last_output.as_ref() == Some(&screen.name) {
                    self.last_output = Some(name.clone());
                }
                self.hover = None;
                self.drag = None;
                screen.name = name;
                for layer in screen.layers_mut() {
                    layer.stale_targets = true;
                }
            }
            screen.w = w;
            screen.h = h;
            screen.scale = scale;
            for layer in screen.layers_mut() {
                layer.integer_scale(scale);
            }
        } else {
            self.screens.push(Screen {
                output,
                name,
                w,
                h,
                scale,
                bar: None,
                panel: None,
                tooltip: None,
                popup: None,
                osd: None,
                wallpaper: None,
            });
        }
        self.dirty = true;
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.next_minute = None;
        self.feed.remove_output(&output);
        self.screens.retain(|s| s.output != output);
        self.last_output = self
            .last_output
            .take()
            .filter(|name| self.screens.iter().any(|s| s.name == *name));
        if self
            .shell
            .panel
            .as_ref()
            .is_some_and(|p| !self.screens.iter().any(|s| s.name == p.output))
        {
            self.shell.close();
            self.keyboard_focus = false;
        }
        self.clear_input();
        self.dirty = true;
    }
}
