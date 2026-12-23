//! One restricted decoder per approved stream. stdout carries video. The
//! second output carries PCM. Both use the same 40 ms presentation timestamps.
mod codecs;
mod photo;
mod webm;

use codecs::Codecs;
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Result, Write},
    os::fd::FromRawFd,
};

const FRAME: usize = 320 * 180 * 3 / 2;
const SAMPLES: usize = 1920;

unsafe extern "C" {
    fn tn_restrict_worker() -> i32;
}

fn require(valid: bool) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

// Scan framing only. The full decoder still checks each packet before output.
// A complete stream starts at the first 7 ms video timestamp and ends with
// the Opus trim packet. Cold segments are valid only for indexed playback.
fn duration(input: &mut impl io::BufRead) -> Result<u8> {
    let (mut frames, mut packets) = (0u64, 0u64);
    webm::read(input, |track, time, _, _| {
        if track == 0x81 {
            require(time == 7 + frames * 40 && frames < 1000)?;
            frames += 1;
        } else {
            require(time == 7 + packets * 20 + u64::from(packets != 0) && packets <= 2000)?;
            packets += 1;
        }
        Ok(())
    })?;
    require(frames != 0 && frames.is_multiple_of(25) && packets == 2 * frames + 1)?;
    Ok((frames / 25) as u8)
}

fn run() -> Result<()> {
    let mode = std::env::args().nth(1);
    // SAFETY: no other thread or descriptor owner. On success the native
    // policy moved the second output to descriptor 3 and closed stderr.
    require(unsafe { tn_restrict_worker() } == 0)?;
    let mut audio = unsafe { File::from_raw_fd(3) };
    let mut video = io::stdout().lock();
    if let Some(format @ ("--jpeg" | "--png")) = mode.as_deref() {
        return photo::decode(format == "--png", &mut video);
    }
    if mode.as_deref() == Some("--encode-png") {
        return photo::encode(&mut video);
    }
    if mode.as_deref() == Some("--duration") {
        video.write_all(b"TNL1")?;
        video.flush()?;
        video.write_all(&[duration(&mut io::stdin().lock())?])?;
        return video.flush();
    }
    let mut codecs = Codecs::new()?;
    video.write_all(b"TND1")?;
    video.flush()?;

    let mut origin = None;
    let mut pictures = VecDeque::new();
    let mut samples = VecDeque::new();
    let mut frames = 0;
    let mut packets = 0;
    let mut sent = 0;
    webm::read(&mut io::stdin().lock(), |track, time, packet, last| {
        // The fixture uses a 6.5 ms Opus pre-skip rounded to a 7 ms video offset.
        let start = *origin.get_or_insert(time);
        require(start % 40 == 7)?;
        if track == 0x81 {
            require(time == start + frames * 40 && pictures.len() < 3)?;
            pictures.push_back(codecs.video(packet)?);
            frames += 1;
        } else {
            let cold = start != 7;
            if packets == 0 && cold {
                // The first 20 ms packet is in the preceding cut. Preserve
                // alignment without requesting or repeating that cut.
                samples.extend([0i16; 960]);
            }
            let index = packets + u64::from(cold);
            let expected = start + index * 20 + u64::from(index != 0);
            require(time == expected && samples.len() < SAMPLES * 3)?;
            let pcm = codecs.audio(packet)?;
            let skip = if packets == 0 { 312 } else { 0 };
            samples.extend(&pcm[skip..if last { 312 } else { 960 }]);
            packets += 1;
        }
        if !pictures.is_empty() && samples.len() >= SAMPLES {
            let timestamp = ((start - 7 + sent * 40) as u32).to_le_bytes();
            video.write_all(&timestamp)?;
            video.write_all(&pictures.pop_front().unwrap())?;
            video.flush()?;
            audio.write_all(&timestamp)?;
            let mut pcm = [0; SAMPLES * 2];
            for (dest, sample) in pcm
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(samples.drain(..SAMPLES))
            {
                dest.copy_from_slice(&sample.to_le_bytes());
            }
            audio.write_all(&pcm)?;
            sent += 1;
        }
        Ok(())
    })?;
    require(sent != 0 && pictures.is_empty() && samples.is_empty())
}

fn main() {
    if run().is_err() {
        std::process::exit(1);
    }
}
