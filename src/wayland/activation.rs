//! Bind a compositor token to a single explicit invocation. The service
//! checks the original card generation again after the compositor replies.
use super::{Action, App, Duration, Instant, WlSeat};
use crate::backend::Command;
use smithay_client_toolkit::dispatch2::Dispatch2;
use wayland_client::{Connection, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{Event, XdgActivationTokenV1},
    xdg_activation_v1::XdgActivationV1,
};

pub(super) struct Activation {
    pub manager: Option<XdgActivationV1>,
    pub pending: Option<(Instant, XdgActivationTokenV1, Command, u64)>,
}
impl App {
    pub(super) fn activate_card(
        &mut self,
        action: &Action,
        serial: u32,
        seat: Option<WlSeat>,
    ) -> bool {
        let Action::Device(cmd @ (Command::InvokeNotice(..) | Command::OpenNoticeApp(_))) = action
        else {
            return false;
        };
        let (Some(manager), Some(seat)) = (&self.activation.manager, seat) else {
            return false;
        };
        if self.activation.pending.is_some() {
            return true;
        }
        let token = manager.get_activation_token(&self.wl.qh, Token);
        token.set_serial(serial, &seat);
        token.commit();
        self.activation.pending = Some((
            Instant::now() + Duration::from_millis(250),
            token,
            *cmd,
            self.shell.editor_epoch,
        ));
        true
    }
    pub(super) fn complete_card(&mut self, value: Option<String>) {
        if let Some((_, token, cmd, epoch)) = self.activation.pending.take() {
            token.destroy();
            if self.shell.editor_epoch == epoch {
                self.shell
                    .invoke_notice(cmd, value.filter(|v| !v.is_empty() && v.len() <= 4096));
            }
            self.dirty = true;
        }
    }
}
struct Token;
impl Dispatch2<XdgActivationTokenV1, App> for Token {
    fn event(
        &self,
        app: &mut App,
        token: &XdgActivationTokenV1,
        event: Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let Event::Done { token: value } = event
            && app
                .activation
                .pending
                .as_ref()
                .is_some_and(|p| p.1 == *token)
        {
            app.complete_card(Some(value));
        }
    }
}
