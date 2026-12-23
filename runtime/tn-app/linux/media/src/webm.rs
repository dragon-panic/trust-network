//! Streaming subset for the fixed 25 fps trial. One streaming Segment,
//! bounded metadata, definite clusters and individual unlaced packets.
use crate::{Result, require};
use std::io::{BufRead, ErrorKind, Read};

fn vint(input: &mut impl Read, tag: bool) -> Result<u64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes[..1])?;
    let extra = bytes[0].leading_zeros() as usize;
    require(extra < if tag { 4 } else { 8 })?;
    if !tag {
        bytes[0] ^= 0x80 >> extra;
    }
    input.read_exact(&mut bytes[1..=extra])?;
    let n = u64::from_be_bytes(bytes) >> (8 * (7 - extra));
    require(tag || n != (1 << (7 * (extra + 1))) - 1)?;
    Ok(n)
}

fn element(input: &mut impl Read, limit: u64) -> Result<(u64, Vec<u8>)> {
    let id = vint(input, true)?;
    let length = vint(input, false)?;
    require(length <= limit)?;
    let mut bytes = vec![0; length as usize];
    input.read_exact(&mut bytes)?;
    Ok((id, bytes))
}

fn number(bytes: &[u8]) -> Result<u64> {
    require((1..=8).contains(&bytes.len()))?;
    Ok(bytes
        .iter()
        .fold(0u64, |n, &byte| (n << 8) | u64::from(byte)))
}

fn field(mut bytes: &[u8], key: u64) -> Result<Vec<u8>> {
    let mut result = None;
    while !bytes.is_empty() {
        let (id, value) = element(&mut bytes, 65536)?;
        if id == key {
            require(result.replace(value).is_none())?;
        }
    }
    result.ok_or(ErrorKind::InvalidData.into())
}

fn header(input: &mut impl Read) -> Result<()> {
    let (id, ebml) = element(input, 4096)?;
    require(id == 0x1a45dfa3 && field(&ebml, 0x4282)? == b"webm")?;
    let mut segment = [0; 5];
    input.read_exact(&mut segment)?;
    require(segment == [0x18, 0x53, 0x80, 0x67, 0xff])?;
    let (id, info) = element(input, 65536)?;
    require(id == 0x1549a966 && number(&field(&info, 0x2ad7b1)?)? == 1_000_000)?;
    let (id, tracks) = element(input, 65536)?;
    require(id == 0x1654ae6b)?;
    let mut entries = tracks.as_slice();
    for track in [1, 2] {
        let (id, entry) = element(&mut entries, 65536)?;
        require(
            id == 0xae
                && number(&field(&entry, 0xd7)?)? == track
                && number(&field(&entry, 0x83)?)? == track,
        )?;
        let codec = field(&entry, 0x86)?;
        let private = field(&entry, 0x63a2)?;
        if track == 1 {
            let video = field(&entry, 0xe0)?;
            require(
                codec == b"V_AV1"
                    && private.starts_with(&[0x81])
                    && private.len() >= 4
                    && private[1] >> 5 == 0
                    && private[2] & 0x7c == 0x0c
                    && number(&field(&entry, 0x23e383)?)? == 40_000_000
                    && number(&field(&video, 0xb0)?)? == 320
                    && number(&field(&video, 0xba)?)? == 180,
            )?;
        } else {
            let audio = field(&entry, 0xe1)?;
            require(
                codec == b"A_OPUS"
                    && private == b"OpusHead\x01\x018\x01\x80\xbb\0\0\0\0\0"
                    && number(&field(&entry, 0x56aa)?)? == 6_500_000
                    && number(&field(&audio, 0x9f)?)? == 1
                    && field(&audio, 0xb5)? == 48000f64.to_be_bytes(),
            )?;
        }
    }
    require(entries.is_empty())
}

pub fn read(
    input: &mut impl BufRead,
    mut packet: impl FnMut(u8, u64, &[u8], bool) -> Result<()>,
) -> Result<()> {
    header(input)?;
    let mut end = false;
    while !input.fill_buf()?.is_empty() {
        require(!end && vint(input, true)? == 0x1f43b675)?;
        let size = vint(input, false)?;
        require(size <= 16 << 20)?;
        let mut cluster = input.by_ref().take(size);
        let (id, base) = element(&mut cluster, 8)?;
        require(id == 0xe7)?;
        let base = number(&base)?;
        while cluster.limit() > 0 {
            require(!end)?;
            let (id, bytes) = element(&mut cluster, 1 << 20)?;
            let block = match id {
                0xa3 => bytes,
                0xa0 => {
                    // This profile ends with a short Opus block (648 samples trimmed).
                    require(number(&field(&bytes, 0x75a2)?)? == 13_500_000)?;
                    end = true;
                    field(&bytes, 0xa1)?
                }
                _ => return Err(ErrorKind::InvalidData.into()),
            };
            require(block.len() > 4 && matches!(block[0], 0x81 | 0x82) && block[3] & 0x7f == 0)?;
            require(!end || block[0] == 0x82)?;
            let offset = i16::from_be_bytes([block[1], block[2]]);
            let time = base
                .checked_add_signed(i64::from(offset))
                .ok_or(ErrorKind::InvalidData)?;
            require(time <= 3_600_000)?;
            packet(block[0], time, &block[4..], end)?;
        }
    }
    require(end)
}
