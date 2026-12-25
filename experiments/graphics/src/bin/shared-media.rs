//! One host-owned picture slot. The game can lose every pixel without losing
//! the map. The Python driver owns the confined decoder and SDL presenter.
use anyhow::{Context, Error, Result, ensure};
use app_runtime::resources::{Budget, Lease, Mode, Owner, Pool, Refusal};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    path::Path,
};
use tn_graphics::{
    batch::Frame,
    offline::Offline,
    package::{Admission, digest, install, read},
    resources::{Catalog, MAP, MILL, load},
    session,
};

const FILM: &str = "media/film.webm";
const CHUNK: usize = 64 << 10;
const HELPERS: u64 = 2 * (256 << 20);

fn fixed(minimum: Budget) -> Mode {
    Mode {
        minimum,
        preferred: minimum,
        maximum: minimum,
    }
}

fn response() -> Result<u8> {
    io::stdout().flush()?;
    let mut byte = [0];
    io::stdin().read_exact(&mut byte)?;
    Ok(byte[0])
}

fn ack(expected: u8) -> Result<()> {
    ensure!(response()? == expected, "unexpected host response");
    Ok(())
}

fn transfer(pool: &mut Pool, lease: Lease, source: &[u8], media: u64) -> Result<()> {
    println!(
        "{}",
        json!({"media_bytes": media, "film_bytes": source.len(), "chunk_bytes": CHUNK})
    );
    for chunk in source.chunks(CHUNK) {
        let transfer = Budget {
            ipc: chunk.len() as u64,
            ..Budget::default()
        };
        pool.charge(lease, transfer)?;
        let another = Budget {
            ipc: CHUNK as u64,
            ..Budget::default()
        };
        ensure!(pool.charge(lease, another) == Err(Refusal::Capacity(transfer)));
        io::stdout().write_all(chunk)?;
        ack(b'c')?;
        pool.refund(lease, transfer)?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let home = std::env::args_os()
        .nth(1)
        .context("expected offline installation")?;
    let home = Path::new(&home);
    let details: Value =
        serde_json::from_slice(&read(home.join("details.json"), 32 << 10).map_err(Error::msg)?)?;
    let offline = Offline::reopen(home, &details)?;
    let package = offline.read("game.pkg")?;
    ensure!(
        package == include_bytes!("../../fixtures/river.pkg"),
        "unreviewed guest"
    );
    let Admission::Graphics(app) = install(
        &package,
        &["drawing/1", "resources/1", "ticks/1", "video-webm/1"],
        1,
    )
    .map_err(Error::msg)?
    else {
        anyhow::bail!("unsupported game")
    };
    let manifest = offline.read("catalog.json")?;
    let catalog: Catalog = serde_json::from_slice(&manifest)?;
    let film = catalog.get(FILM).context("no pinned film")?;
    ensure!((1..=1 << 20).contains(&film.size));
    let slot = 1 + app
        .media
        .iter()
        .position(|m| m.feature == "video-webm/1" && m.sha256 == film.sha256)
        .context("film slot")? as u32;
    let owner = Owner {
        release: details["release"].as_str().context("release")?.into(),
        instance: 1,
        persona: details["persona"].as_str().context("persona")?.into(),
        context: details["network"].as_str().context("network")?.into(),
    };
    let game = session::Owner {
        release: owner.release.clone(),
        instance: owner.instance,
        persona: owner.persona.clone(),
        context: owner.context.clone(),
    };
    let publisher = match std::env::args().nth(2).as_deref() {
        Some("same") => "River Studio",
        Some("different") => "Hill Studio",
        _ => anyhow::bail!("expected same or different editor publisher"),
    };
    let editor = Owner {
        release: format!("{publisher}/Cut Room/1"),
        instance: 2,
        ..owner.clone()
    };
    let [width, height] = app.area.size;
    let texture = Budget {
        memory: (width * height * 4) as u64,
        ..Budget::default()
    };
    let protected = (catalog[MAP].size + catalog[MILL].size + 5) as u64;
    // At most two encoded copies: host and receiver, then receiver and sealed file.
    let media = HELPERS + 2 * film.size as u64;
    // One trial interval covers a four-second film and two map paints.
    let paint = Budget {
        pixels: (width * height) as u64,
        ..Budget::default()
    };
    let video_pixels = 100 * 320 * 180;
    let required = Budget {
        memory: protected + media,
        storage: (package.len() + manifest.len() + catalog.values().map(|p| p.size).sum::<usize>())
            as u64,
        ipc: CHUNK as u64,
        jobs: 2,
        audio_us: 4_000_000,
        pixels: video_pixels + 2 * paint.pixels,
        ..Budget::default()
    };
    let capacity = Budget {
        memory: required.memory + texture.memory,
        ..required
    };
    let mut pool = Pool::new(capacity);
    let lease = pool.admit(
        owner,
        &[Mode {
            minimum: required,
            ..fixed(capacity)
        }],
        1,
        60,
    )?;
    pool.charge(
        lease,
        Budget {
            ipc: 0,
            pixels: video_pixels,
            ..required
        },
    )?;
    let mut guest = app.program.start().map_err(Error::msg)?;
    let (images, access, _) = load(&mut guest, &catalog, &game, MAP, false, |key, _| {
        offline.read(key)
    })?;
    let saved = offline.load()?;
    ensure!(saved == [1, 2, 0, 0, 80]);
    let paused = [1, 2, 0, 1, 80];
    guest.restore(&saved).map_err(Error::msg)?;
    let draw = |guest: &mut tn_graphics::engine::Guest, expected: &[u8]| -> Result<Vec<u8>> {
        let (state, commands) = guest.step(6, 0, 0, 0).map_err(Error::msg)?;
        ensure!(state == expected);
        Ok(
            Frame::decode(&commands, width, height, images.images(&access)?)
                .map_err(Error::msg)?
                .paint(),
        )
    };
    pool.charge(lease, texture)?;
    pool.charge(lease, paint)?;
    let mut pixels = draw(&mut guest, &saved)?;
    ensure!(pixels.len() as u64 == texture.memory);
    let before = digest(&pixels);
    let ask = |pool: &mut Pool| pool.admit(editor.clone(), &[fixed(texture)], 2, 60);
    loop {
        ensure!(ask(&mut pool) == Err(Refusal::Capacity(texture)));
        let status = pool.report(lease).context("lost game")?;
        println!(
            "{}",
            json!({"publisher":publisher, "needed":texture.memory,
            "picture":status.used.memory - status.reservation.memory})
        );
        match response()? {
            b'1' => break,
            b'2' => continue,
            b'3' => {
                ensure!(guest.step(1, 1, 0, 0).map_err(Error::msg)?.0 == [1, 2, 1, 0, 80]);
                ensure!(digest(&pixels) == before && offline.load()? == saved);
                println!("cancelled");
                return Ok(());
            }
            _ => anyhow::bail!("invalid export choice"),
        }
    }
    ensure!(guest.media(0, slot, 0).map_err(Error::msg)? == 1);
    println!("film?");
    ack(b'g')?; // Independent presentation approval from the host.
    ensure!(guest.media(1, slot, 10).map_err(Error::msg)? == 2);
    let source = offline.read(FILM)?;
    ensure!(source.len() == film.size && digest(&source) == film.sha256);
    transfer(&mut pool, lease, &source, media)?;
    drop(source);
    println!("ready");
    ack(b'p')?;
    ensure!(guest.media(3, slot, 10).map_err(Error::msg)? == 0);

    // Never grant on the strength of a promise. Remove the sole texture,
    // clear its bytes, and transfer that same allocation to the editor.
    ensure!(guest.step(5, 0, 0, 0).map_err(Error::msg)?.0 == paused);
    ensure!(ask(&mut pool) == Err(Refusal::Capacity(texture)));
    pixels.fill(0);
    pool.refund(lease, texture)?;
    let editing = ask(&mut pool)?;
    pool.charge(editing, texture)?;
    ensure!(pool.charge(lease, texture).is_err());
    ensure!(pixels.iter().all(|&p| p == 0));
    pixels.fill(0xed);
    ensure!(guest.step(1, 1, 0, 0).map_err(Error::msg)?.0 == paused);
    ensure!(pool.report(lease).context("lost game")?.used.memory == required.memory);
    ensure!(pool.report(editing).context("lost editor")?.used.memory == texture.memory);
    println!("editing");
    ack(b'r')?;
    ensure!(pixels.iter().all(|&p| p == 0xed));
    drop(pixels);
    ensure!(pool.release(editing) && !pool.release(editing));
    pool.charge(lease, texture)?;
    pool.charge(lease, paint)?;
    ensure!(digest(&draw(&mut guest, &paused)?) == before);
    ensure!(pool.charge(lease, paint).is_err());
    pool.refund(lease, texture)?;
    println!("restored");
    ack(b'e')?;
    ensure!(guest.media(5, slot, 10).map_err(Error::msg)? == 0);
    ensure!(guest.media(3, slot, 10).map_err(Error::msg)? == 255);
    println!("resume?");
    let live = match response()? {
        b'1' => {
            let (live, _) = guest.step(5, 0, 0, 0).map_err(Error::msg)?;
            ensure!(live == saved);
            ensure!(guest.step(1, 1, 0, 0).map_err(Error::msg)?.0 == [1, 2, 1, 0, 80]);
            live
        }
        b'2' => guest.step(6, 0, 0, 0).map_err(Error::msg)?.0,
        _ => anyhow::bail!("invalid resume choice"),
    };
    let reopened = Offline::reopen(home, &details)?;
    ensure!(reopened.load()? == saved);
    let mut hashes = json!({});
    for (name, asset) in &catalog {
        let hash = digest(&reopened.read(name)?);
        ensure!(hash == asset.sha256);
        hashes[name] = json!(hash);
    }
    ensure!(pool.release(lease));
    println!(
        "{}",
        json!({
            "pool_bytes": capacity.memory, "protected_bytes": protected,
            "editor_bytes": texture.memory, "offline_bytes": required.storage,
            "pins": hashes, "pixels": before, "state": live
        })
    );
    Ok(())
}
