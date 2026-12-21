//! Tiny scripted input method for the private Sway regression. Never connects
//! to the ambient display or accepts an arbitrary string to type.
use std::{
    io::{self, BufRead, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat},
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2 as Manager,
    zwp_input_method_v2::{Event, ZwpInputMethodV2 as Method},
};

#[derive(Default)]
struct Input {
    serial: u32,
    active: bool,
    next: Option<bool>,
    unavailable: bool,
    surrounding: usize,
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Input {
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
delegate_noop!(Input: ignore Manager);
delegate_noop!(Input: ignore WlSeat);
impl Dispatch<Method, ()> for Input {
    fn event(
        state: &mut Self,
        _: &Method,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::Activate => {
                state.next = Some(true);
                state.surrounding = 0;
            }
            Event::Deactivate => state.next = Some(false),
            Event::Unavailable => state.unavailable = true,
            Event::SurroundingText { text, .. } => state.surrounding = text.len(),
            Event::Done => {
                if let Some(active) = state.next.take() {
                    state.active = active;
                }
                state.serial = state.serial.wrapping_add(1);
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("missing runtime dir")?);
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("private socket required")?,
    );
    if !root.to_string_lossy().starts_with("/tmp/ses-")
        || path.canonicalize()?.parent() != Some(root.as_path())
        || std::env::var("WLR_BACKENDS").as_deref() != Ok("headless")
        || !root.join("sway.conf").is_file()
    {
        return Err("test-ime only accepts an isolated headless test socket".into());
    }
    let conn = Connection::from_socket(UnixStream::connect(path)?)?;
    let (globals, mut queue) = registry_queue_init::<Input>(&conn)?;
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let seat: WlSeat = globals.bind(&qh, 1..=7, ())?;
    let ime = manager.get_input_method(&seat, &qh, ());
    let mut state = Input::default();
    for line in io::stdin().lock().lines() {
        queue.roundtrip(&mut state)?;
        if state.unavailable {
            return Err("another input method is active".into());
        }
        match line?.as_str() {
            "state" => {}
            _ if !state.active => return Err("inactive input method".into()),
            "preedit" => {
                ime.set_preedit_string("lan".to_owned(), 2, 2);
                ime.commit(state.serial);
            }
            "commit" => {
                ime.commit_string("蓝".to_owned());
                ime.commit(state.serial);
            }
            "replace" => {
                ime.delete_surrounding_text(3, 0);
                ime.commit_string("计算".to_owned());
                ime.commit(state.serial);
            }
            "clear" => {
                ime.delete_surrounding_text(6, 0);
                ime.commit(state.serial);
            }
            _ => return Err("unknown test command".into()),
        }
        queue.roundtrip(&mut state)?;
        println!("{} {}", u8::from(state.active), state.surrounding);
        io::stdout().flush()?;
    }
    ime.destroy();
    manager.destroy();
    Ok(())
}
