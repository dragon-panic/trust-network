//! A circuit carried over two byte streams, including subprocess pipes or SSH.
//! Outer framing bounds allocations. Business errors travel inside encrypted replies.
use crypto::{Credential, Id, Signed, Signer};
use protocol::{Opening, Pattern, Session, Welcome};
use std::{
    cell::Cell,
    ffi::OsString,
    io::{ErrorKind, Read, Write},
    process::{ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};
pub mod endpoint;
pub mod link;
pub mod pipe;
pub mod routes;
use anyhow::{Context, Result, anyhow, ensure};
use serde::{Serialize, de::DeserializeOwned};

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Bound a sequence of synchronous transport calls, including connection setup
/// and fragmented replies. Nested scopes can only shorten the deadline.
pub fn with_timeout<T>(timeout: Duration, work: impl FnOnce() -> T) -> T {
    with_deadline(Instant::now().checked_add(timeout), work)
}

fn with_deadline<T>(deadline: Option<Instant>, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<Instant>);
    impl Drop for Restore {
        fn drop(&mut self) {
            DEADLINE.set(self.0);
        }
    }
    let old = Restore(DEADLINE.get());
    if let Some(end) = deadline {
        DEADLINE.set(Some(old.0.map_or(end, |prior| prior.min(end))));
    }
    work()
}

/// Respect the earliest enclosing deadline on every blocking operation.
pub(crate) fn remaining(limit: Duration) -> Duration {
    DEADLINE.get().map_or(limit, |end| {
        limit.min(end.saturating_duration_since(Instant::now()))
    })
}

/// Distinguish an explicit peer refusal from an interrupted transport.
#[derive(Debug)]
pub struct Refusal(String);
impl Refusal {
    pub fn new(reason: String) -> Self {
        Self(reason)
    }
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Refusal {}

const MAX_FRAME: usize = 1024 * 1024;
pub fn packet(input: &mut impl Read) -> Result<Option<Vec<u8>>> {
    packet_bounded(input, MAX_FRAME)
}

/// Reject a length above the profile's allowance before allocating its body.
pub fn packet_bounded(input: &mut impl Read, limit: usize) -> Result<Option<Vec<u8>>> {
    let mut length = [0; 4];
    loop {
        match input.read(&mut length[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    input.read_exact(&mut length[1..])?;
    let size = u32::from_be_bytes(length) as usize;
    ensure!(
        size > 0 && size <= MAX_FRAME.min(limit),
        "invalid frame length"
    );
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}
pub fn send(output: &mut impl Write, bytes: &[u8]) -> Result<()> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_FRAME,
        "frame exceeds transport profile"
    );
    output.write_all(&(bytes.len() as u32).to_be_bytes())?;
    output.write_all(bytes)?;
    output.flush()?;
    Ok(())
}

pub struct Channel<R, W> {
    input: R,
    output: W,
    session: Session,
}
impl<R: Read, W: Write> Channel<R, W> {
    pub fn connect(
        mut input: R,
        mut output: W,
        network: Id,
        actor: &impl Signer,
        service: Credential,
        profile: &str,
    ) -> Result<Self> {
        let opening = Opening::begin(network, actor, service, profile)?;
        send(&mut output, &serde_json::to_vec(&opening.request)?)?;
        let reply = packet(&mut input)?.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "peer closed during introduction",
            )
        })?;
        let outcome: std::result::Result<Signed<Welcome>, String> = serde_json::from_slice(&reply)?;
        let session = opening.finish(&outcome.map_err(|e| {
            if e.starts_with("service unavailable") {
                anyhow!(e)
            } else {
                anyhow!(Refusal(e))
            }
        })?)?;
        Ok(Self {
            input,
            output,
            session,
        })
    }
    pub fn call<I: Serialize, O: DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        request: &I,
    ) -> Result<O> {
        send(&mut self.output, &self.session.request(pattern, request)?)?;
        let reply = packet(&mut self.input)?.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "peer closed before reply",
            )
        })?;
        let outcome: std::result::Result<O, String> = self.session.response(pattern, &reply)?;
        outcome.map_err(|e| anyhow!(Refusal(e)))
    }
}

pub fn with_channel<T>(
    peer: &[OsString],
    network: Id,
    wallet: &impl Signer,
    service: Credential,
    profile: &str,
    operation: impl FnOnce(&mut Channel<ChildStdout, ChildStdin>) -> Result<T>,
) -> Result<T> {
    let (program, args) = peer
        .split_first()
        .context("missing provider transport command")?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("starting provider transport")?;
    let result = (|| {
        let mut channel = Channel::connect(
            child.stdout.take().context("no provider output")?,
            child.stdin.take().context("no provider input")?,
            network,
            wallet,
            service,
            profile,
        )?;
        operation(&mut channel)
    })();
    // Closing the pipes ends this session. Always reap the transport process.
    drop(child.stdin.take());
    drop(child.stdout.take());
    let status = child.wait()?;
    let value = result?;
    ensure!(status.success(), "provider transport exited with {status}");
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eof_is_clean_only_between_packets() -> Result<()> {
        let mut bytes = Vec::new();
        send(&mut bytes, b"first")?;
        for end in 1..bytes.len() {
            let err = packet(&mut &bytes[..end]).unwrap_err();
            assert_eq!(
                err.downcast::<std::io::Error>()?.kind(),
                ErrorKind::UnexpectedEof
            );
        }
        send(&mut bytes, b"second")?;
        let mut input = bytes.as_slice();
        assert_eq!(packet(&mut input)?.unwrap(), b"first");
        assert_eq!(packet(&mut input)?.unwrap(), b"second");
        assert!(packet(&mut input)?.is_none());
        Ok(())
    }

    #[test]
    fn reject_empty_and_oversized_frames_before_payload() {
        for size in [0, MAX_FRAME as u32 + 1, u32::MAX] {
            let err = packet(&mut size.to_be_bytes().as_slice()).unwrap_err();
            assert_eq!(err.to_string(), "invalid frame length");
        }
        assert!(
            packet_bounded(&mut &[0u8, 0, 1, 0][..], 255)
                .unwrap_err()
                .to_string()
                .contains("invalid frame length")
        );
        let mut output = Vec::new();
        assert!(send(&mut output, &[]).is_err());
        assert!(send(&mut output, &vec![0; MAX_FRAME + 1]).is_err());
        assert!(output.is_empty());
    }
}
