//! ext-data-control and its wlroots predecessor have the same offer and
//! transfer events. Bind one manager and one seat on the private connection.
use super::{
    Command, Settings, Snapshot, Status,
    history::{Format, Formats, History, MARKER},
    transfer::{Ready, Transfers},
};
use std::{
    os::fd::{AsFd, OwnedFd},
    sync::Mutex,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    backend::ObjectId,
    delegate_noop, event_created_child,
    protocol::{wl_callback, wl_registry, wl_seat::WlSeat},
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{Event as ExtDeviceEvent, ExtDataControlDeviceV1 as ExtDevice},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as ExtManager,
    ext_data_control_offer_v1::{Event as ExtOfferEvent, ExtDataControlOfferV1 as ExtOffer},
    ext_data_control_source_v1::{Event as ExtSourceEvent, ExtDataControlSourceV1 as ExtSource},
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{Event as WlrDeviceEvent, ZwlrDataControlDeviceV1 as WlrDevice},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1 as WlrManager,
    zwlr_data_control_offer_v1::{Event as WlrOfferEvent, ZwlrDataControlOfferV1 as WlrOffer},
    zwlr_data_control_source_v1::{Event as WlrSourceEvent, ZwlrDataControlSourceV1 as WlrSource},
};

#[derive(Default)]
struct Globals {
    seat: Option<u32>,
    ext: Option<u32>,
    wlr: Option<u32>,
}

enum Control {
    Ext(ExtManager, ExtDevice),
    Wlr(WlrManager, WlrDevice),
}

enum Source {
    Ext(ExtSource),
    Wlr(WlrSource),
}

impl Source {
    fn id(&self) -> ObjectId {
        match self {
            Self::Ext(s) => s.id(),
            Self::Wlr(s) => s.id(),
        }
    }
    fn destroy(self) {
        match self {
            Self::Ext(s) => s.destroy(),
            Self::Wlr(s) => s.destroy(),
        }
    }
}

impl Control {
    fn select(&self, format: Format, qh: &QueueHandle<State>) -> Source {
        let types = format.types().iter().copied().chain([MARKER]);
        match self {
            Self::Ext(manager, device) => {
                let source = manager.create_data_source(qh, ());
                for name in types {
                    source.offer(name.into());
                }
                device.set_selection(Some(&source));
                Source::Ext(source)
            }
            Self::Wlr(manager, device) => {
                let source = manager.create_data_source(qh, ());
                for name in types {
                    source.offer(name.into());
                }
                device.set_selection(Some(&source));
                Source::Wlr(source)
            }
        }
    }
}

pub(super) struct State {
    globals: Globals,
    control: Option<Control>,
    source: Option<(u64, Source)>,
    history: History,
    archive: super::Archive,
    changed: bool,
    pub status: Status,
    pub transfers: Transfers,
}

impl Drop for State {
    fn drop(&mut self) {
        *self.archive.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::mem::replace(
            &mut self.history,
            History::new(Settings::default()),
        ));
    }
}
impl State {
    pub fn new(
        settings: Settings,
        archive: super::Archive,
        conn: &Connection,
        qh: &QueueHandle<Self>,
    ) -> Self {
        let mut history = archive
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap_or_else(|| History::new(settings.clone()));
        history.configure(settings);
        let registry = conn.display().get_registry(qh, ());
        conn.display().sync(qh, Some(registry));
        Self {
            globals: Globals::default(),
            control: None,
            source: None,
            history,
            archive,
            changed: false,
            status: Status::Loading,
            transfers: Transfers::default(),
        }
    }

    pub fn snapshot(&mut self) -> Option<Snapshot> {
        std::mem::take(&mut self.changed).then(|| self.history.snapshot())
    }

    pub fn command(&mut self, command: Command, qh: &QueueHandle<Self>) {
        match command {
            Command::Select(id) => {
                let Some((format, _)) = self.history.payload(id) else {
                    return;
                };
                let Some(control) = self.control.as_ref() else {
                    return;
                };
                let source = control.select(format, qh);
                self.release();
                self.source = Some((id, source));
                self.changed |= self.history.promote(id);
            }
            Command::Remove(id) => {
                self.changed |= self.history.remove(id);
                if self
                    .source
                    .as_ref()
                    .is_some_and(|(active, _)| *active == id)
                {
                    self.release();
                }
            }
            Command::Configure(settings) => {
                self.transfers.cancel_read();
                self.history.configure(settings);
                if self
                    .source
                    .as_ref()
                    .is_some_and(|(id, _)| self.history.payload(*id).is_none())
                {
                    self.release();
                }
                self.changed = true;
            }
            Command::Clear => {
                self.transfers.cancel_read();
                self.release();
                self.history.clear();
                self.changed = true;
            }
        }
    }

    pub fn advance(&mut self, ready: &Ready) {
        if self.transfers.advance(ready, &mut self.history) {
            self.changed = true;
            if self
                .source
                .as_ref()
                .is_some_and(|(id, _)| self.history.payload(*id).is_none())
            {
                self.release();
            }
        }
    }

    fn release(&mut self) {
        self.transfers.cancel_writes();
        if let Some((_, source)) = self.source.take() {
            // Destroy our source only. set_selection(NULL) could erase a
            // different application's newer selection during a race.
            source.destroy();
        }
    }

