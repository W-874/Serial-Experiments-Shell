//! BlueZ can ask an agent about devices other than the one being paired.
//! Check the device before inspecting any pairing data.
use super::{Challenge, Path, Request, valid_uuid};
use dbus::{Message, arg::ArgType};
use zeroize::Zeroizing;

pub(super) const MANAGER_PATH: &str = "/org/bluez";
pub(super) const MANAGER: &str = "org.bluez.AgentManager1";
pub(super) const AGENT: &str = "org.bluez.Agent1";

pub(super) fn parse(msg: &Message, selected: &Path) -> Option<Request> {
    let member = msg.member()?;
    let mut args = msg.iter_init();
    match &*member {
        "Cancel" => return (args.arg_type() == ArgType::Invalid).then_some(Request::Cancel(None)),
        "Release" => return (args.arg_type() == ArgType::Invalid).then_some(Request::Release),
        _ => {}
    }
    if &args.read::<Path>().ok()? != selected {
        return None;
    }
    let challenge = match &*member {
        "RequestPinCode" => Challenge::Pin,
        "RequestPasskey" => Challenge::Passkey,
        "RequestConfirmation" => {
            let number = args.read::<u32>().ok()?;
            (number <= 999_999).then_some(Challenge::Confirm(number))?
        }
        "RequestAuthorization" => Challenge::Authorize,
        "AuthorizeService" => {
            let uuid = args.read::<&str>().ok()?;
            valid_uuid(uuid).then(|| Challenge::AuthorizeService(uuid.to_owned()))?
        }
        "DisplayPinCode" => {
            let pin = args.read::<&str>().ok()?;
            if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Challenge::DisplayPin(Zeroizing::new(pin.to_owned()))
        }
        "DisplayPasskey" => {
            let number = args.read::<u32>().ok()?;
            let entered = args.read::<u16>().ok()?;
            (number <= 999_999 && entered <= 6).then_some(Challenge::DisplayKey(number, entered))?
        }
        _ => return None,
    };
    (args.arg_type() == ArgType::Invalid).then_some(Request::Ask(challenge, None))
}
