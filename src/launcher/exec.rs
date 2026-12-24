//! Parse the desktop entry command grammar. There is no shell lexer,
//! environment substitution, query interpolation, or user supplied argv.
use super::Settings;
use dbus::{
    Message, MessageType,
    arg::{PropMap, Variant},
    channel::Channel,
    strings::BusName,
};
use rustix::fs::{Access, access};
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const MAX_LEN: usize = 16 * 1024;
const MAX_WORDS: usize = 256;

#[derive(Clone)]
pub(super) enum Target {
    Direct {
        args: Vec<String>,
        cwd: Option<PathBuf>,
        terminal: bool,
    },
    Bus {
        destination: String,
        action: Option<String>,
        fallback: Option<Box<Target>>,
    },
}

pub(super) fn is_program(s: &str) -> bool {
    !s.is_empty()
        && !s.contains('=')
        && !s.chars().any(char::is_control)
        && (Path::new(s).is_absolute() || !s.contains('/'))
}

pub(super) fn resolve(s: &str) -> Option<PathBuf> {
    if !is_program(s) {
        return None;
    }
    let executable = |p: &Path| p.is_file() && access(p, Access::EXEC_OK).is_ok();
    let path = Path::new(s);
    if path.is_absolute() {
        return executable(path).then(|| path.to_owned());
    }
    env::split_paths(&env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .take(128)
        .map(|p| p.join(s))
        .find(|p| executable(p))
}

// The desktop key's backslash escapes were already decoded by the reader.
// Double-quoted arguments are unquoted here, before expanding field codes.
fn words(command: &str) -> Option<Vec<(String, bool)>> {
    if command.len() > MAX_LEN || command.contains(['\0', '\n', '\r']) {
        return None;
    }
    let mut chars = command.chars().peekable();
    let mut words = Vec::new();
    while let Some(first) = chars.peek().copied() {
        if matches!(first, ' ' | '\t') {
            chars.next();
            continue;
        }
        if words.len() >= MAX_WORDS {
            return None;
        }
        let mut word = String::new();
        let quoted = first == '"';
        if quoted {
            chars.next();
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => match chars.next()? {
                        c @ ('"' | '\\' | '$' | '\u{60}') => word.push(c),
                        _ => return None,
                    },
                    '$' | '\u{60}' => return None,
                    c => word.push(c),
                }
            }
            if chars.peek().is_some_and(|c| !matches!(*c, ' ' | '\t')) {
                return None;
            }
        } else {
            while let Some(c) = chars.next_if(|c| !matches!(*c, ' ' | '\t')) {
                if c.is_control() || "\"'\\><~|&;$*?#()\u{60}".contains(c) {
                    return None;
                }
                word.push(c);
            }
        }
        words.push((word, quoted));
    }
    Some(words)
}

pub(super) fn argv(
    command: &str,
    name: &str,
    icon: Option<&str>,
    path: &Path,
) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut file_code = false;
    let mut total = 0;
    for (i, (word, quoted)) in words(command)?.into_iter().enumerate() {
        if i != 0 && !quoted && word == "%i" {
            if let Some(icon) = icon {
                total += 6 + icon.len();
                if total > MAX_LEN || args.len() + 2 > MAX_WORDS {
                    return None;
                }
                args.push("--icon".to_owned());
                args.push(icon.to_owned());
            }
            continue;
        }
        let mut arg = String::new();
        let mut chars = word.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                arg.push(c);
                continue;
            }
            match chars.next()? {
                '%' => arg.push('%'),
                _ if i == 0 || quoted => return None,
                'c' => arg.push_str(name),
                'k' => arg.push_str(path.to_str()?),
                // This launcher never supplies files, URLs or the search text.
                code @ ('f' | 'F' | 'u' | 'U') => {
                    if file_code || (code.is_ascii_uppercase() && word.len() != 2) {
                        return None;
                    }
                    file_code = true;
                }
                'd' | 'D' | 'n' | 'N' | 'v' | 'm' => (),
                _ => return None,
            }
            if arg.len() > MAX_LEN {
                return None;
            }
        }
        if i == 0 && !is_program(&arg) {
            return None;
        }
        if quoted || !arg.is_empty() {
            total += arg.len();
            if total > MAX_LEN || args.len() == MAX_WORDS {
                return None;
            }
            args.push(arg);
        }
    }
    (!args.is_empty()).then_some(args)
}

