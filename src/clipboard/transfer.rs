//! A single incoming selection and bounded concurrent paste requests.
//! Every descriptor is nonblocking on our end and has an absolute deadline.
use super::history::{Bytes, Format, History};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{FileType, OFlags, fcntl_getfl, fcntl_setfl, fstat},
    pipe::{PipeFlags, pipe_with},
};
use std::{
    fs::File,
    io::{self, ErrorKind, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const TIMEOUT: Duration = Duration::from_secs(5);
const WRITERS: usize = 8;
const CHUNK: usize = 32 * 1024;

struct Input {
    pipe: File,
    format: Format,
    limit: usize,
    bytes: Zeroizing<Vec<u8>>,
    deadline: Instant,
}

impl Input {
    fn append(&mut self, chunk: &[u8]) {
        let total = self.bytes.len() + chunk.len();
        if total > self.bytes.capacity() {
            // Vec's ordinary reallocation can release a previous buffer
            // without erasing it. Replace it through Zeroizing instead.
            let size = (self.bytes.capacity() * 2).max(total).min(self.limit);
            let mut next = Zeroizing::new(Vec::with_capacity(size));
            next.extend_from_slice(&self.bytes);
            self.bytes = next;
        }
        self.bytes.extend_from_slice(chunk);
    }
}

struct Output {
    pipe: File,
    bytes: Bytes,
    position: usize,
    deadline: Instant,
}

#[derive(Default)]
pub(super) struct Transfers {
    input: Option<Input>,
    outputs: Vec<Output>,
}

#[derive(Default)]
pub(super) struct Ready {
    pub wayland: bool,
    pub commands: bool,
    input: bool,
    outputs: [bool; WRITERS],
}

fn nonblocking(fd: OwnedFd) -> Option<File> {
    let flags = fcntl_getfl(&fd).ok()?;
    fcntl_setfl(&fd, flags | OFlags::NONBLOCK).ok()?;
    Some(File::from(fd))
}

impl Transfers {
    pub fn cancel_read(&mut self) {
        self.input = None;
    }

    pub fn cancel_writes(&mut self) {
        self.outputs.clear();
    }

    pub fn request(&mut self, format: Format, limit: usize) -> Option<OwnedFd> {
        // Leave the producer's end blocking. Some clients expect a single
        // write to be able to transfer more than one pipe buffer.
        let (read, write) = pipe_with(PipeFlags::CLOEXEC).ok()?;
        self.input = Some(Input {
            pipe: nonblocking(read)?,
            format,
            limit,
            bytes: Zeroizing::new(Vec::new()),
            deadline: Instant::now() + TIMEOUT,
        });
        Some(write)
    }

    pub fn send(&mut self, fd: OwnedFd, bytes: Bytes) {
        if self.outputs.len() >= WRITERS {
            return;
        }
        // An untrusted recipient supplies this descriptor. Do not write
        // arbitrary files or devices, which can also stall nonblocking I/O.
        let Ok(stat) = fstat(&fd) else { return };
        if !matches!(
            FileType::from_raw_mode(stat.st_mode),
            FileType::Fifo | FileType::Socket
        ) {
            return;
        }
        let Some(pipe) = nonblocking(fd) else { return };
        self.outputs.push(Output {
            pipe,
            bytes,
            position: 0,
            deadline: Instant::now() + TIMEOUT,
        });
    }

    pub fn wait(
        &self,
        display: &impl std::os::fd::AsFd,
        wake: &UnixStream,
        flushing: bool,
        setup: Option<Instant>,
    ) -> io::Result<Ready> {
        let mut events = Vec::with_capacity(3 + self.outputs.len());
        let mut display_flags = PollFlags::IN;
        if flushing {
            display_flags |= PollFlags::OUT;
        }
        events.push(PollFd::new(display, display_flags));
        events.push(PollFd::new(wake, PollFlags::IN));
        if let Some(input) = &self.input {
            events.push(PollFd::new(&input.pipe, PollFlags::IN));
        }
        let start = events.len();
        events.extend(
            self.outputs
                .iter()
                .map(|out| PollFd::new(&out.pipe, PollFlags::OUT)),
        );
        let deadline = setup
            .into_iter()
            .chain(self.input.as_ref().map(|input| input.deadline))
            .chain(self.outputs.iter().map(|out| out.deadline))
            .min();
        let timeout = deadline
            .map(|end| Timespec::try_from(end.saturating_duration_since(Instant::now())).unwrap());
        if let Err(err) = poll(&mut events, timeout.as_ref()) {
            return if err == rustix::io::Errno::INTR {
                Ok(Ready::default())
            } else {
                Err(err.into())
            };
        }
        let display = events[0].revents();
        if display.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
            return Err(ErrorKind::BrokenPipe.into());
        }
        let mut result = Ready {
            wayland: display.contains(PollFlags::IN),
            commands: !events[1].revents().is_empty(),
            input: self.input.is_some() && !events[2].revents().is_empty(),
            ..Default::default()
        };
        for (slot, event) in result.outputs.iter_mut().zip(&events[start..]) {
            *slot = !event.revents().is_empty();
        }
        Ok(result)
    }

    pub fn advance(&mut self, ready: &Ready, history: &mut History) -> bool {
        let now = Instant::now();
        let mut writers = ready.outputs.iter();
        self.outputs.retain_mut(|out| {
            let writable = *writers.next().unwrap();
            if out.deadline <= now {
                return false;
            }
            if !writable {
                return true;
            }
            let end = (out.position + CHUNK).min(out.bytes.len());
            match out.pipe.write(&out.bytes[out.position..end]) {
                Ok(0) => false,
                Ok(n) => {
                    out.position += n;
                    out.position < out.bytes.len()
                }
                Err(err) => matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted),
            }
        });
        let Some(mut input) = self.input.take() else {
            return false;
        };
        if input.deadline <= now {
            return false;
        }
        if ready.input {
            let mut buffer = Zeroizing::new([0; CHUNK]);
            match input.pipe.read(&mut *buffer) {
                Ok(0) => return history.insert(input.format, input.bytes),
                Ok(n) if input.bytes.len() + n <= input.limit => input.append(&buffer[..n]),
                Err(err)
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                _ => return false,
            }
        }
        self.input = Some(input);
        false
    }
}
