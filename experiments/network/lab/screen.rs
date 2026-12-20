//! Unattended screening in three disconnected Linux guests. The supervisor
//! forwards public installation records and fixed transitions. The activation,
//! private share and every Archive request travel on authenticated TN circuits.
#[path = "screen/capacity.rs"]
mod capacity;
#[path = "screen/carriage.rs"]
mod carriage;
#[path = "screen/race.rs"]
mod race;
#[path = "screen/viewer.rs"]
mod viewer;
#[path = "screen/workshop.rs"]
mod workshop;

use anyhow::{Context, Result, ensure};
use client::{Attachment, routes::Target};
use crypto::{Address, Credential, Id, Signed, Wallet};
use kerux::media::{indexed, membership};
use runtime::{
    Network,
    endpoint::{
        self,
        link::{Binding, Identity, Link, Neighbor, Port, ServiceBinding},
    },
    transit::{self, management::READER},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::Command,
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use trust_network::{Pattern, profiles, resolution::Registration};

const DIRECT: Binding = Binding {
    generation: 1,
    outgoing: 42,
    incoming: 81,
};
const ISSUE: &str = "workshop-pass/1";
const TITLE: &str = "Packet of wildflowers";

fn peak_kib() -> Result<u64> {
    let status = fs::read_to_string("/proc/self/status")?;
    let peak = status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .context("missing memory statistics")?;
    Ok(peak
        .split_whitespace()
        .next()
        .context("empty memory statistics")?
        .parse()?)
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn read<T: DeserializeOwned>() -> Result<T> {
    let mut line = String::new();
    ensure!(io::stdin().read_line(&mut line)? > 0, "closed lab control");
    Ok(serde_json::from_str(&line)?)
}

fn expect(marker: &str) -> Result<()> {
    ensure!(read::<String>()? == marker, "expected {marker}");
    Ok(())
}

fn write(value: impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string(&value)?);
    Ok(io::stdout().flush()?)
}

fn bind(key: &Identity, remote: Vec<u8>, device: &str) -> Result<Arc<Port>> {
    let (local, peer) = match device {
        "roof0" => ("1.1", "1.2"),
        "west0" => ("1.2", "1.1"),
        "east0" => ("2.1", "2.2"),
        "line0" => ("2.2", "2.1"),
        "alt0" if std::env::args().nth(1).as_deref() == Some("host") => ("3.2", "3.1"),
        "alt0" => ("3.1", "3.2"),
        _ => anyhow::bail!("unknown interface"),
    };
    Port::bind(
        key,
        Neighbor {
            device: device.into(),
            local: format!("10.77.{local}:44446").parse()?,
            peer: format!("10.77.{peer}:44446").parse()?,
            certificate: remote,
        },
    )
}

fn decoded(path: &str) -> Result<[Address; 2]> {
    let digest = |track, format| -> Result<_> {
        let output = Command::new("ffmpeg")
            .args([
                "-nostdin", "-xerror", "-v", "error", "-threads", "1", "-i", path, "-map", track,
                "-threads", "1", "-f", format, "-",
            ])
            .output()?;
        ensure!(
            output.status.success() && !output.stdout.is_empty(),
            "decode failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(Address::of(&output.stdout))
    };
    Ok([digest("0:v", "rawvideo")?, digest("0:a", "s16le")?])
}

#[derive(Serialize, Deserialize)]
struct Pins {
    roles: Attachment,
    workshop: Vec<u8>,
    alt: Vec<u8>,
    keydesk: Signed<ServiceBinding>,
    primary: Signed<ServiceBinding>,
    replacement: Signed<ServiceBinding>,
    edition: Signed<indexed::Edition>,
    offer: Signed<membership::Offer>,
    decoded: [Address; 2],
}

#[derive(Serialize, Deserialize)]
struct Application {
    registration: Signed<Registration>,
    accepted: Signed<membership::Acceptance>,
    roof: Vec<u8>,
    alt: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct Neighbors {
    west: Vec<u8>,
    east: Vec<u8>,
    offer: Signed<transit::Offer>,
}

/// Model a cold start in the same private home. Exec drops all sockets,
/// workers and in-memory grants while retaining the supervisor control pipe.
fn restart(record: &impl Serialize) -> Result<()> {
    use std::os::unix::process::CommandExt;
    store::save(Path::new("startup.json"), record)?;
    let role = std::env::args().nth(1).context("missing guest role")?;
    Err(Command::new("/work/screen")
        .arg(role)
        .arg("restore")
        .exec()
        .into())
}

fn restoring() -> bool {
    std::env::args().nth(2).as_deref() == Some("restore")
}

fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("fifo") {
        return workshop::fifo();
    }
    ensure!(std::env::current_dir()? == Path::new("/tmp") && !Path::new("/dev/net/tun").exists());
    if std::env::args().nth(2).as_deref() == Some("capacity") {
        return capacity::run(&std::env::args().nth(1).unwrap());
    }
    if std::env::args().nth(2).as_deref() == Some("race") {
        return race::run(&std::env::args().nth(1).unwrap());
    }
    match std::env::args().nth(1).as_deref() {
        Some("host") => workshop::host(),
        Some("relay") => carriage::relay(),
        Some("laptop") => viewer::laptop(),
        _ => anyhow::bail!("expected an isolated screening guest"),
    }
}
