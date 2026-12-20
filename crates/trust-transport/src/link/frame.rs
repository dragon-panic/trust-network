//! One ordered flow per bidirectional stream. The payload carries the
//! service TLS session. A link can only inspect its own routing header.
use std::{
    io::{self, ErrorKind},
    pin::Pin,
    task::{Context, Poll, ready},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

type Admission = Box<dyn FnMut(u64, usize) -> io::Result<()> + Send>;
pub const MAX_PAYLOAD: usize = 16 * 1024;
pub(super) const HEADER: usize = 25;
const VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub generation: u64,
    pub outgoing: u32,
    pub incoming: u32,
}

impl Binding {
    pub const fn reverse(self) -> Self {
        Self {
            incoming: self.outgoing,
            outgoing: self.incoming,
            ..self
        }
    }

    pub(super) fn header(self, sequence: u64, size: usize) -> [u8; HEADER] {
        let mut bytes = [0; HEADER];
        bytes[..4].copy_from_slice(&(size as u32).to_be_bytes());
        bytes[4] = VERSION;
        bytes[5..13].copy_from_slice(&self.generation.to_be_bytes());
        bytes[13..17].copy_from_slice(&self.outgoing.to_be_bytes());
        bytes[17..].copy_from_slice(&sequence.to_be_bytes());
        bytes
    }

    pub(super) fn check(self, sequence: u64, header: &[u8]) -> io::Result<usize> {
        let size = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        if !(1..=MAX_PAYLOAD).contains(&size) || header != self.reverse().header(sequence, size) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "unexpected link frame",
            ));
        }
        Ok(size)
    }
}

fn advance(sequence: &mut u64) -> io::Result<()> {
    *sequence = sequence.checked_add(1).ok_or(ErrorKind::InvalidData)?;
    Ok(())
}

/// At most one queued frame in each direction. Deliver only complete validated
/// frames. A partial header or payload at end of stream is an interruption.
pub(super) struct Framed<R, W> {
    read: R,
    write: W,
    binding: Binding,
    received: u64,
    sent: u64,
    pub(super) admit: Option<Admission>,
    input: Vec<u8>,
    filled: usize,
    consumed: usize,
    output: Vec<u8>,
    written: usize,
}

impl<R, W> Framed<R, W> {
    pub(super) fn new(read: R, write: W, binding: Binding) -> Self {
        Self {
            read,
            write,
            binding,
            received: 0,
            sent: 0,
            admit: None,
            input: vec![0; HEADER],
            filled: 0,
            consumed: 0,
            output: Vec::with_capacity(HEADER + MAX_PAYLOAD),
            written: 0,
        }
    }
}

impl<R: AsyncRead + Unpin, W> Framed<R, W> {
    pub(super) async fn select<T>(
        mut read: R,
        write: W,
        bindings: &[(Binding, T)],
    ) -> io::Result<(Self, usize)> {
        use tokio::io::AsyncReadExt;
        let mut header = [0; HEADER];
        read.read_exact(&mut header).await?;
        let mut candidates = bindings
            .iter()
            .enumerate()
            .filter(|(_, (key, _))| key.check(0, &header).is_ok());
        let Some((index, (key, _))) = candidates.next() else {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "unknown incoming label",
            ));
        };
        if candidates.next().is_some() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "ambiguous incoming label",
            ));
        }
        let mut stream = Self::new(read, write, *key);
        stream.input.copy_from_slice(&header);
        stream.filled = HEADER;
        Ok((stream, index))
    }
}

impl<R: AsyncRead + Unpin, W: Unpin> AsyncRead for Framed<R, W> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        dst: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if dst.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        loop {
            if this.filled == this.input.len() {
                if this.input.len() == HEADER {
                    let len = this.binding.check(this.received, &this.input)?;
                    this.input.resize(HEADER + len, 0);
                    this.consumed = HEADER;
                } else {
                    let end = this.input.len().min(this.consumed + dst.remaining());
                    dst.put_slice(&this.input[this.consumed..end]);
                    this.consumed = end;
                    if end == this.input.len() {
                        advance(&mut this.received)?;
                        this.input.truncate(HEADER);
                        this.filled = 0;
                    }
                    return Poll::Ready(Ok(()));
                }
            }
            let mut buf = ReadBuf::new(&mut this.input[this.filled..]);
            ready!(Pin::new(&mut this.read).poll_read(cx, &mut buf))?;
            if buf.filled().is_empty() {
                return if this.filled == 0 {
                    Poll::Ready(Ok(()))
                } else {
                    Poll::Ready(Err(ErrorKind::UnexpectedEof.into()))
                };
            }
            this.filled += buf.filled().len();
        }
    }
}

