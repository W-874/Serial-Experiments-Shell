//! Layer lifetime and buffer-age aware software damage. Auxiliary input layers
//! are transparent 1×1 buffers stretched by wp_viewporter while a panel exists.
use super::{App, Platform};
use crate::{
    layout::Rect,
    render::{Renderer, Scene, scale_rect},
    ui::Target,
};
use smithay_client_toolkit::{
    compositor::{FrameCallbackData, Region},
    dispatch2::Dispatch2,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
    },
    shm::{
        Shm,
        slot::{Buffer, SlotPool},
    },
};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    protocol::{wl_output::WlOutput, wl_shm::Format, wl_surface::WlSurface},
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    viewporter::client::wp_viewport::WpViewport,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Role {
    Bar,
    Panel,
    Outside,
    Tooltip,
    Popup,
    Osd,
    Wallpaper,
}
impl Role {
    fn namespace(self) -> &'static str {
        match self {
            Self::Bar => "ses-bar",
            Self::Panel => "ses-panel",
            Self::Outside => "ses-outside",
            Self::Tooltip => "ses-tooltip",
            Self::Popup => "ses-notification",
            Self::Osd => "ses-osd",
            Self::Wallpaper => "ses-wallpaper",
        }
    }
}
pub(super) struct Silent;
impl<I: Proxy> Dispatch2<I, App> for Silent {
    fn event(&self, _: &mut App, _: &I, _: I::Event, _: &Connection, _: &QueueHandle<App>) {}
}
struct Scale(WlSurface);
impl Dispatch2<WpFractionalScaleV1, App> for Scale {
    fn event(
        &self,
        app: &mut App,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(s) = app.surface_mut(&self.0)
        {
            let scale = scale.clamp(60, 960);
            if s.scale != scale {
                s.scale = scale;
                s.reset_buffers();
                app.dirty = true;
            }
        }
    }
}

struct Slot {
    buffer: Buffer,
    contents: Option<Scene>,
    private: bool,
}
struct Buffers {
    pool: SlotPool,
    slots: Vec<Slot>,
    front: Option<usize>,
    size: Rect,
}
impl Slot {
    fn retire(&mut self, pool: &mut SlotPool) {
        if self.private {
            self.contents = None;
            // Never mutate a buffer the compositor may still be reading.
            if let Some(bytes) = self.buffer.canvas(pool) {
                use zeroize::Zeroize;
                bytes.zeroize();
                self.private = false;
            }
        }
    }
}
impl Drop for Buffers {
    fn drop(&mut self) {
        for slot in &mut self.slots {
            slot.retire(&mut self.pool);
        }
    }
}
impl Buffers {
    fn new(shm: &Shm, size: Rect) -> Result<Self, String> {
        let pixels = i64::from(size.w) * i64::from(size.h);
        if !crate::render::valid_buffer(size) {
            return Err("invalid wl_shm dimensions".into());
        }
        // SlotPool rounds slots up to 64 bytes. Starting a few bytes short
        // doubles the pool on its first allocation, even for the 1×1 surface.
        let bytes = (pixels as usize * 4).next_multiple_of(64);
        let pool = SlotPool::new(bytes, shm).map_err(|e| e.to_string())?;
        Ok(Self {
            pool,
            slots: vec![],
            front: None,
            size,
        })
    }
    fn free_slot(&mut self, format: Format) -> Result<usize, String> {
        if let Some(i) = self
            .slots
            .iter()
            .position(|slot| !slot.buffer.slot().has_active_buffers())
        {
            return Ok(i);
        }
        let (buffer, _) = self
            .pool
            .create_buffer(self.size.w, self.size.h, self.size.w * 4, format)
            .map_err(|e| e.to_string())?;
        self.slots.push(Slot {
            buffer,
            contents: None,
            private: false,
        });
        Ok(self.slots.len() - 1)
    }

