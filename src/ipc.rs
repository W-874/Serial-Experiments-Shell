//! Session-local v1 IPC. Streams carry observations and fixed hardware keys.
//! Neither socket exposes general execution or credentials.
pub(crate) mod observe;
pub use observe::{observe, shortcut, topics};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io,
    os::{
        linux::net::SocketAddrExt,
        unix::{
            fs::{DirBuilderExt, FileTypeExt, MetadataExt},
            net::{SocketAddr, UnixDatagram, UnixListener},
        },
    },
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Open,
    Toggle,
    Close,
    Reload,
    Wallpaper,
    WallpaperInfo,
    Stats,
    Quit,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Request {
    pub v: u8,
    pub request_id: u64,
    pub op: Op,
    pub panel: Option<String>,
    pub output: Option<String>,
}
impl Request {
    pub fn new(op: Op, panel: Option<String>, output: Option<String>) -> Self {
        let id = request_id();
        Self {
            v: 1,
            request_id: id,
            op,
            panel,
            output,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.v != 1 {
            return Err("unsupported-version".into());
        }
        if matches!(self.op, Op::Open | Op::Toggle) {
            if self
                .panel
                .as_deref()
                .and_then(crate::config::Module::from_panel)
                .is_none()
            {
                return Err("invalid-panel".into());
            }
        } else if self.panel.is_some()
            || self.output.is_some() && !matches!(self.op, Op::Wallpaper | Op::WallpaperInfo)
        {
            return Err("invalid-arguments".into());
        }
        Ok(())
    }
}

fn request_id() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

fn directory() -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR unavailable"))?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    let mut name = String::new();
    for byte in display.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
            name.push(byte as char);
        } else {
            name.push_str(&format!("%{byte:02x}"));
        }
    }
    let path = base.join(format!("ses-{name}"));
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&path)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_dir()
        || meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o077 != 0
    {
        return Err(io::Error::other(
            "SES runtime directory must be private (0700)",
        ));
    }
    Ok(path)
}

/// A deferred reply keeps the original request id and address, without
/// duplicating the socket or moving a client into a background worker.
pub(crate) struct Reply {
    id: u64,
    addr: SocketAddr,
    socket: std::rc::Rc<UnixDatagram>,
}
impl Reply {
    pub fn send(self, result: Result<Value, String>) {
        let response = match result {
            Ok(v) => json!({"v":1,"requestId":self.id,"ok":true,"result":v}),
            Err(error) => json!({"v":1,"requestId":self.id,"ok":false,"error":error}),
        };
        let _ = self
            .socket
            .send_to_addr(response.to_string().as_bytes(), &self.addr);
    }
}

pub(crate) struct Server {
    _lock: File,
    path: PathBuf,
    events: PathBuf,
    pub listener: UnixListener,
    pub socket: std::rc::Rc<UnixDatagram>,
}

impl Server {
    pub fn bind() -> io::Result<Self> {
        let dir = directory()?;
        let lock = File::open(&dir)?;
        lock.try_lock()
            .map_err(|_| io::Error::other("SES already running on this display"))?;
        let path = dir.join("v1.sock");
        let events = dir.join(observe::NAME);
        for path in [&path, &events] {
            if let Ok(meta) = fs::symlink_metadata(path) {
                if !meta.file_type().is_socket() {
                    return Err(io::Error::other("unexpected file at SES socket path"));
                }
                fs::remove_file(path)?;
            }
        }
        let socket = UnixDatagram::bind(&path)?;
        let listener = UnixListener::bind(&events)?;
        listener.set_nonblocking(true)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            _lock: lock,
            events,
            listener,
            path,
            socket: std::rc::Rc::new(socket),
        })
    }
    pub fn drain(&self, mut handle: impl FnMut(Request, Reply)) -> io::Result<()> {
        let mut bytes = [0u8; 2049];
        for _ in 0..32 {
            let (len, addr) = match self.socket.recv_from(&mut bytes) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                r => r?,
            };
            if addr.is_unnamed() {
                continue;
            }
            let parsed = serde_json::from_slice::<Request>(&bytes[..len]);
            let id = parsed.as_ref().map_or(0, |r| r.request_id);
            let reply = Reply {
                id,
                addr,
                socket: self.socket.clone(),
            };
            match parsed {
                Ok(req) if len <= 2048 => match req.validate() {
                    Ok(()) => handle(req, reply),
                    Err(error) => reply.send(Err(error)),
                },
                _ => reply.send(Err("invalid-frame".into())),
            }
        }
        Ok(())
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(&self.events);
    }
}

pub fn send(req: Request) -> Result<Value, String> {
    req.validate()?;
    fn exchange(req: &Request) -> io::Result<Value> {
        let path = directory()?.join("v1.sock");
        let name = format!("ses-{}-{}", std::process::id(), req.request_id);
        let client = UnixDatagram::bind_addr(&SocketAddr::from_abstract_name(name)?)?;
        client.set_read_timeout(Some(Duration::from_secs(if req.op == Op::Reload {
            10
        } else {
            2
        })))?;
        client.set_write_timeout(Some(Duration::from_secs(2)))?;
        client.connect(path)?;
        client.send(&serde_json::to_vec(req)?)?;
        let mut data = [0u8; 65536];
        let n = client.recv(&mut data)?;
        Ok(serde_json::from_slice(&data[..n])?)
    }
    let reply = exchange(&req).map_err(|e| format!("SES IPC: {e}"))?;
    if reply["v"] != 1 || reply["requestId"] != req.request_id {
        return Err("invalid response".into());
    }
    if reply["ok"] != true {
        return Err(reply["error"]
            .as_str()
            .unwrap_or("command failed")
            .to_string());
    }
    Ok(reply["result"].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_declared_commands_and_panels() {
        let mut req = Request::new(Op::Open, Some("hub".into()), None);
        assert!(req.validate().is_ok());
        req.v = 2;
        assert!(req.validate().is_err());
        req.v = 1;
        req.panel = Some("exec".into());
        assert!(req.validate().is_err());
        req.op = Op::Reload;
        assert!(req.validate().is_err());
        assert!(
            serde_json::from_str::<Request>(
                r#"{"v":1,"op":"open","requestId":1,"panel":"audio","password":"bad"}"#
            )
            .is_err()
        );
    }
}
