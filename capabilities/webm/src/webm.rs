//! Bounded framing for the AV1 and Opus WebM profile. Never decode media in the client.
//! EBML sizes use the leading marker bit for their width (RFC 8794, sections 4–6).
use anyhow::{Context, Result, ensure};

const CLUSTER: u32 = 0x1f43b675;
const MAX_INIT: usize = 64 * 1024;

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, rest) = data.split_at_checked(n).context("truncated WebM element")?;
    *data = rest;
    Ok(head)
}

fn element<'a>(data: &mut &'a [u8]) -> Result<(u32, &'a [u8])> {
    let width = data.first().context("missing WebM ID")?.leading_zeros() + 1;
    ensure!(width <= 4, "invalid WebM ID");
    let id = take(data, width as usize)?
        .iter()
        .fold(0u32, |n, &b| (n << 8) | u32::from(b));
    let width = data.first().context("missing WebM size")?.leading_zeros() + 1;
    ensure!(width <= 8, "invalid WebM size");
    let raw = take(data, width as usize)?
        .iter()
        .fold(0u64, |n, &b| (n << 8) | u64::from(b));
    let mask = (1u64 << (7 * width)) - 1;
    let size = raw & mask;
    ensure!(size != mask, "expected definite WebM element length");
    Ok((id, take(data, usize::try_from(size)?)?))
}

fn expect<'a>(data: &mut &'a [u8], id: u32) -> Result<&'a [u8]> {
    let (tag, payload) = element(data)?;
    ensure!(
        tag == id && !payload.is_empty(),
        "expected WebM element {id:x}"
    );
    Ok(payload)
}

fn field(mut data: &[u8], id: u32) -> Result<&[u8]> {
    let mut found = None;
    while !data.is_empty() {
        let (tag, value) = element(&mut data)?;
        if id == tag {
            ensure!(found.replace(value).is_none(), "duplicate WebM field");
        }
    }
    found.context("missing WebM field")
}

/// Each independently playable cut repeats exactly the same streaming initialization.
/// Check metadata and top-level framing only. The decoder must validate the bitstreams.
pub(super) fn init(bytes: &[u8]) -> Result<&[u8]> {
    let mut data = &bytes[..bytes.len().min(MAX_INIT)];
    let limit = data.len();
    let ebml = expect(&mut data, 0x1a45dfa3)?;
    ensure!(field(ebml, 0x4282)? == b"webm", "expected WebM document");
    // Unknown-size Segment, followed immediately by Info and Tracks. No per-cut cues.
    ensure!(
        take(&mut data, 5)? == [0x18, 0x53, 0x80, 0x67, 0xff],
        "expected streaming WebM Segment"
    );
    let mut info = expect(&mut data, 0x1549a966)?;
    while !info.is_empty() {
        ensure!(element(&mut info)?.0 != 0x4489, "unexpected WebM Duration");
    }
    let mut tracks = expect(&mut data, 0x1654ae6b)?;
    let video = expect(&mut tracks, 0xae)?;
    let audio = expect(&mut tracks, 0xae)?;
    ensure!(
        tracks.is_empty()
            && field(video, 0x83)? == [1]
            && field(video, 0x86)? == b"V_AV1"
            && field(audio, 0x83)? == [2]
            && field(audio, 0x86)? == b"A_OPUS",
        "expected AV1 video and Opus audio"
    );
    let av1 = field(video, 0x63a2)?;
    ensure!(
        av1.len() >= 4 && av1[0] == 0x81 && av1[1] >> 5 == 0 && av1[2] & 0x7c == 0x0c,
        "expected AV1 Main 8-bit 4:2:0"
    );
    ensure!(
        field(audio, 0x63a2)?.starts_with(b"OpusHead"),
        "missing Opus identification"
    );
    let (header, mut clusters) = bytes.split_at(limit - data.len());
    ensure!(!clusters.is_empty(), "missing WebM cluster");
    while !clusters.is_empty() {
        expect(&mut clusters, CLUSTER)?;
    }
    Ok(header)
}
