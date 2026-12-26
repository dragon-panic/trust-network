//! A circuit carried over two byte streams, including subprocess pipes or SSH.
//! Outer framing bounds allocations. Business errors travel inside encrypted replies.
use crypto::{Credential, Signed, Signer};
use protocol::authorization::{CircuitLimit, LimitRequest};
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
    actor: crypto::Id,
    // Fields drop in declaration order. A stop observation describes the
    // local channel only, once its session and both streams are released.
    closed: Closed,
}
#[derive(Default)]
struct Closed(Option<Box<dyn FnOnce() + Send + Sync>>);
impl Drop for Closed {
    fn drop(&mut self) {
        if let Some(notify) = self.0.take() {
            notify();
        }
    }
}
impl<R: Read, W: Write> Channel<R, W> {
    pub fn connect(
        input: R,
        output: W,
        network: Credential,
        actor: &impl Signer,
        service: Credential,
        profile: &str,
    ) -> Result<Self> {
        let opening = Opening::begin(network, actor, service, profile)?;
        Self::open_with_dispatch(input, output, opening, None, || {}, || {})
    }

    /// Complete the local operator handshake before releasing the channel.
    pub fn limited(input: R, output: W, opening: Opening, limit: &CircuitLimit) -> Result<Self> {
        Self::open_with_dispatch(input, output, opening, Some(limit), || {}, || {})
    }

    /// Observe completed writes independently of the peer's replies.
    pub fn open_with_dispatch(
        mut input: R,
        mut output: W,
        opening: Opening,
        limit: Option<&CircuitLimit>,
        introduced: impl FnOnce(),
        limit_sent: impl FnOnce(),
    ) -> Result<Self> {
        let request = match (opening.request.body.profile.as_str(), limit) {
            (protocol::PROFILE, None) => None,
            (protocol::RESTRICTED_PROFILE, Some(limit)) => Some(LimitRequest::new(
                &opening.request.body.service_profile,
                limit,
            )?),
            _ => anyhow::bail!("opening and circuit limit disagree"),
        };
        let bytes = serde_json::to_vec(&opening.request)?;
        send(&mut output, &bytes)?;
        introduced();
        let reply = packet(&mut input)?.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "peer closed during introduction",
            )
        })?;
        let outcome: std::result::Result<Signed<Welcome>, String> = serde_json::from_slice(&reply)?;
        let actor = opening.request.issuer.id;
        let session = opening.finish(&outcome.map_err(|e| {
            if e.starts_with("service unavailable") {
                anyhow!(e)
            } else {
                anyhow!(Refusal(e))
            }
        })?)?;
        let mut channel = Self {
            input,
            output,
            session,
            actor,
            closed: Closed::default(),
        };
        if let Some(request) = request {
            let accepted: LimitRequest = channel.exchange(
                Pattern::Command,
                &request,
                |_| limit_sent(),
                |_| {},
                LimitRequest::MAX_FRAME,
            )?;
            ensure!(accepted == request, "service changed the circuit limit");
        }
        Ok(channel)
    }

    /// Identity on the circuit's signed introduction.
    pub fn actor(&self) -> crypto::Id {
        self.actor
    }

    pub fn on_close(&mut self, notify: impl FnOnce() + Send + Sync + 'static) {
        self.closed.0 = Some(Box::new(notify));
    }

    pub fn call<I: Serialize, O: DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        request: &I,
    ) -> Result<O> {
        self.call_with_dispatch(pattern, request, || {})
    }

    /// Notify the caller only after writing and flushing the entire frame.
    /// The peer may still refuse the request or never return a reply.
    pub fn call_with_dispatch<I: Serialize, O: DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        request: &I,
        sent: impl FnOnce(),
    ) -> Result<O> {
        self.call_with_frames(pattern, request, |_| sent(), |_| {})
    }

    /// Observe complete frames, including their four-byte length prefixes.
    /// The outbound measurement follows flush. The inbound measurement precedes
    /// authentication and decoding, so even an invalid reply can have a size.
    pub fn call_with_frames<I: Serialize, O: DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        request: &I,
        sent: impl FnOnce(usize),
        received: impl FnOnce(usize),
    ) -> Result<O> {
        self.exchange(pattern, request, sent, received, MAX_FRAME)
    }

    fn exchange<I: Serialize, O: DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        request: &I,
        sent: impl FnOnce(usize),
        received: impl FnOnce(usize),
        maximum: usize,
    ) -> Result<O> {
        let frame = self.session.request(pattern, request)?;
        ensure!(frame.len() <= maximum, "frame exceeds transport profile");
        send(&mut self.output, &frame)?;
        sent(frame.len() + size_of::<u32>());
        let reply = packet_bounded(&mut self.input, maximum)?.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "peer closed before reply",
            )
        })?;
        received(reply.len() + size_of::<u32>());
        let outcome: std::result::Result<O, String> = self.session.response(pattern, &reply)?;
        outcome.map_err(|e| anyhow!(Refusal(e)))
    }
}

pub fn with_channel<T>(
    peer: &[OsString],
    network: Credential,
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
    fn frame_sizes_count_only_complete_packets_even_before_verification() -> Result<()> {
        let session = Session::server(crypto::Id::new()?, crypto::random()?);
        let response = session.reply(1, Pattern::Query, Ok::<_, String>(42))?;
        let mut input = Vec::new();
        send(&mut input, &response)?;
        let expected = input.len();
        send(&mut input, b"invalid")?;
        input.extend_from_slice(&[0, 0, 0, 2, 1]);
        let mut channel = Channel {
            input: input.as_slice(),
            output: Vec::new(),
            session,
            actor: crypto::Id::new()?,
            closed: Closed::default(),
        };
        for (size, answer) in [(Some(expected), Some(42)), (Some(11), None), (None, None)] {
            let before = channel.output.len();
            let (mut sent, mut received) = (None, None);
            let result: Result<i32> = channel.call_with_frames(
                Pattern::Query,
                &"question",
                |bytes| sent = Some(bytes),
                |bytes| received = Some(bytes),
            );
            assert_eq!(sent, Some(channel.output.len() - before));
            assert_eq!(received, size);
            assert_eq!(result.ok(), answer);
        }
        Ok(())
    }

    #[test]
    fn dispatch_requires_a_complete_flush_but_no_reply() -> Result<()> {
        struct Writer(bool);
        impl Write for Writer {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                if self.0 {
                    Ok(())
                } else {
                    Err(ErrorKind::BrokenPipe.into())
                }
            }
        }
        for flushed in [false, true] {
            let mut channel = Channel {
                input: std::io::empty(),
                output: Writer(flushed),
                session: Session::server(crypto::Id::new()?, crypto::random()?),
                actor: crypto::Id::new()?,
                closed: Closed::default(),
            };
            let mut sent = false;
            let result: Result<()> =
                channel.call_with_dispatch(Pattern::Command, &(), || sent = true);
            let error = result.unwrap_err().downcast::<std::io::Error>()?;
            assert_eq!(
                error.kind(),
                if flushed {
                    ErrorKind::UnexpectedEof
                } else {
                    ErrorKind::BrokenPipe
                }
            );
            assert_eq!(sent, flushed);
        }
        Ok(())
    }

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
