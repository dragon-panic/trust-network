//! Import a local finite HLS media playlist. The player uses the signed edition thereafter.
use super::{MAX_SEGMENTS, Segment};
use crate::archive::MAX_FILE;
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path},
};

fn duration(value: &str) -> Result<u64> {
    let (value, _) = value
        .split_once(',')
        .context("EXTINF needs a duration and comma")?;
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    ensure!(
        !whole.is_empty()
            && whole.bytes().all(|b| b.is_ascii_digit())
            && fraction.len() <= 6
            && fraction.bytes().all(|b| b.is_ascii_digit()),
        "invalid segment duration"
    );
    let seconds = whole.parse::<u64>()?;
    ensure!(seconds <= 3600, "segment exceeds one hour");
    let micros = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u64>()? * 10u64.pow(6 - fraction.len() as u32)
    };
    let total = seconds * 1_000_000 + micros;
    ensure!((1..=3_600_000_000).contains(&total), "invalid duration");
    Ok(total)
}

pub(super) fn load(path: &Path) -> Result<(Vec<Segment>, Vec<u8>)> {
    let mut media = Vec::new();
    let segments = scan(path, |_, bytes| {
        ensure!(
            media.len() + bytes.len() <= MAX_FILE,
            "edition exceeds archive limit"
        );
        media.extend_from_slice(bytes);
        Ok(())
    })?;
    Ok((segments, media))
}

/// Validate a local playlist one independently decodable segment at a time.
/// The archive profile bounds the whole film. Indexed publication bounds each segment.
pub(super) fn scan(
    path: &Path,
    mut accept: impl FnMut(&Path, &[u8]) -> Result<()>,
) -> Result<Vec<Segment>> {
    let base = path
        .canonicalize()?
        .parent()
        .context("playlist directory missing")?
        .to_owned();
    let mut text = String::new();
    File::open(path)?.take(262145).read_to_string(&mut text)?;
    ensure!(text.len() <= 262144, "playlist too large");
    let mut lines = text.lines();
    ensure!(
        lines.next() == Some("#EXTM3U"),
        "expected an HLS media playlist"
    );
    let mut segments = Vec::new();
    let mut pending = None;
    let mut ended = false;
    let mut independent = false;
    for line in lines.filter(|line| !line.is_empty()) {
        ensure!(!ended, "unexpected content after ENDLIST");
        if let Some(value) = line.strip_prefix("#EXTINF:") {
            ensure!(
                pending.replace(duration(value)?).is_none(),
                "missing segment filename"
            );
        } else if line == "#EXT-X-ENDLIST" {
            ended = true;
        } else if line == "#EXT-X-INDEPENDENT-SEGMENTS" {
            independent = true;
        } else if line.starts_with("#EXT-X-VERSION:")
            || line.starts_with("#EXT-X-TARGETDURATION:")
            || line.starts_with("#EXT-X-MEDIA-SEQUENCE:")
            || line == "#EXT-X-PLAYLIST-TYPE:VOD"
        {
            continue;
        } else if line.starts_with("#EXT") {
            bail!("unsupported playlist tag {line}");
        } else if line.starts_with('#') {
            continue;
        } else {
            let duration_us = pending.take().context("segment without EXTINF")?;
            ensure!(segments.len() < MAX_SEGMENTS, "too many segments");
            let name = Path::new(line);
            ensure!(
                name.components().count() == 1
                    && matches!(name.components().next(), Some(Component::Normal(_)))
                    && !line.contains([':', '?', '#', '\\']),
                "expected a local segment filename"
            );
            let segment = base.join(name).canonicalize()?;
            ensure!(
                segment.parent() == Some(base.as_path()) && segment.is_file(),
                "segment outside playlist directory"
            );
            let mut bytes = Vec::new();
            File::open(&segment)?
                .take(MAX_FILE as u64 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= MAX_FILE, "segment exceeds media limit");
            ensure!(
                !bytes.is_empty()
                    && bytes.len() % 188 == 0
                    && bytes
                        .as_chunks::<188>()
                        .0
                        .iter()
                        .all(|packet| packet[0] == 0x47),
                "expected MPEG-TS packets"
            );
            accept(&segment, &bytes)?;
            segments.push(Segment {
                bytes: bytes.len(),
                duration_us,
            });
        }
    }
    ensure!(
        ended && independent && pending.is_none() && !segments.is_empty(),
        "expected complete independent VOD segments"
    );
    Ok(segments)
}
