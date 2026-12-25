//! Jo opens an exact release. Lee follows a recommendation to the same game.
use anyhow::{Context, Error, Result, ensure};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};
use tn_graphics::{
    batch::Frame,
    offline::Offline,
    package::{Admission, digest, install, read},
    resources::{Catalog, MAP, load},
    session::Owner,
};

type Fetch<'a> = dyn FnMut(&str) -> Result<Vec<u8>> + 'a;

fn play(
    offline: &Offline,
    details: &Value,
    instance: u64,
    map: &str,
    mut network: Option<&mut Fetch<'_>>,
    restore: bool,
) -> Result<Value> {
    let pkg = offline.read("game.pkg")?;
    let Admission::Graphics(app) =
        install(&pkg, &["drawing/1", "resources/1", "ticks/1"], 1).map_err(Error::msg)?
    else {
        anyhow::bail!("missing drawing support")
    };
    let owner = Owner {
        release: details["release"]
            .as_str()
            .context("missing release")?
            .into(),
        instance,
        persona: details["persona"]
            .as_str()
            .context("missing persona")?
            .into(),
        context: details["network"]
            .as_str()
            .context("missing network")?
            .into(),
    };
    let catalog: Catalog = serde_json::from_slice(&offline.read("catalog.json")?)?;
    let mut guest = app.program.start().map_err(Error::msg)?;
    let runtime = network.is_some() || map != MAP;
    let (broker, grant, chunks) = load(
        &mut guest,
        &catalog,
        &owner,
        map,
        runtime,
        |key, address| {
            if key == map
                && let Some(fetch) = &mut network
            {
                return fetch(address);
            }
            offline.read(key)
        },
    )?;
    let [w, h] = app.area.size;
    let events = if restore {
        guest.restore(&offline.load()?).map_err(Error::msg)?;
        &[(6, 0, 0)][..]
    } else {
        &[(0, 0, 42), (3, 470, 285)][..]
    };
    let mut result = Value::Null;
    for &(kind, a, b) in events {
        let (state, batch) = guest.step(kind, a, b, 0).map_err(Error::msg)?;
        let picture = Frame::decode(&batch, w, h, broker.images(&grant)?).map_err(Error::msg)?;
        if kind != 0 {
            ensure!(state == [1, 2, 0, 0, 80], "expected watermill selection");
            if !runtime && !restore {
                offline.save(&state)?;
            }
            result = json!({"world":state,"pixels":digest(&picture.paint()),"chunks":chunks});
        }
    }
    Ok(result)
}

fn main() -> Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .context("expected disposable publisher directory")?;
    let root = Path::new(&dir);
    let choose = std::env::args().nth(2).as_deref() == Some("--choose");
    let mut child = Command::new("target/graphics-delivery/debug/graphics-delivery")
        .arg("--interactive")
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut messages = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut receive = || -> Result<Value> {
        Ok(serde_json::from_str(
            &messages.next().context("delivery stopped")??,
        )?)
    };
    let mut message = receive()?;
    let mut trials = json!({});
    for who in ["jo", "lee"] {
        ensure!(message["reader"] == who);
        let details = &message["details"];
        let home = root.join(who);
        let offline = Offline::install(&home, details)?;
        let chapter = "maps/chapter.bin";
        ensure!(offline.read(chapter).is_err() && !home.join("chapter.bin").exists());
        ensure!(offline.read("media/music.opus").is_err() && !home.join("film.webm").exists());
        let installed = play(&offline, details, 1, MAP, None, false)?;
        let mut fetch = |address: &str| {
            writeln!(input, "{address}")?;
            ensure!(receive()? == json!({"reader":who,"ready":"network.bin"}));
            read(home.join("network.bin"), 16 << 20).map_err(Error::msg)
        };
        let direct = play(&offline, details, 2, MAP, Some(&mut fetch), false)?;
        ensure!(installed == direct, "network map differs");
        drop(offline);
        // This separate host decision starts the optional packs. The child
        // interrupts the chapter and resumes through a different supplier.
        eprintln!(
            "{who} can play the valley offline ({} bytes). The next chapter and any included media take {} more bytes.",
            details["opening_bytes"], details["later_bytes"]
        );
        let download = if choose {
            eprint!("Download for offline play? [y/N] ");
            std::io::stderr().flush()?;
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            matches!(answer.trim(), "y" | "Y" | "yes")
        } else {
            true
        };
        writeln!(input, "{}", if download { "download" } else { "skip" })?;
        let next = receive()?;
        let mut offline = Offline::reopen(&home, details)?;
        if download {
            offline.download()?;
        }
        let recovered = play(&offline, details, 3, MAP, None, true)?;
        ensure!(installed == recovered, "changed save");
        if !download {
            ensure!(!home.join("chapter.bin").exists() && offline.read(chapter).is_err());
            trials[who] = json!({"installed":installed,"direct":direct,"recovered":recovered,"download":false});
            message = next;
            continue;
        }
        let later = play(&offline, details, 4, chapter, None, false)?;
        ensure!(
            later["pixels"] != installed["pixels"],
            "chapter was not replaced"
        );
        let mut hashes = json!({});
        let catalog: Catalog = serde_json::from_slice(&offline.read("catalog.json")?)?;
        for (name, pack) in catalog {
            let hash = digest(&offline.read(&name)?);
            ensure!(hash == pack.sha256);
            hashes[name] = json!(hash);
        }
        // The media comparison reopens Jo's installation after this process
        // exits. In an ordinary distribution run both readers test offload.
        let retention = if who == "jo" && std::env::args().nth(2).as_deref() == Some("--playback") {
            json!({"retained_for_playback":true})
        } else {
            offline.exercise()?
        };
        trials[who] = json!({"assets":hashes,"installed":installed,"direct":direct,
            "recovered":recovered,"chapter":later,"retention":retention});
        message = next;
    }
    ensure!(child.wait()?.success());
    ensure!(trials["jo"]["recovered"] == trials["lee"]["recovered"]);
    if !choose {
        ensure!(trials["jo"]["assets"] == trials["lee"]["assets"]);
        ensure!(message["jo"]["chapter_supplier"] != message["lee"]["chapter_supplier"]);
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"delivery":message,"games":trials}))?
    );
    Ok(())
}
