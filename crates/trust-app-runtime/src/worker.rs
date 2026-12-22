//! One outstanding call on private pipes to the operator-installed sibling.
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
};
use std::{
    io::{self, Read, Write},
    os::fd::{AsFd, OwnedFd},
    process::{Child, Stdio},
    time::{Duration, Instant},
};

const MAX_FRAME: usize = 256 * 1024;
const STARTUP: Duration = Duration::from_secs(2);
const CALL: Duration = Duration::from_millis(250);

fn nonblocking(pipe: &impl AsFd) -> io::Result<()> {
    fcntl_setfl(pipe, fcntl_getfl(pipe)? | OFlags::NONBLOCK)?;
    Ok(())
}

// A short transfer never renews the budget. Poll alone is insufficient for
// writes larger than the available space in the kernel pipe buffer.
fn wait(pipe: &impl AsFd, flags: PollFlags, end: Instant) -> io::Result<()> {
    loop {
        let left = end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        let timeout = Timespec::try_from(left).unwrap();
        match poll(&mut [PollFd::new(pipe, flags)], Some(&timeout)) {
            Ok(0) => return Err(io::ErrorKind::TimedOut.into()),
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => return Err(e.into()),
        }
    }
}

fn send(pipe: &mut (impl Write + AsFd), mut bytes: &[u8], end: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        wait(pipe, PollFlags::OUT, end)?;
        match pipe.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn receive(pipe: &mut (impl Read + AsFd), mut bytes: &mut [u8], end: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        wait(pipe, PollFlags::IN, end)?;
        match pipe.read(bytes) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => bytes = &mut bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn expect(child: &mut Child, expected: &[u8; 4], end: Instant) -> io::Result<()> {
    let mut header = [0; 4];
    receive(child.stdout.as_mut().unwrap(), &mut header, end)?;
    if &header != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

/// A host adapter can detect EOF while a participant reviews a request.
/// The adapter cannot read or write the worker protocol.
pub struct Watch(OwnedFd);

impl Watch {
    pub fn idle(&self) -> bool {
        idle(&self.0)
    }
}
fn idle(output: &impl AsFd) -> bool {
    matches!(
        poll(
            &mut [PollFd::new(output, PollFlags::IN)],
            Some(&Timespec::default())
        ),
        Ok(0)
    )
}

pub struct Worker {
    child: Option<Child>,
}

impl Worker {
    pub fn spawn(package: &[u8]) -> io::Result<Self> {
        let end = Instant::now() + STARTUP;
        if package.is_empty() || package.len() > crate::admission::MAX_PACKAGE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let child = crate::helper::Helper::Worker.spawn(|command| {
            command
                .arg("--load")
                .env_clear()
                .current_dir("/")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
        })?;
        let mut worker = Self { child: Some(child) };
        let child = worker.child.as_mut().unwrap();
        nonblocking(child.stdin.as_ref().unwrap())?;
        nonblocking(child.stdout.as_ref().unwrap())?;
        expect(child, b"TNR2", end)?;
        let input = child.stdin.as_mut().unwrap();
        send(input, &(package.len() as u32).to_le_bytes(), end)?;
        send(input, package, end)?;
        expect(child, b"TNA1", end)?;
        Ok(worker)
    }

    // Between calls neither a queued reply nor EOF is valid.
    pub fn idle(&self) -> bool {
        let Some(child) = &self.child else {
            return false;
        };
        idle(child.stdout.as_ref().unwrap())
    }

    pub fn watch(&self) -> io::Result<Watch> {
        let child = self.child.as_ref().ok_or(io::ErrorKind::BrokenPipe)?;
        Ok(Watch(
            child
                .stdout
                .as_ref()
                .unwrap()
                .as_fd()
                .try_clone_to_owned()?,
        ))
    }

    pub fn call<R: serde::de::DeserializeOwned>(
        &mut self,
        input: &impl serde::Serialize,
    ) -> io::Result<R> {
        let end = Instant::now() + CALL;
        if !self.idle() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let child = self.child.as_mut().unwrap();
        let request = serde_json::to_vec(input)?;
        if request.len() > MAX_FRAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let input = child.stdin.as_mut().unwrap();
        send(input, &(request.len() as u32).to_le_bytes(), end)?;
        send(input, &request, end)?;
        let output = child.stdout.as_mut().unwrap();
        let mut header = [0; 4];
        receive(output, &mut header, end)?;
        let len = u32::from_le_bytes(header) as usize;
        if !(1..=MAX_FRAME).contains(&len) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = vec![0; len];
        receive(output, &mut bytes, end)?;
        let reply = serde_json::from_slice(&bytes)?;
        if Instant::now() >= end || !self.idle() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(reply)
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}
