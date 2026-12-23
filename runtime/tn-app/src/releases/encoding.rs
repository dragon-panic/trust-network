//! Optional PackBits transport. Bound each packet before extending the
//! destination and reject padding, trailing runs and the reserved control.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    Identity,
    Packbits,
}

pub const MAX_WIRE: usize = MAX_PACKAGE + MAX_PACKAGE.div_ceil(128);

impl Encoding {
    pub fn encode(self, bytes: &[u8]) -> Result<Vec<u8>> {
        ensure!(bytes.len() <= MAX_PACKAGE, "oversized bundle");
        if self == Self::Identity {
            return Ok(bytes.to_vec());
        }
        let mut out = Vec::new();
        let mut pos = 0;
        let run = |at: usize| {
            bytes[at..]
                .iter()
                .take(128)
                .take_while(|&&b| b == bytes[at])
                .count()
        };
        while pos < bytes.len() {
            let n = run(pos);
            if n >= 3 {
                out.extend([(257 - n) as u8, bytes[pos]]);
                pos += n;
            } else {
                let start = pos;
                pos += 1;
                while pos < bytes.len() && pos - start < 128 && run(pos) < 3 {
                    pos += 1;
                }
                out.push((pos - start - 1) as u8);
                out.extend_from_slice(&bytes[start..pos]);
            }
        }
        ensure!(out.len() <= MAX_WIRE, "oversized delivery");
        Ok(out)
    }

    pub(super) fn decode(self, mut bytes: &[u8], length: usize) -> Result<Vec<u8>> {
        ensure!(
            bytes.len() <= MAX_WIRE && length <= MAX_PACKAGE,
            "oversized delivery"
        );
        if self == Self::Identity {
            ensure!(bytes.len() == length, "wrong bundle length");
            return Ok(bytes.to_vec());
        }
        let mut out = Vec::with_capacity(length);
        while let Some((&control, tail)) = bytes.split_first() {
            let code = usize::from(control);
            if code < 128 {
                let n = code + 1;
                ensure!(
                    n <= length - out.len() && tail.len() >= n,
                    "invalid literal"
                );
                out.extend_from_slice(&tail[..n]);
                bytes = &tail[n..];
            } else {
                let n = 257 - code;
                ensure!(
                    code != 128 && n <= length - out.len() && !tail.is_empty(),
                    "invalid run"
                );
                out.resize(out.len() + n, tail[0]);
                bytes = &tail[1..];
            }
        }
        ensure!(out.len() == length, "short bundle");
        Ok(out)
    }
}

#[test]
fn bounded_packets() -> Result<()> {
    let codec = Encoding::Packbits;
    let vector = [0xfe, 0x41, 1, 0x42, 0x43, 0xfd, 0x44];
    assert_eq!(codec.decode(&vector, 9)?, b"AAABCDDDD");
    assert_eq!(codec.encode(b"AAABCDDDD")?, vector);
    for bytes in [&[128, 0][..], &[129], &[129, 0], &[2, 1, 2], &[0, 1, 0, 1]] {
        assert!(codec.decode(bytes, 1).is_err());
    }
    let notes = include_bytes!("../../../../applications/fixtures/notes.tnapp");
    let envelope = Envelope::new(notes, codec)?;
    let mut wire = codec.encode(notes)?;
    assert_eq!(envelope.decode(&wire)?, notes);
    wire.push(128);
    assert!(envelope.decode(&wire).is_err());
    Ok(())
}
