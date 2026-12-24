//! The official greetd types, with bounded, wipeable framing. No Debug logging.
use greetd_ipc::{AuthMessageType as Kind, Request, Response};
use ses_auth_ui::{Dialog, Event};
use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    sync::mpsc,
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

fn send(s: &mut UnixStream, mut request: Request) -> io::Result<()> {
    // 480 bytes of input fit even if JSON escapes each byte.
    let mut body = Zeroizing::new(Vec::with_capacity(4096));
    let encoded = serde_json::to_writer(&mut *body, &request);
    if let Request::PostAuthMessageResponse { response: Some(v) } = &mut request {
        v.zeroize()
    }
    encoded?;
    if body.len() > 65536 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    s.write_all(&(body.len() as u32).to_ne_bytes())?;
    s.write_all(&body)
}
fn receive(s: &mut UnixStream, d: Option<&Dialog>) -> io::Result<Response> {
    let start = Instant::now();
    let mut fill = |mut data: &mut [u8]| {
        while !data.is_empty() {
            if d.is_some_and(Dialog::cancelled)
                || start.elapsed() > Duration::from_secs(if d.is_some() { 610 } else { 5 })
            {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            match s.read(data) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => data = &mut data[n..],
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    };
    let mut size = [0; 4];
    fill(&mut size)?;
    let len = u32::from_ne_bytes(size) as usize;
    if len > 65536 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Zeroizing::new(vec![0; len]);
    fill(&mut bytes)?;
    serde_json::from_slice(&bytes).map_err(|_| io::ErrorKind::InvalidData.into())
}
pub fn login(d: &Dialog, mut stream: UnixStream, user: String, command: Vec<String>) -> Event {
    let mut committed = false;
    let exchange = || -> io::Result<Event> {
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        stream.set_read_timeout(Some(Duration::from_millis(150)))?;
        send(
            &mut stream,
            Request::CreateSession {
                username: user.clone(),
            },
        )?;
        for _ in 0..128 {
            match receive(&mut stream, Some(d))? {
                Response::AuthMessage {
                    auth_message_type: kind,
                    auth_message: label,
                } => {
                    let response = match kind {
                        Kind::Info | Kind::Error => {
                            if !d.send(Event::Message(label, matches!(kind, Kind::Error))) {
                                return Ok(Event::Failed);
                            }
                            None
                        }
                        Kind::Secret | Kind::Visible => {
                            let Some(mut text) = d.question(label, matches!(kind, Kind::Visible))
                            else {
                                return Ok(Event::Failed);
                            };
                            Some(std::mem::take(&mut *text))
                        }
                    };
                    send(&mut stream, Request::PostAuthMessageResponse { response })?;
                }
                Response::Success => {
                    // The UI validates the inactivity deadline before authorizing
                    // handoff. Once scheduled, greetd has no rollback operation.
                    let (tx, rx) = mpsc::sync_channel(1);
                    if !d.send(Event::Prepared(tx)) || rx.recv().is_err() {
                        return Ok(Event::Failed);
                    }
                    committed = true;
                    send(
                        &mut stream,
                        Request::StartSession {
                            cmd: command,
                            env: vec![],
                        },
                    )?;
                    return Ok(match receive(&mut stream, None)? {
                        Response::Success => Event::Accepted,
                        _ => Event::Failed,
                    });
                }
                Response::Error { .. } => return Ok(Event::Failed),
            }
        }
        Ok(Event::Failed)
    };
    let result = exchange();
    if !committed {
        // Errors also retire the pending greetd transaction. Wait for the
        // cancellation reply before permitting a subsequent CreateSession.
        if send(&mut stream, Request::CancelSession).is_ok() {
            let _ = receive(&mut stream, None);
        }
    }
    result.unwrap_or(Event::Disconnected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ses_auth_ui::{Attempt, Key, View};
    use std::thread;
    fn read(s: &mut UnixStream) -> Request {
        let mut len = [0; 4];
        s.read_exact(&mut len).unwrap();
        let mut body = vec![0; u32::from_ne_bytes(len) as usize];
        s.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }
    fn reply(s: &mut UnixStream, r: Response) {
        let bytes = serde_json::to_vec(&r).unwrap();
        s.write_all(&(bytes.len() as u32).to_ne_bytes()).unwrap();
        s.write_all(&bytes).unwrap();
    }
    #[test]
    fn multi_step_handoff_and_refusal() {
        for ok in [false, true] {
            let (s, mut server) = UnixStream::pair().unwrap();
            let mock = thread::spawn(move || {
                assert!(matches!(read(&mut server), Request::CreateSession { .. }));
                for kind in [Kind::Info, Kind::Secret, Kind::Visible] {
                    let info = matches!(kind, Kind::Info);
                    reply(
                        &mut server,
                        Response::AuthMessage {
                            auth_message_type: kind,
                            auth_message: "prompt".into(),
                        },
                    );
                    let Request::PostAuthMessageResponse { response } = read(&mut server) else {
                        panic!()
                    };
                    assert_eq!(response.is_none(), info);
                }
                reply(&mut server, Response::Success);
                assert!(matches!(read(&mut server), Request::StartSession { .. }));
                reply(
                    &mut server,
                    if ok {
                        Response::Success
                    } else {
                        Response::Error {
                            error_type: greetd_ipc::ErrorType::Error,
                            description: String::new(),
                        }
                    },
                );
            });
            let mut a = Attempt::start(
                smithay_client_toolkit::reexports::calloop::ping::make_ping()
                    .unwrap()
                    .0,
                move |d| login(d, s, "guest".into(), vec![]),
            );
            let mut v = View::default();
            let start = Instant::now();
            loop {
                assert!(start.elapsed() < Duration::from_secs(3));
                match a.poll(&mut v) {
                    Some(Event::Prepared(tx)) => tx.send(()).unwrap(),
                    Some(e) => {
                        assert_eq!(matches!(e, Event::Accepted), ok);
                        break;
                    }
                    None if v.field.shown && !v.busy && !v.prompt.is_empty() => {
                        v.field.edit(Key::Reveal);
                        a.submit(&mut v);
                        a.submit(&mut v)
                    }
                    _ => thread::sleep(Duration::from_millis(2)),
                }
            }
            mock.join().unwrap();
        }
    }
    #[test]
    fn oversize_and_eof_never_succeed() {
        for n in [65537u32, 5] {
            let (mut a, mut b) = UnixStream::pair().unwrap();
            b.write_all(&n.to_ne_bytes()).unwrap();
            drop(b);
            assert!(receive(&mut a, None).is_err());
        }
    }
}

#[cfg(test)]
#[test]
fn cancellation_sends_no_session_command() {
    use ses_auth_ui::{Attempt, View};
    let (s, mut server) = UnixStream::pair().unwrap();
    let mut a = Attempt::start(
        smithay_client_toolkit::reexports::calloop::ping::make_ping()
            .unwrap()
            .0,
        move |d| login(d, s, "guest".into(), vec![]),
    );
    let read = |s: &mut UnixStream| {
        let mut len = [0; 4];
        s.read_exact(&mut len).unwrap();
        let mut body = vec![0; u32::from_ne_bytes(len) as usize];
        s.read_exact(&mut body).unwrap();
        serde_json::from_slice::<Request>(&body).unwrap()
    };
    server
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    assert!(matches!(read(&mut server), Request::CreateSession { .. }));
    let bytes = serde_json::to_vec(&Response::AuthMessage {
        auth_message_type: Kind::Secret,
        auth_message: "prompt".into(),
    })
    .unwrap();
    server
        .write_all(&(bytes.len() as u32).to_ne_bytes())
        .unwrap();
    server.write_all(&bytes).unwrap();
    let mut v = View::default();
    for _ in 0..100 {
        a.poll(&mut v);
        if v.field.shown {
            break;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    assert!(v.field.shown);
    drop(a);
    assert!(matches!(read(&mut server), Request::CancelSession));
}