fn terminal(settings: &Settings) -> Option<Command> {
    if let Some((first, rest)) = settings.terminal.split_first() {
        settings.validate().ok()?;
        let mut cmd = Command::new(resolve(first)?);
        cmd.args(rest);
        return Some(cmd);
    }
    for (program, prefix) in [
        ("xdg-terminal-exec", &[][..]),
        ("foot", &["--"]),
        ("alacritty", &["-e"]),
        ("kitty", &["--"]),
        ("wezterm", &["start", "--"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xterm", &["-e"]),
    ] {
        if let Some(path) = resolve(program) {
            let mut cmd = Command::new(path);
            cmd.args(prefix);
            return Some(cmd);
        }
    }
    None
}

impl Target {
    pub(super) fn bus(path: &Path, action: Option<&str>, command: Option<Self>) -> Option<Self> {
        let destination = path.file_stem()?.to_str()?;
        if destination.starts_with(':') || BusName::new(destination).is_err() {
            return None;
        }
        Some(Self::Bus {
            destination: destination.to_owned(),
            action: action.map(str::to_owned),
            fallback: command.map(Box::new),
        })
    }

    pub(super) fn graphical(&self) -> bool {
        match self {
            Self::Direct { terminal, args, .. } => {
                !terminal && args.first().and_then(|s| resolve(s)).is_some()
            }
            Self::Bus { fallback, .. } => !matches!(
                fallback.as_deref(),
                Some(Self::Direct { terminal: true, .. })
            ),
        }
    }

    pub(super) fn start(
        &self,
        settings: &Settings,
        id: &str,
        token: Option<&str>,
    ) -> Result<(), &'static str> {
        match self {
            Self::Bus {
                destination,
                action,
                fallback,
            } => match activate(destination, action.as_deref(), token) {
                Ok(()) => Ok(()),
                Err(Activation::Unavailable) => fallback
                    .as_deref()
                    .ok_or("无法通过 D-Bus 连接应用，桌面条目缺少可用的 Exec")?
                    .start(settings, id, token),
                Err(Activation::Failed) => Err("D-Bus 启动请求被拒绝或未收到回复"),
            },
            Self::Direct {
                args,
                cwd,
                terminal: in_terminal,
            } => {
                let Some((program, args)) = args.split_first() else {
                    return Err("应用启动参数无效");
                };
                let path = resolve(program).ok_or("找不到可执行程序")?;
                let mut cmd = if *in_terminal {
                    let mut cmd = terminal(settings).ok_or("找不到可用的终端")?;
                    cmd.arg(path);
                    cmd
                } else {
                    Command::new(path)
                };
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                }
                super::service::start(cmd.args(args), id, token)
            }
        }
    }
}

// Retry only a request known not to have reached a usable method. In
// particular a timeout after sending can mean the application already ran.
#[derive(Debug, Eq, PartialEq)]
enum Activation {
    Unavailable,
    Failed,
}

fn activation_error(name: Option<&str>) -> Activation {
    match name {
        Some(
            "org.freedesktop.DBus.Error.ServiceUnknown"
            | "org.freedesktop.DBus.Error.NameHasNoOwner"
            | "org.freedesktop.DBus.Error.UnknownMethod"
            | "org.freedesktop.DBus.Error.UnknownObject"
            | "org.freedesktop.DBus.Error.UnknownInterface",
        ) => Activation::Unavailable,
        _ => Activation::Failed,
    }
}

fn activate(
    destination: &str,
    action: Option<&str>,
    token: Option<&str>,
) -> Result<(), Activation> {
    let address = env::var("DBUS_SESSION_BUS_ADDRESS")
        .ok()
        .or_else(|| {
            let runtime = env::var("XDG_RUNTIME_DIR").ok()?;
            runtime
                .starts_with('/')
                .then(|| format!("unix:path={runtime}/bus"))
        })
        .ok_or(Activation::Unavailable)?;
    if !address.starts_with("unix:") || address.contains(';') {
        return Err(Activation::Failed);
    }
    let mut bus = Channel::open_private(&address).map_err(|e| match e.name() {
        Some("org.freedesktop.DBus.Error.FileNotFound" | "org.freedesktop.DBus.Error.NoServer") => {
            Activation::Unavailable
        }
        _ => Activation::Failed,
    })?;
    bus.register().map_err(|_| Activation::Failed)?;
    let object = format!("/{}", destination.replace('.', "/").replace('-', "_"));
    let method = if action.is_some() {
        "ActivateAction"
    } else {
        "Activate"
    };
    let msg = Message::new_method_call(destination, object, "org.freedesktop.Application", method)
        .map_err(|_| Activation::Failed)?;
    let mut platform = PropMap::new();
    if let Some(token) = token {
        platform.insert(
            "activation-token".into(),
            Variant(Box::new(token.to_owned())),
        );
    }
    let msg = match action {
        Some(key) => msg.append3(key, Vec::<Variant<String>>::new(), platform),
        None => msg.append1(platform),
    };
    let reply = bus
        .send_with_reply_and_block(msg, Duration::from_secs(5))
        .map_err(|e| activation_error(e.name()))?;
    (reply.msg_type() == MessageType::MethodReturn)
        .then_some(())
        .ok_or(Activation::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_delivery_and_rejections_never_retry_exec() {
        for name in [
            "AccessDenied",
            "AuthFailed",
            "NoReply",
            "Timeout",
            "Disconnected",
            "Failed",
            "Spawn.ChildExited",
        ] {
            assert_eq!(
                activation_error(Some(&format!("org.freedesktop.DBus.Error.{name}"))),
                Activation::Failed
            );
        }
        assert_eq!(activation_error(None), Activation::Failed);
        for name in ["ServiceUnknown", "UnknownMethod"] {
            assert_eq!(
                activation_error(Some(&format!("org.freedesktop.DBus.Error.{name}"))),
                Activation::Unavailable
            );
        }
    }
}
