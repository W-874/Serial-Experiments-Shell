//! Keep a pointer capability on the disposable headless Sway seat. The optional
//! --drag X Y END_X WIDTH HEIGHT sends a horizontal drag to that private seat.
use std::{
    os::unix::net::UnixStream,
    path::PathBuf,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_pointer::ButtonState, wl_registry},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as Manager,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
};

struct Seat;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Seat {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(Seat: ignore Manager);
delegate_noop!(Seat: ignore Pointer);
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("supply the test socket path")?);
    let drag = if let Some(mode) = args.next() {
        let root = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime dir")?);
        if mode != "--drag"
            || std::env::var("WLR_BACKENDS").as_deref() != Ok("headless")
            || !root.to_string_lossy().starts_with("/tmp/ses-")
            || path.canonicalize()?.parent() != Some(root.as_path())
        {
            return Err("drag requires a private headless test socket".into());
        }
        let mut values = [0u32; 5];
        for value in &mut values {
            *value = args
                .next()
                .ok_or("missing coordinate")?
                .to_string_lossy()
                .parse()?;
        }
        let [x, y, end, w, h] = values;
        if args.next().is_some() || x >= end || end >= w || y >= h || w > 65_535 {
            return Err("invalid horizontal drag".into());
        }
        Some(values)
    } else {
        None
    };
    let conn = Connection::from_socket(UnixStream::connect(path)?)?;
    let (globals, mut queue) = registry_queue_init::<Seat>(&conn)?;
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let pointer = manager.create_virtual_pointer(None, &qh, ());
    if let Some([x, y, end, w, h]) = drag {
        // Sway's cursor set command defers motion until after button release.
        // Exercise a real implicit pointer grab, including intermediate moves.
        let started = Instant::now();
        let now = || started.elapsed().as_millis() as u32 + 1;
        pointer.motion_absolute(now(), x, y, w, h);
        pointer.frame();
        pointer.button(now(), 0x110, ButtonState::Pressed);
        pointer.frame();
        for step in 1..=28 {
            conn.flush()?;
            std::thread::sleep(Duration::from_millis(3));
            pointer.motion_absolute(now(), x + (end - x) * step / 28, y, w, h);
            pointer.frame();
        }
        pointer.button(now(), 0x110, ButtonState::Released);
        pointer.frame();
        queue.roundtrip(&mut Seat)?;
        return Ok(());
    }
    while queue.blocking_dispatch(&mut Seat).is_ok() {}
    Ok(())
}
