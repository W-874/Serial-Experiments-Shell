//! Tiny scripted input method for the private Sway regression. Never connects
//! to the ambient display or accepts an arbitrary string to type.
use std::{
    fs::File,
    io::{self, BufRead, Seek, Write},
    os::fd::AsFd,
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
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as KeyboardManager,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keyboard,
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
delegate_noop!(Input: ignore KeyboardManager);
delegate_noop!(Input: ignore Keyboard);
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

// wtype allocates keycodes dynamically. A nested compositor consumes physical
// evdev codes from its parent, so use a fixed, small test vocabulary instead.
fn keys(
    conn: Connection,
    mut queue: wayland_client::EventQueue<Input>,
    manager: KeyboardManager,
    seat: WlSeat,
) -> Result<(), Box<dyn std::error::Error>> {
    use rustix::fs::{MemfdFlags, memfd_create};
    let keyboard = manager.create_virtual_keyboard(&seat, &queue.handle(), ());
    let layout = br#"xkb_keymap {
        xkb_keycodes { include "evdev+aliases(qwerty)" };
        xkb_types { include "complete" };
        xkb_compatibility { include "complete" };
        xkb_symbols { include "pc+us+inet(evdev)" };
    };"#;
    let mut file = File::from(memfd_create("ses-private-test", MemfdFlags::CLOEXEC)?);
    file.write_all(layout)?;
    file.write_all(&[0])?;
    file.rewind()?;
    keyboard.keymap(1, file.as_fd(), layout.len() as u32 + 1);
    let start = std::time::Instant::now();
    let mut state = Input::default();
    queue.roundtrip(&mut state)?;
    for line in io::stdin().lock().lines() {
        // In a nested niri session Mod is Alt. Supply actual evdev events
        // through the outer headless Sway, including the modifier state.
        let (alt, keys): (bool, &[u32]) = match line?.as_str() {
            "shuangpin" => (false, &[49, 23, 35, 46]),
            "pinyin" => (false, &[49, 23, 35, 30, 24]),
            "select" => (false, &[57]),
            "erase" => (false, &[14]),
            "mod-space" => (true, &[57]),
            "mod-v" => (true, &[47]),
            "mod-n" => (true, &[49]),
            "mod-comma" => (true, &[51]),
            "volume-up" => (false, &[115]),
            "volume-down" => (false, &[114]),
            "escape" => (false, &[1]),
            _ => return Err("unknown private input command".into()),
        };
        if alt {
            keyboard.key(start.elapsed().as_millis() as u32, 56, 1);
            keyboard.modifiers(1 << 3, 0, 0, 0);
        }
        for key in keys {
            for pressed in [1, 0] {
                keyboard.key(start.elapsed().as_millis() as u32, *key, pressed);
                conn.flush()?;
                std::thread::sleep(std::time::Duration::from_millis(23));
            }
        }
        if alt {
            keyboard.key(start.elapsed().as_millis() as u32, 56, 0);
            keyboard.modifiers(0, 0, 0, 0);
        }
        queue.roundtrip(&mut state)?;
        println!("sent");
        io::stdout().flush()?;
    }
    keyboard.destroy();
    conn.flush()?;
    Ok(())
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
    let seat: WlSeat = globals.bind(&qh, 1..=7, ())?;
    if std::env::args().nth(2).as_deref() == Some("--physical") {
        let manager: KeyboardManager = globals.bind(&qh, 1..=1, ())?;
        return keys(conn, queue, manager, seat);
    }
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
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