    fn send(&mut self, sender: ObjectId, mime: &str, fd: OwnedFd) {
        if let Some((id, source)) = &self.source
            && sender == source.id()
            && let Some((format, bytes)) = self.history.payload(*id)
            && format.types().contains(&mime)
        {
            self.transfers.send(fd, bytes);
        }
    }

    fn bind(
        &mut self,
        registry: &wl_registry::WlRegistry,
        conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let Some(manager_name) = self.globals.ext.or(self.globals.wlr) else {
            self.status = Status::Unsupported;
            return;
        };
        let Some(name) = self.globals.seat else {
            self.status = Status::Unavailable;
            return;
        };
        let seat = registry.bind::<WlSeat, _, _>(name, 1, qh, ());
        let control = if self.globals.ext.is_some() {
            let manager = registry.bind::<ExtManager, _, _>(manager_name, 1, qh, ());
            let device = manager.get_data_device(&seat, qh, ());
            Control::Ext(manager, device)
        } else {
            // Version 1 has regular selections and never requests primary.
            let manager = registry.bind::<WlrManager, _, _>(manager_name, 1, qh, ());
            let device = manager.get_data_device(&seat, qh, ());
            Control::Wlr(manager, device)
        };
        self.control = Some(control);
        // Ignore the initial selection. It may have been copied while
        // history was disabled or privacy was active.
        conn.display().sync(qh, None::<wl_registry::WlRegistry>);
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let globals = &mut state.globals;
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } => {
                let slot = match interface.as_str() {
                    "wl_seat" => &mut globals.seat,
                    "ext_data_control_manager_v1" => &mut globals.ext,
                    "zwlr_data_control_manager_v1" => &mut globals.wlr,
                    _ => return,
                };
                slot.get_or_insert(name);
            }
            wl_registry::Event::GlobalRemove { name } => {
                let bound = match state.control {
                    Some(Control::Ext(..)) => globals.ext,
                    Some(Control::Wlr(..)) => globals.wlr,
                    None => None,
                };
                if globals.seat == Some(name) || bound == Some(name) {
                    state.status = Status::Unavailable;
                }
                for slot in [&mut globals.seat, &mut globals.ext, &mut globals.wlr] {
                    if *slot == Some(name) {
                        *slot = None;
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Option<wl_registry::WlRegistry>> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        registry: &Option<wl_registry::WlRegistry>,
        conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let Some(registry) = registry {
            state.bind(registry, conn, qh);
        } else if state.status == Status::Loading {
            state.status = Status::Ready;
            state.changed = true;
        }
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ignore ExtManager);
delegate_noop!(State: ignore WlrManager);

macro_rules! data_control {
    ($device:ident, $device_event:ident, $offer:ident, $offer_event:ident, $source:ident, $source_event:ident) => {
        impl Dispatch<$device, ()> for State {
            event_created_child!(State, $device, [0 => ($offer, Mutex::new(Formats::default()))]);

            fn event(state: &mut Self, device: &$device, event: $device_event,
                _: &(), _: &Connection, _: &QueueHandle<Self>) {
                match event {
                    $device_event::Selection { id } => {
                        state.transfers.cancel_read();
                        let Some(offer) = id else { return };
                        if state.status == Status::Ready
                            && let Some(data) = offer.data::<Mutex<Formats>>()
                            && let Ok(mut data) = data.lock()
                            && let Some((format, name)) = std::mem::take(&mut *data).take()
                            && let Some(fd) = state.transfers.request(format, state.history.limit(format))
                        {
                            offer.receive(name, fd.as_fd());
                        }
                        offer.destroy();
                    }
                    $device_event::PrimarySelection { id: Some(offer) } => offer.destroy(),
                    $device_event::Finished => {
                        device.destroy();
                        state.status = Status::Unavailable;
                    }
                    _ => {}
                }
            }
        }

        impl Dispatch<$offer, Mutex<Formats>> for State {
            fn event(_: &mut Self, _: &$offer, event: $offer_event, data: &Mutex<Formats>,
                _: &Connection, _: &QueueHandle<Self>) {
                if let $offer_event::Offer { mime_type } = event
                    && let Ok(mut formats) = data.lock()
                {
                    formats.add(mime_type);
                }
            }
        }

        impl Dispatch<$source, ()> for State {
            fn event(state: &mut Self, source: &$source, event: $source_event,
                _: &(), _: &Connection, _: &QueueHandle<Self>) {
                match event {
                    $source_event::Send { mime_type, fd } => state.send(source.id(), &mime_type, fd),
                    $source_event::Cancelled if state.source.as_ref().is_some_and(|(_, current)| current.id() == source.id()) => state.release(),
                    _ => {}
                }
            }
        }
    };
}

data_control!(
    ExtDevice,
    ExtDeviceEvent,
    ExtOffer,
    ExtOfferEvent,
    ExtSource,
    ExtSourceEvent
);
data_control!(
    WlrDevice,
    WlrDeviceEvent,
    WlrOffer,
    WlrOfferEvent,
    WlrSource,
    WlrSourceEvent
);