    fn render(
        &mut self,
        renderer: &mut Renderer,
        surface: &WlSurface,
        scene: Scene,
        scale: f32,
    ) -> Result<Option<Rect>, String> {
        // Damage for the compositor is relative to the last submitted frame.
        let full = self.size;
        let relative = |slot: &Slot| match &slot.contents {
            Some(old) => scene.damage(old).map(|r| scale_rect(r, scale)),
            None => Some(full),
        };
        let damage = match self.front {
            Some(front) => match relative(&self.slots[front]) {
                Some(rect) => rect,
                None => return Ok(None),
            },
            None => self.size,
        };
        let i = self.free_slot(Format::Xrgb8888)?;
        let slot = &mut self.slots[i];
        // A released buffer may be older. Repaint relative to its own contents.
        if let Some(update) = relative(slot).filter(|r| r.w > 0 && r.h > 0) {
            let mut pixmap = renderer.draw_region(&scene, scale, update)?;
            let canvas = slot
                .buffer
                .canvas(&mut self.pool)
                .ok_or("wl_shm buffer busy")?;
            let stride = self.size.w as usize * 4;
            for (y, row) in pixmap
                .data()
                .chunks_exact(update.w as usize * 4)
                .enumerate()
            {
                let start = (update.y as usize + y) * stride + update.x as usize * 4;
                for (src, dst) in row
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(canvas[start..].as_chunks_mut::<4>().0)
                {
                    // tiny-skia uses premultiplied RGBA. Xrgb8888 is native-endian.
                    dst.copy_from_slice(
                        &u32::from_be_bytes([255, src[0], src[1], src[2]]).to_ne_bytes(),
                    );
                }
            }
            if scene.private {
                use zeroize::Zeroize;
                pixmap.data_mut().zeroize();
            }
        }
        slot.private = scene.private;
        slot.contents = Some(scene);
        slot.buffer.attach_to(surface).map_err(|e| e.to_string())?;
        // Keep the current list for incremental damage. A released older slot
        // must not retain removed private rows or their decoded thumbnails.
        for (index, old) in self.slots.iter_mut().enumerate() {
            if index != i {
                old.retire(&mut self.pool);
            }
        }
        self.front = Some(i);
        Ok(Some(damage))
    }
}

pub(super) struct Surface {
    pub layer: LayerSurface,
    pub role: Role,
    pub rect: Rect,
    pub configured: bool,
    pub scale: u32,
    pub frame_pending: bool,
    pub queued: bool,
    pub stale_targets: bool,
    // Only the last accepted layout. Never retain the private scene here.
    pub targets: Vec<Target>,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    buffers: Option<Buffers>,
    cutout: [Option<Rect>; 2],
    keyboard: bool,
}

impl Surface {
    pub fn create(
        wl: &Platform,
        role: Role,
        output: &WlOutput,
        rect: Rect,
        scale: i32,
    ) -> Result<Self, String> {
        let qh = &wl.qh;
        let surface = wl.compositor.create_surface(qh);
        let viewport = wl
            .viewporter
            .as_ref()
            .map(|vp| vp.get_viewport(&surface, qh, Silent));
        let fractional = if viewport.is_some() && role != Role::Outside {
            wl.fractional
                .as_ref()
                .map(|mgr| mgr.get_fractional_scale(&surface, qh, Scale(surface.clone())))
        } else {
            None
        };
        let layer = wl.shell.create_layer_surface(
            qh,
            surface,
            match role {
                Role::Bar => Layer::Top,
                Role::Wallpaper => Layer::Background,
                _ => Layer::Overlay,
            },
            Some(role.namespace()),
            Some(output),
        );
        let mut result = Self {
            layer,
            role,
            rect,
            configured: false,
            scale: scale.clamp(1, 8) as u32 * 120,
            viewport,
            fractional,
            frame_pending: false,
            queued: false,
            stale_targets: false,
            targets: Vec::new(),
            buffers: None,
            cutout: [None; 2],
            keyboard: role == Role::Panel,
        };
        result.layer.set_anchor(if role == Role::Bar {
            Anchor::TOP | Anchor::LEFT | Anchor::RIGHT
        } else {
            Anchor::TOP | Anchor::LEFT
        });
        result
            .layer
            .set_keyboard_interactivity(if role == Role::Panel {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            });
        if matches!(role, Role::Tooltip | Role::Wallpaper | Role::Osd) {
            let empty = Region::new(&wl.compositor).map_err(|e| e.to_string())?;
            result.surface().set_input_region(Some(empty.wl_region()));
        }
        result.place(rect);
        // The initial commit is always bufferless. SCTK acknowledges configure.
        result.layer.commit();
        Ok(result)
    }
    /// An external system agent needs normal keyboard and pointer routing.
    pub fn keyboard(&mut self, enabled: bool) {
        if self.keyboard != enabled {
            self.keyboard = enabled;
            self.layer.set_keyboard_interactivity(if enabled {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            });
            self.layer.commit();
        }
    }

