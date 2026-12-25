//! Drive reviewed packages in lockstep with the Linux media harness.
use anyhow::{Context, Error, Result, ensure};
use serde_json::json;
use std::{
    io::{self, BufRead, Read, Write},
    path::Path,
};
use tn_graphics::{
    batch::Frame,
    engine::Guest,
    offline::Offline,
    package::{Admission, digest, install, read},
    resources::{CHUNK, MAP, MILL, Request},
};

const SUPPORT: &[&str] = &[
    "drawing/1",
    "resources/1",
    "ticks/1",
    "image-png/1",
    "audio-opus/1",
    "video-webm/1",
    "cue-opus/1",
    "reserve-review/1",
];

// Reviewed, local-only counterpart to the signed IDS trial. No address resolver.
fn opening(guest: &mut Guest, map: &[u8]) -> Result<()> {
    let mut request = Request::turn(guest, &[0])?;
    for (i, chunk) in map.chunks(CHUNK).enumerate() {
        ensure!(request == Request::Read(MAP.into(), i * CHUNK));
        let tag = if (i + 1) * CHUNK >= map.len() { 2 } else { 1 };
        request = Request::turn(guest, &[&[tag][..], chunk].concat())?;
    }
    ensure!(request == Request::Texture(MILL.into()));
    ensure!(Request::turn(guest, &[3, 1, 0, 0, 0])? == Request::Ready);
    Ok(())
}

fn main() -> Result<()> {
    let file = std::env::args_os()
        .nth(1)
        .context("expected signed package")?;
    let option = std::env::args_os().nth(2);
    let mode = option.as_ref().and_then(|s| s.to_str());
    let pins = if mode == Some("--offline-loss") {
        let home = Path::new(&file);
        let details = read(home.join("details.json"), 32 << 10).map_err(Error::msg)?;
        Some(Offline::reopen(home, &serde_json::from_slice(&details)?)?)
    } else {
        None
    };
    let pkg = match &pins {
        Some(cache) => cache.read("game.pkg")?,
        None => read(file, 2 << 20).map_err(Error::msg)?,
    };
    ensure!(
        [
            include_bytes!("../../fixtures/river.pkg").as_slice(),
            include_bytes!("../../fixtures/club.pkg").as_slice()
        ]
        .contains(&pkg.as_slice()),
        "unreviewed guest"
    );
    ensure!(install(&pkg, &[], 1).is_err_and(|e| e.contains("drawing/1")));
    let Admission::Graphics(app) = install(&pkg, SUPPORT, 1).map_err(Error::msg)? else {
        anyhow::bail!("display unavailable")
    };
    if mode == Some("--view") {
        println!("{}", serde_json::to_string_pretty(&app.view())?);
        return Ok(());
    }
    let mut guest = app.program.start().map_err(Error::msg)?;
    let supports = |name: &str| app.features.iter().any(|f| f == name);
    if let Some(cache) = &pins {
        ensure!(cache.read(MILL)? == include_bytes!("../../mill.rgba"));
        opening(&mut guest, &cache.read(MAP)?)?;
    } else if supports("resources/1") {
        opening(&mut guest, include_bytes!("../../river/valley.bin"))?;
    }
    let [w, h] = app.area.size;
    let mut states = vec![];
    let mut pictures = vec![];
    for (kind, a, b) in [(0, 0, 42), (4, 2, 0)] {
        let (state, batch) = guest.step(kind, a, b, 1).map_err(Error::msg)?;
        let frame = Frame::decode(&batch, w, h, &app.image).map_err(Error::msg)?;
        states.push(state);
        pictures.push(digest(&frame.paint()));
    }
    ensure!(states[1].get(1) == Some(&2) && pictures[0] != pictures[1]);
    println!(
        "{}",
        json!({"media":app.media,"states":states,"pictures":pictures,"package_sha256":app.release})
    );
    let mut stdin = io::stdin().lock();
    let mut send = |slot, event, handle, expected| -> Result<()> {
        let command = guest.media(event, slot, handle).map_err(Error::msg)?;
        ensure!(
            command == expected,
            "unexpected response for slot {slot} event {event}"
        );
        println!("{}", json!({"slot":slot,"event":event,"command":command}));
        io::stdout().flush()?;
        // Only the host harness can request the granted slot's encoded
        // payload. No path, reader credential or byte stream reaches Wasm.
        if let Some(cache) = &pins
            && event == 1
        {
            let mut request = [0; 4];
            stdin.read_exact(&mut request)?;
            ensure!(&request == b"get\n", "missing presentation grant");
            let item = &app.media[slot as usize - 1];
            let bytes = cache.read(&format!("media/{}", item.file))?;
            ensure!(digest(&bytes) == item.sha256);
            let mut out = io::stdout().lock();
            out.write_all(&(bytes.len() as u32).to_le_bytes())?;
            out.write_all(&bytes)?;
            out.flush()?;
        }
        let mut ack = String::new();
        ensure!(
            stdin.read_line(&mut ack)? == 3 && ack == "ok\n",
            "presenter refused"
        );
        Ok(())
    };
    for (index, item) in app.media.iter().enumerate() {
        let slot = index as u32 + 1;
        ensure!(supports(&item.feature));
        let id = slot + 100;
        send(slot, 0, 0, 1)?;
        send(slot, 1, id, 2)?;
        send(slot, 3, id, 0)?;
        if matches!(item.feature.as_str(), "audio-opus/1" | "video-webm/1") {
            send(slot, 4, id, 0)?;
            send(slot, 3, id, 0)?;
            send(slot, 7, id, 0)?;
        } else {
            send(slot, 5, id, 0)?;
        }
        send(slot, 3, id, 255)?;
    }
    for slot in 1..=app.media.len() as u32 {
        send(slot, 0, 0, 1)?;
        send(slot, 2, 0, 0)?;
    }
    if supports("reserve-review/1") {
        send(0, 8, 0, 3)?;
    }
    if matches!(mode, Some("--loss" | "--offline-loss")) {
        // Extend the common trace on Linux. The driver acknowledges Started
        // only after killing the decoder and observing the presenter fail.
        let slot = app
            .media
            .iter()
            .position(|item| item.feature == "video-webm/1")
            .context("missing film")? as u32
            + 1;
        let lost = slot + 200;
        let fresh = slot + 300;
        send(slot, 0, 0, 1)?;
        send(slot, 1, lost, 2)?;
        send(slot, 3, lost, 0)?;
        send(slot, 6, lost, 0)?;
        send(slot, 0, 0, 1)?;
        send(slot, 1, fresh, 2)?;
        send(slot, 3, lost, 255)?;
        send(slot, 3, fresh, 0)?;
        send(slot, 7, fresh, 0)?;
    }
    Ok(())
}