impl<R, W: AsyncWrite + Unpin> Framed<R, W> {
    fn drain(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while self.written < self.output.len() {
            let n = ready!(Pin::new(&mut self.write).poll_write(cx, &self.output[self.written..]))?;
            if n == 0 {
                return Poll::Ready(Err(ErrorKind::WriteZero.into()));
            }
            self.written += n;
        }
        self.output.clear();
        self.written = 0;
        Poll::Ready(Ok(()))
    }
}

impl<R: Unpin, W: AsyncWrite + Unpin> AsyncWrite for Framed<R, W> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        src: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        ready!(this.drain(cx))?;
        let size = src.len().min(MAX_PAYLOAD);
        if size > 0 {
            if let Some(admit) = &mut this.admit {
                admit(this.sent, size)?;
            }
            this.output
                .extend_from_slice(&this.binding.header(this.sent, size));
            this.output.extend_from_slice(&src[..size]);
            advance(&mut this.sent)?;
        }
        Poll::Ready(Ok(size))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        ready!(this.drain(cx))?;
        Pin::new(&mut this.write).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        ready!(this.drain(cx))?;
        Pin::new(&mut this.write).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const ROUTE: Binding = Binding {
        generation: 9,
        outgoing: 42,
        incoming: 81,
    };

    #[test]
    fn python_and_rust_agree_on_direction_length_and_sequence() -> anyhow::Result<()> {
        let examples = include_bytes!("../../../../interop/link.json");
        let python = std::process::Command::new("python3")
            .arg("../../interop/link.py")
            .output()?;
        assert!(python.status.success());
        assert_eq!(python.stdout, examples);
        let frames: Vec<Vec<u8>> = serde_json::from_slice(examples)?;
        let mut expected = Vec::new();
        for (key, n) in [(ROUTE, 0), (ROUTE, 1), (ROUTE.reverse(), 0)] {
            let mut frame = key.header(n, 3).to_vec();
            frame.extend_from_slice(b"abc");
            expected.push(frame);
        }
        assert_eq!(frames, expected);
        Ok(())
    }

    #[test]
    fn a_one_mib_packet_and_its_successor_survive_byte_stream_fragmentation() -> anyhow::Result<()>
    {
        tokio::runtime::Builder::new_current_thread()
            .build()?
            .block_on(async {
                let (a, b) = tokio::io::duplex(191);
                let mut sender = Framed::new(tokio::io::empty(), a, ROUTE);
                let mut receiver = Framed::new(b, tokio::io::sink(), ROUTE.reverse());
                let mut bytes = Vec::new();
                crate::send(&mut bytes, &vec![13; crate::MAX_FRAME])?;
                crate::send(&mut bytes, b"next")?;
                let task = tokio::spawn(async move {
                    sender.write_all(&bytes).await?;
                    sender.shutdown().await
                });
                let mut received = Vec::new();
                receiver.read_to_end(&mut received).await?;
                task.await??;
                let mut input = received.as_slice();
                assert_eq!(
                    crate::packet(&mut input)?.unwrap(),
                    vec![13; crate::MAX_FRAME]
                );
                assert_eq!(crate::packet(&mut input)?.unwrap(), b"next");
                assert!(crate::packet(&mut input)?.is_none());
                Ok(())
            })
    }

    #[test]
    fn truncated_mislabeled_and_duplicate_frames_fail_closed() -> anyhow::Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .build()?
            .block_on(async {
                let mut frame = ROUTE.header(0, 1).to_vec();
                frame.push(7);
                for size in 1..frame.len() {
                    let mut stream =
                        Framed::new(&frame[..size], tokio::io::sink(), ROUTE.reverse());
                    assert_eq!(
                        stream.read_u8().await.unwrap_err().kind(),
                        ErrorKind::UnexpectedEof
                    );
                }
                for offset in [0, 4, 5, 13, 17] {
                    let mut altered = frame.clone();
                    altered[offset] ^= 1;
                    let mut stream =
                        Framed::new(altered.as_slice(), tokio::io::sink(), ROUTE.reverse());
                    assert_eq!(
                        stream.read_u8().await.unwrap_err().kind(),
                        ErrorKind::InvalidData
                    );
                }
                let twice = frame.repeat(2);
                let mut stream = Framed::new(twice.as_slice(), tokio::io::sink(), ROUTE.reverse());
                assert_eq!(stream.read_u8().await?, 7);
                assert_eq!(
                    stream.read_u8().await.unwrap_err().kind(),
                    ErrorKind::InvalidData
                );
                Ok(())
            })
    }
}
