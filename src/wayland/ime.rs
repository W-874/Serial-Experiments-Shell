//! Enable text-input-v3 strictly within one visible search field. Credentials,
//! media metadata and the contents of clipboard entries are never surrounding text.
use super::App;
use crate::config::Module;
use smithay_client_toolkit::dispatch2::Dispatch2;
use wayland_client::{
    Connection, QueueHandle,
    protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
    ChangeCause, ContentHint, ContentPurpose, Event, ZwpTextInputV3,
};
use zeroize::Zeroizing;

#[derive(Default)]
struct Batch {
    preedit: Zeroizing<String>,
    caret: Option<usize>,
    text: Zeroizing<String>,
    delete: usize,
    after: usize,
}

pub(super) struct Editor {
    input: ZwpTextInputV3,
    seat: WlSeat,
    surface: WlSurface,
    epoch: u64,
    entered: bool,
    enabled: bool,
    pending: Batch,
    serial: u32,
    activated: u32,
    synced: bool,
    from_ime: bool,
    last: Zeroizing<String>,
    selection: (usize, usize),
    cursor: (i32, i32),
    cursor_dirty: bool,
}

impl Editor {
    fn disable(&mut self) {
        if self.entered && self.enabled {
            self.input.disable();
            self.input.commit();
            self.serial = self.serial.wrapping_add(1);
        }
        self.enabled = false;
        self.synced = true;
        self.pending = Default::default();
        self.last = Default::default();
        self.from_ime = false;
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        self.disable();
        self.input.destroy();
    }
}

struct Listener;

impl App {
    pub(super) fn sync_ime(&mut self, painted: bool) {
        let Some(manager) = &self.wl.text_input else {
            return;
        };
        // wlroots sends enter on focus changes. Retain a disabled object
        // when an already focused layer temporarily shows another page.
        let request = self.shell.panel.as_ref().and_then(|panel| {
            if self.shell.state().is_mock()
                || !(self.shell.cfg.enabled(Module::Launcher)
                    || self.shell.cfg.enabled(Module::Clipboard))
            {
                return None;
            }

            let (seat, _) = self.keyboard.as_ref()?;
            let layer = self
                .screens
                .iter()
                .find(|s| s.name == panel.output)?
                .panel
                .as_ref()?;
            Some((
                seat,
                layer,
                self.shell.search_text().zip(layer.search_field),
                self.shell.clipboard_panel(),
            ))
        });
        let Some((seat, layer, text, private)) = request else {
            self.ime = None;
            return;
        };
        if self
            .ime
            .as_ref()
            .is_none_or(|e| e.seat != *seat || e.surface != *layer.surface())
        {
            self.ime = None;
            self.ime = Some(Editor {
                input: manager.get_text_input(seat, &self.wl.qh, Listener),
                seat: seat.clone(),
                surface: layer.surface().clone(),
                epoch: self.shell.editor_epoch,
                entered: false,
                enabled: false,
                pending: Batch::default(),
                serial: 0,
                activated: 0,
                synced: true,
                from_ime: false,
                last: Default::default(),
                selection: (0, 0),
                cursor: (-1, -1),
                cursor_dirty: true,
            });
        }
        let editor = self.ime.as_mut().unwrap();
        // Changes to the caret, width, preedit or font request repaint.
        // Keep the invalidation until the IME acknowledges the last serial.
        editor.cursor_dirty |= painted;
        if editor.epoch != self.shell.editor_epoch || text.is_none() {
            editor.disable();
            editor.epoch = self.shell.editor_epoch;
        }
        let Some((text, field)) = text else {
            return;
        };
        if !editor.entered || !editor.synced || !self.keyboard_focus {
            return;
        }
        if editor.enabled && !editor.cursor_dirty && text == editor.last.as_str() {
            return;
        }
        editor.cursor_dirty = false;
        let x = field.x + self.shell.search_cursor(field.w);
        let y = field.y + 14;
        let initial = !editor.enabled;
        if initial {
            editor.input.enable();
            editor
                .input
                .set_content_type(ContentHint::SensitiveData, ContentPurpose::Normal);
            editor.enabled = true;
            editor.activated = editor.serial.wrapping_add(1);
        }
        let selection = self.shell.selection();
        if !initial
            && text == editor.last.as_str()
            && (x, y) == editor.cursor
            && selection == editor.selection
        {
            return;
        }
        if !private && (initial || editor.last.as_str() != text || editor.selection != selection) {
            editor.input.set_text_change_cause(if editor.from_ime {
                ChangeCause::InputMethod
            } else {
                ChangeCause::Other
            });
            editor.input.set_surrounding_text(
                text.to_owned(),
                selection.0 as i32,
                selection.1 as i32,
            );
        }
        editor.last = Zeroizing::new(text.to_string());
        editor.selection = selection;
        editor.cursor = (x, y);
        editor.input.set_cursor_rectangle(x, y, 1, 20);
        editor.input.commit();
        editor.serial = editor.serial.wrapping_add(1);
        editor.from_ime = false;
    }
}

impl Dispatch2<ZwpTextInputV3, App> for Listener {
    fn event(
        &self,
        app: &mut App,
        input: &ZwpTextInputV3,
        event: Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let Some(editor) = app
            .ime
            .as_mut()
            .filter(|e| e.input == *input && e.epoch == app.shell.editor_epoch)
        else {
            return;
        };
        match event {
            Event::Enter { surface } if surface == editor.surface => {
                editor.entered = true;
                editor.synced = true;
            }
            Event::Leave { surface } if surface == editor.surface => {
                editor.entered = false;
                editor.enabled = false;
                editor.pending = Default::default();
                app.shell.edit_search("", "", 0);
                app.dirty = true;
            }
            _ if !editor.entered
                || !editor.enabled
                || !app.keyboard_focus
                || app.shell.search_text().is_none() => {}
            Event::PreeditString {
                text, cursor_begin, ..
            } => {
                let text = Zeroizing::new(text.unwrap_or_default());
                editor.pending.caret = usize::try_from(cursor_begin)
                    .ok()
                    .filter(|&i| text.is_char_boundary(i));
                editor.pending.preedit = text;
            }
            Event::CommitString { text } => {
                editor.pending.text = Zeroizing::new(text.unwrap_or_default())
            }
            Event::DeleteSurroundingText {
                before_length,
                after_length,
            } => {
                editor.pending.delete = before_length as usize;
                editor.pending.after = after_length as usize;
            }
            Event::Done { serial } => {
                // Apply even an out-of-date batch but defer state requests
                // until the compositor acknowledges our latest commit.
                let batch = std::mem::take(&mut editor.pending);
                if serial.wrapping_sub(editor.activated)
                    > editor.serial.wrapping_sub(editor.activated)
                {
                    return;
                }
                editor.synced = serial == editor.serial;
                {
                    app.shell
                        .edit_ime(&batch.text, &batch.preedit, batch.delete, batch.after);
                    app.shell.preedit_caret(batch.caret);
                    editor.from_ime = true;
                    app.dirty = true;
                    app.clear_input();
                }
            }
            _ => {}
        }
    }
}
