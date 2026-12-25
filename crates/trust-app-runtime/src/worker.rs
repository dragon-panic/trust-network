//! One outstanding call on private pipes to the operator-installed sibling.
use crate::child_io::{expect, nonblocking, receive, send};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    io,
    os::fd::{AsFd, OwnedFd},
    process::{Child, Stdio},
    time::{Duration, Instant},
};

const MAX_FRAME: usize = 256 * 1024;
const STARTUP: Duration = Duration::from_secs(2);
const CALL: Duration = Duration::from_millis(250);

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
    wire: usize,
}

impl Worker {
    pub fn spawn(package: &[u8]) -> io::Result<Self> {
        Self::start(package, "--load")
    }

    pub fn reviewed(package: &[u8]) -> io::Result<Self> {
        Self::start(package, "--reviewed")
    }

    fn start(package: &[u8], mode: &str) -> io::Result<Self> {
        let end = Instant::now() + STARTUP;
        if package.is_empty() || package.len() > crate::admission::MAX_PACKAGE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let child = crate::helper::Helper::Worker.spawn(|command| {
            command
                .arg(mode)
                .env_clear()
                .current_dir("/")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
        })?;
        let mut worker = Self {
            child: Some(child),
            wire: 0,
        };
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

    /// Scheduled and runnable-but-waiting nanoseconds for the single worker
    /// thread. Only sample while the Child is owned and has not been reaped.
    pub fn scheduled(&self) -> Option<(u64, u64)> {
        let pid = self.child.as_ref()?.id();
        let stat = std::fs::read_to_string(format!("/proc/{pid}/schedstat")).ok()?;
        let mut fields = stat.split_ascii_whitespace();
        Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
    }

    /// Current resident and virtual sizes in KiB and the last turn's two
    /// encoded frames in bytes. Shared mappings may appear in several samples.
    pub fn footprint(&self) -> Option<(u64, u64, usize)> {
        let pid = self.child.as_ref()?.id();
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let kib = |key| -> Option<u64> {
            status
                .lines()
                .find_map(|line| line.strip_prefix(key))?
                .split_ascii_whitespace()
                .next()?
                .parse()
                .ok()
        };
        Some((kib("VmRSS:")?, kib("VmSize:")?, self.wire))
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
        self.wire = request.len() + len + 8;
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
