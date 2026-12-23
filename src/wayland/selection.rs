//! Core Wayland selection for explicit copy/paste. Never subscribes to
//! data-control, indexes clipboard contents or launches a helper.
use super::{App, Generic, Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use smithay_client_toolkit::dispatch2::Dispatch2;
use std::{
    os::fd::{AsFd, OwnedFd},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
    },
};
use zeroize::Zeroizing;
const UTF8: &str = "text/plain;charset=utf-8";
fn plain(m: &str) -> bool {
    m.eq_ignore_ascii_case(UTF8) || matches!(m, "text/plain" | "UTF8_STRING")
}

#[derive(Default)]
pub(super) struct Selection {
    pub manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    source: Option<(WlDataSource, Zeroizing<String>)>,
    pending: Option<OwnedFd>,
    transfer: Option<(RegistrationToken, Instant)>,
    pub drag: bool,
    pub click: Option<(Instant, i32, u64)>,
    generation: u64,
}
impl Selection {
    pub fn new(manager: Option<WlDataDeviceManager>) -> Self {
        Self {
            manager,
            ..Self::default()
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.transfer.map(|(_, at)| at)
    }
    pub fn reset(&mut self) {
        if let Some(d) = self.device.take()
            && d.version() >= 2
        {
            d.release()
        }
        if let Some(o) = self.offer.take() {
            o.destroy()
        }
        if let Some((s, _)) = self.source.take() {
            s.destroy()
        }
        self.invalidate();
    }
    pub fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;
    }
    pub fn bind(
        &mut self,
        seat: &wayland_client::protocol::wl_seat::WlSeat,
        qh: &QueueHandle<App>,
    ) {
        if let Some(m) = &self.manager {
            self.device = Some(m.get_data_device(seat, qh, Device));
        }
    }
    pub fn copy(&mut self, text: &str, serial: u32, qh: &QueueHandle<App>) -> bool {
        let (Some(m), Some(d)) = (&self.manager, &self.device) else {
            return false;
        };
        if text.is_empty() {
            return false;
        }
        let source = m.create_data_source(qh, Source);
        for mime in [UTF8, "text/plain", "UTF8_STRING"] {
            source.offer(mime.to_owned())
        }
        d.set_selection(Some(&source), serial);
        if let Some((old, _)) = self
            .source
            .replace((source, Zeroizing::new(text.to_owned())))
        {
            old.destroy()
        }
        true
    }
    pub fn paste(&mut self) {
        let Some(offer) = &self.offer else { return };
        let Some(mime) = offer.data::<Offer>().and_then(|o| o.0.lock().ok()?.clone()) else {
            return;
        };
        let Ok((read, write)) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC) else {
            return;
        };
        if rustix::fs::fcntl_setfl(&read, rustix::fs::OFlags::NONBLOCK).is_err() {
            return;
        }
        offer.receive(mime, write.as_fd());
        self.pending = Some(read);
    }
    pub fn sync(&mut self, handle: LoopHandle<'_, App>, epoch: u64) {
        if let Some((token, due)) = self.transfer
            && (self.pending.is_some() || Instant::now() >= due)
        {
            handle.remove(token);
            self.transfer = None;
        }
        let Some(fd) = self.pending.take() else {
            return;
        };
        let generation = self.generation;
        let mut data = Zeroizing::new(Vec::with_capacity(4096));
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        if let Ok(token) = handle.insert_source(source, move |_, fd, app| {
            let mut buf = Zeroizing::new([0u8; 4096]);
            loop {
                match rustix::io::read(&**fd, &mut buf[..]) {
                    Ok(0) => {
                        if app.keyboard_focus
                            && app.shell.editor_epoch == epoch
                            && app.selection.generation == generation
                            && !app.shell.composing()
                            && let Ok(text) = std::str::from_utf8(&data)
                        {
                            app.shell.edit_search(text, "", 0);
                            app.dirty = true;
                        }
                        break;
                    }
                    Ok(n) if data.len() + n <= 4096 => data.extend_from_slice(&buf[..n]),
                    Err(rustix::io::Errno::AGAIN) => return Ok(PostAction::Continue),
                    _ => break,
                }
            }
            app.selection.transfer = None;
            Ok(PostAction::Remove)
        }) {
            self.transfer = Some((token, Instant::now() + Duration::from_secs(2)))
        }
    }
}
struct Device;
#[derive(Default)]
struct Offer(Mutex<Option<String>>);
struct Source;

impl Dispatch2<WlDataDevice, App> for Device {
    fn event_created_child(
        _: u16,
        qh: &QueueHandle<App>,
    ) -> Arc<dyn wayland_client::backend::ObjectData> {
        qh.make_data::<WlDataOffer, _>(Offer::default())
    }
    fn event(
        &self,
        app: &mut App,
        d: &WlDataDevice,
        event: wl_data_device::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            wl_data_device::Event::Selection { id } if Some(d) == app.selection.device.as_ref() => {
                if let Some(old) = std::mem::replace(&mut app.selection.offer, id) {
                    old.destroy()
                }
            }
            wl_data_device::Event::Enter { id: Some(o), .. } => o.destroy(),
            _ => {}
        }
    }
}
impl Dispatch2<WlDataOffer, App> for Offer {
    fn event(
        &self,
        _: &mut App,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event
            && plain(&mime_type)
            && let Ok(mut mime) = self.0.lock()
            && (mime.is_none() || mime_type == UTF8)
        {
            *mime = Some(mime_type)
        }
    }
}
impl Dispatch2<WlDataSource, App> for Source {
    fn event(
        &self,
        app: &mut App,
        source: &WlDataSource,
        event: wl_data_source::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let Some((current, text)) = &app.selection.source else {
            return;
        };
        if current != source {
            return;
        }
        match event {
            wl_data_source::Event::Send { mime_type, fd } if plain(&mime_type) => {
                if rustix::fs::fcntl_setfl(&fd, rustix::fs::OFlags::NONBLOCK).is_ok() {
                    let _ = rustix::io::write(fd, text.as_bytes());
                }
            }
            wl_data_source::Event::Cancelled => {
                source.destroy();
                app.selection.source = None;
            }
            _ => {}
        }
    }
}
