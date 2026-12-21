//! Stream requests observe a topic or issue one allowlisted hardware key.
//! Only established read-only subscriptions are safe to retry.
use super::{directory, request_id};
use crate::{backend::Shortcut, config::Module};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

pub(crate) const NAME: &str = "v1.events";
pub(crate) const LIMIT: usize = 1024;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Operation {
    Get,
    Subscribe,
    Key,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Query {
    pub v: u8,
    pub request_id: u64,
    pub op: Operation,
    pub topic: String,
}
impl Query {
    pub fn module(&self) -> Result<Module, &'static str> {
        if self.v != 1 {
            return Err("unsupported-version");
        }
        if self.op == Operation::Key {
            return Shortcut::parse(&self.topic).map(Shortcut::module);
        }
        use Module::*;
        match self.topic.as_str() {
            "session" => Ok(Power),
            id => Module::parse(id)
                .filter(|kind| {
                    matches!(
                        kind,
                        Audio
                            | Mic
                            | Battery
                            | PowerProfiles
                            | Brightness
                            | Network
                            | Bluetooth
                            | Media
                            | Notifications
                            | Tray
                    )
                })
                .ok_or("invalid-topic"),
        }
    }
}

enum End {
    Closed,
    Retry(io::Error),
    Failed(String),
}
impl From<io::Error> for End {
    fn from(error: io::Error) -> Self {
        Self::Retry(error)
    }
}

fn read(query: &Query, established: &mut bool) -> Result<(), End> {
    use rustix::event::{PollFd, PollFlags, poll};
    let stream = UnixStream::connect(directory()?.join(NAME))?;
    stream.set_read_timeout(Some(TIMEOUT + Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut stream = BufReader::new(stream);
    let mut bytes = serde_json::to_vec(query).map_err(io::Error::from)?;
    bytes.push(b'\n');
    stream.get_mut().write_all(&bytes)?;
    let stdout = io::stdout();
    let mut first = true;
    loop {
        if !first && stream.buffer().is_empty() {
            // A pipe consumer can exit even when no new device event arrives.
            let mut fds = [
                PollFd::new(stream.get_ref(), PollFlags::IN),
                PollFd::new(&stdout, PollFlags::empty()),
            ];
            match poll(&mut fds, None) {
                Err(rustix::io::Errno::INTR) => continue,
                Err(err) => return Err(io::Error::from(err).into()),
                Ok(_) => {}
            }
            if !fds[1].revents().is_empty() {
                return Err(End::Closed);
            }
        }
        bytes.clear();
        let size = (&mut stream).take(4097).read_until(b'\n', &mut bytes)?;
        if size == 0 {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        if size > 4096 || !bytes.ends_with(b"\n") {
            return Err(End::Failed("invalid-frame".into()));
        }
        let reply: Value =
            serde_json::from_slice(&bytes).map_err(|_| End::Failed("invalid-frame".into()))?;
        if reply["v"] != 1 || reply["requestId"] != query.request_id {
            return Err(End::Failed("invalid response".into()));
        }
        if reply["end"] == true && query.op == Operation::Subscribe {
            return Ok(());
        }
        if reply["ok"] != true {
            return Err(End::Failed(
                reply["error"].as_str().unwrap_or("unavailable").into(),
            ));
        }
        let mut out = stdout.lock();
        if let Err(error) = writeln!(out, "{}", reply["result"]).and_then(|_| out.flush()) {
            return Err(if error.kind() == io::ErrorKind::BrokenPipe {
                End::Closed
            } else {
                End::Failed(error.to_string())
            });
        }
        if query.op != Operation::Subscribe {
            return Ok(());
        }
        first = false;
        *established = true;
    }
}

/// A daemon restart invalidates every previous observation. Reconnect with
/// bounded backoff, and emit a new initial snapshot even if values coincide.
pub fn observe(topic: String, subscribe: bool) -> Result<(), String> {
    exchange(
        topic,
        if subscribe {
            Operation::Subscribe
        } else {
            Operation::Get
        },
    )
}

pub fn shortcut(key: String) -> Result<(), String> {
    exchange(key, Operation::Key)
}

fn exchange(topic: String, op: Operation) -> Result<(), String> {
    let mut query = Query {
        v: 1,
        request_id: 0,
        topic,
        op,
    };
    query.module()?;
    let mut retries = 0;
    let mut started = false;
    loop {
        query.request_id = request_id();
        let mut established = false;
        match read(&query, &mut established) {
            Ok(()) | Err(End::Closed) => return Ok(()),
            Err(End::Failed(message)) => return Err(message),
            Err(End::Retry(error)) => {
                if established {
                    started = true;
                    retries = 0;
                }
                if op != Operation::Subscribe || !started || retries == 7 {
                    return Err(format!("SES IPC: {error}"));
                }
                std::thread::sleep(Duration::from_millis(100 << retries.min(5)));
                retries += 1;
            }
        }
    }
}
