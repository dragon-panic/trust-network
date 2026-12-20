//! Live hop-to-hop forwarding. Service TLS bytes remain opaque. The node
//! supplies the policy for both directions and every accepted frame.
use super::{Binding, IDLE, Link, MAX_PAYLOAD, Pending, frame::HEADER, wait};
use anyhow::{Result, ensure};
use crypto::{Address, Id};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hop {
    pub session: Id,
    pub local: Address,
    pub peer: Address,
}

#[derive(Debug, Clone, Copy)]
pub struct Forward {
    /// Both bindings are relative to the relay.
    pub ingress: Binding,
    pub egress: Binding,
}

#[derive(Debug, Clone, Copy)]
pub struct TransitFrame {
    pub source: Hop,
    pub target: Hop,
    pub generation: u64,
    pub received: u32,
    pub forwarded: u32,
    pub stream: u64,
    pub sequence: u64,
    pub size: usize,
}

impl Pending {
    /// Match the incoming frame to exactly one path. No destination is read
    /// from the payload. The check must accept the full frame before writing.
    pub fn forward(
        self,
        onward: &Link,
        routes: &[Forward],
        check: impl Fn(TransitFrame, &[u8]) -> Result<()>,
    ) -> Result<()> {
        ensure!(self.link.hop != onward.hop, "circular link");
        let (mut source, back) = (self.rx, self.tx);
        wait(&self.link.port.runtime, IDLE, async {
            let mut first = [0; HEADER];
            AsyncReadExt::read_exact(&mut source, &mut first).await?;
            let mut found = routes
                .iter()
                .filter(|route| route.ingress.check(0, &first).is_ok());
            let route = found
                .next()
                .ok_or_else(|| anyhow::anyhow!("unknown ingress binding"))?;
            ensure!(found.next().is_none(), "ambiguous ingress binding");
            ensure!(
                route.ingress.generation == route.egress.generation,
                "different lease generation"
            );
            let (target, response) = onward.connection.open_bi().await?;
            let outbound = TransitFrame {
                source: self.link.hop,
                target: onward.hop,
                generation: route.ingress.generation,
                received: route.ingress.incoming,
                forwarded: route.egress.outgoing,
                stream: source.id().index(),
                sequence: 0,
                size: 0,
            };
            let inbound = TransitFrame {
                source: onward.hop,
                target: self.link.hop,
                received: route.egress.incoming,
                forwarded: route.ingress.outgoing,
                stream: response.id().index(),
                ..outbound
            };
            futures_util::future::try_join(
                pump(source, target, Some(first), outbound, &check),
                pump(response, back, None, inbound, &check),
            )
            .await?;
            Ok(())
        })?
    }
}

/// One full frame in flight per direction. A half-close propagates only
/// after all frames accepted in that direction have been passed to QUIC.
async fn pump(
    mut input: impl AsyncRead + Unpin,
    mut output: impl AsyncWrite + Unpin,
    mut initial: Option<[u8; HEADER]>,
    mut frame: TransitFrame,
    check: &impl Fn(TransitFrame, &[u8]) -> Result<()>,
) -> Result<()> {
    let binding = Binding {
        generation: frame.generation,
        incoming: frame.received,
        outgoing: frame.forwarded,
    };
    let mut payload = vec![0; MAX_PAYLOAD];
    loop {
        let mut header = [0; HEADER];
        if let Some(first) = initial.take() {
            header = first;
        } else {
            if input.read(&mut header[..1]).await? == 0 {
                output.shutdown().await?;
                return Ok(());
            }
            input.read_exact(&mut header[1..]).await?;
        }
        frame.size = binding.check(frame.sequence, &header)?;
        let bytes = &mut payload[..frame.size];
        input.read_exact(bytes).await?;
        check(frame, bytes)?;
        output
            .write_all(&binding.header(frame.sequence, frame.size))
            .await?;
        output.write_all(bytes).await?;
        output.flush().await?;
        frame.sequence = frame
            .sequence
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("frame sequence exhausted"))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_replayed_or_refused_frame_never_reaches_the_second_link() -> Result<()> {
        let hop = |name: &[u8]| -> Result<Hop> {
            Ok(Hop {
                session: Id::new()?,
                local: Address::of(b"relay"),
                peer: Address::of(name),
            })
        };
        let frame = TransitFrame {
            source: hop(b"laptop")?,
            target: hop(b"workshop")?,
            stream: 1,
            generation: 5,
            received: 42,
            forwarded: 17,
            sequence: 0,
            size: 0,
        };
        let input = Binding {
            generation: 5,
            incoming: 81,
            outgoing: 42,
        };
        let output = Binding {
            generation: 5,
            incoming: 23,
            outgoing: 17,
        };
        let run = tokio::runtime::Builder::new_current_thread().build()?;
        for replay in [true, false] {
            let mut bytes = input.header(0, 3).to_vec();
            bytes.extend_from_slice(b"one");
            bytes.extend_from_slice(&input.header(if replay { 0 } else { 1 }, 3));
            bytes.extend_from_slice(b"two");
            let mut sent = Vec::new();
            let accepted = Cell::new(0);
            let outcome = run.block_on(pump(bytes.as_slice(), &mut sent, None, frame, &|f, _| {
                ensure!(f.sequence == 0, "withdrawn");
                accepted.set(accepted.get() + f.size);
                Ok(())
            }));
            let reason = outcome.unwrap_err().to_string();
            assert_eq!(
                reason,
                if replay {
                    "unexpected link frame"
                } else {
                    "withdrawn"
                }
            );
            assert_eq!(accepted.get(), 3);
            assert_eq!(sent[..HEADER], output.header(0, 3));
            assert_eq!(&sent[HEADER..], b"one");
        }
        Ok(())
    }
}