    pub fn surface(&self) -> &WlSurface {
        self.layer.wl_surface()
    }
    pub fn integer_scale(&mut self, scale: i32) {
        if self.fractional.is_none() && self.role != Role::Outside {
            let factor = scale.clamp(1, 8) as u32 * 120;
            if self.scale != factor {
                self.scale = factor;
                self.reset_buffers();
            }
        }
    }
    pub(super) fn invalidate_assets(&mut self, fonts: bool) {
        if let Some(buffers) = &mut self.buffers {
            for slot in &mut buffers.slots {
                if fonts || slot.contents.as_ref().is_some_and(Scene::uses_fallback) {
                    slot.contents = None;
                }
            }
        }
    }
    pub fn reset_buffers(&mut self) {
        self.buffers = None;
    }
    pub(super) fn front_scene(&self) -> Option<&Scene> {
        let buffers = self.buffers.as_ref()?;
        buffers.slots[buffers.front?].contents.as_ref()
    }
    pub fn memory(&self) -> usize {
        self.buffers.as_ref().map_or(0, |b| b.pool.len())
    }
    pub fn slot_count(&self) -> usize {
        self.buffers.as_ref().map_or(0, |b| b.slots.len())
    }
    fn place(&mut self, rect: Rect) {
        let bar = self.role == Role::Bar;
        self.layer.set_exclusive_zone(if bar { rect.h } else { -1 });
        self.layer
            .set_size(if bar { 0 } else { rect.w as u32 }, rect.h as u32);
        self.layer.set_margin(rect.y, 0, 0, rect.x);
        if let Some(vp) = &self.viewport {
            vp.set_destination(rect.w, rect.h);
        }
        self.rect = rect;
    }
    pub fn show(
        &mut self,
        wl: &Platform,
        renderer: &mut Renderer,
        rect: Rect,
        scene: Scene,
        targets: Vec<Target>,
    ) -> Result<Option<Rect>, String> {
        if !self.configured {
            return Ok(None);
        }
        if self.frame_pending {
            self.queued = true;
            return Ok(None);
        }
        let moved = self.rect != rect;
        if moved {
            self.place(rect);
        }
        let scale = self.scale as f32 / 120.;
        let size = scale_rect(scene.bounds(), scale);
        // Detach the entire old pool when leaving a private panel. Released
        // slots can be wiped immediately. Outstanding slots disappear with
        // their compositor references, never reused for public frames.
        if self.buffers.as_ref().is_none_or(|b| {
            b.size != size || (!scene.private && b.slots.iter().any(|slot| slot.private))
        }) {
            self.buffers = Some(Buffers::new(&wl.shm, size)?);
            if self.viewport.is_none() {
                self.surface().set_buffer_scale((self.scale / 120) as i32);
            }
        }
        let surface = self.layer.wl_surface();
        let damage = self
            .buffers
            .as_mut()
            .unwrap()
            .render(renderer, surface, scene, scale)?;
        if let Some(d) = damage {
            surface.damage_buffer(d.x, d.y, d.w, d.h);
            surface.frame(&wl.qh, FrameCallbackData(surface.clone()));
            self.frame_pending = true;
        }
        if damage.is_some() || moved {
            self.layer.commit();
        }
        // Even identical pixels can represent a new revision. Queued and
        // unconfigured surfaces returned above without replacing targets.
        self.targets = targets;
        self.stale_targets = false;
        Ok(damage)
    }
    pub fn outside(
        &mut self,
        wl: &Platform,
        rect: Rect,
        cutout: [Option<Rect>; 2],
    ) -> Result<bool, String> {
        if !self.configured {
            return Ok(false);
        }
        let size = if self.viewport.is_some() {
            Rect::new(0, 0, 1, 1)
        } else {
            Rect::new(0, 0, rect.w, rect.h)
        };
        let changed = self.rect != rect;
        if !changed && self.cutout == cutout && self.buffers.is_some() {
            return Ok(false);
        }
        self.cutout = cutout;
        if changed {
            self.place(rect);
        }
        let region = Region::new(&wl.compositor).map_err(|e| e.to_string())?;
        region.add(0, 0, rect.w, rect.h);
        for p in cutout.into_iter().flatten() {
            region.subtract(p.x - rect.x, p.y - rect.y, p.w, p.h);
        }
        self.surface().set_input_region(Some(region.wl_region()));
        let first = self.buffers.as_ref().is_none_or(|b| b.size != size);
        if first {
            let mut pool = Buffers::new(&wl.shm, size)?;
            let i = pool.free_slot(Format::Argb8888)?;
            // Fresh wl_shm pages are zero initialized.
            pool.slots[i]
                .buffer
                .attach_to(self.surface())
                .map_err(|e| e.to_string())?;
            self.surface().damage_buffer(0, 0, size.w, size.h);
            self.buffers = Some(pool);
        }
        self.layer.commit();
        Ok(first)
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        if let Some(x) = self.fractional.take() {
            x.destroy();
        }
        if let Some(x) = self.viewport.take() {
            x.destroy();
        }
    }
}
