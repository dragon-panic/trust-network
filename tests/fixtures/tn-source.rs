//! Cache-only source for a private directory of paid indexed memberships.
//! No wallet, issuance request, provider route or fallback to a remote read.
use anyhow::{Context, Result, ensure};
use cas::{Blocks, Child};
use crypto::{Address, Credential, Signed};
use delivery::membership::Pass;
use local_storage::{Installation, cache::Local};
use market::Cache as _;
use serde::Serialize;
use service_host::Network;
use std::{
    env, fs,
    io::{self, Read},
    path::Path,
};
use webm::indexed::{self, Selection};

fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(path)?.take(max + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= max);
    Ok(data)
}

fn record<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&read(path, 64 * 1024)?)?)
}

struct Cache {
    blocks: Blocks,
    host: Option<Local>,
    through: u64,
}

impl indexed::Source for Cache {
    fn fetch(&self, address: Address) -> Result<Vec<u8>> {
        ensure!(types::now()? <= self.through, "expired membership");
        if let Some(cache) = &self.host
            && let Some(bytes) = cache.get(address)?
        {
            return Ok(bytes);
        }
        let bytes = self.blocks.get(address)?;
        if let Some(cache) = &self.host {
            cache.put(address, &bytes)?;
        }
        Ok(bytes)
    }
}

#[derive(Serialize)]
struct Item {
    label: String,
    seconds: u32,
    segment: u32,
    revision: String,
    through: u64,
    profile: &'static str,
}

fn inspect(
    folder: &Path,
    pins: &Network,
    viewer: Credential,
) -> Result<(Item, Signed<indexed::Edition>)> {
    let edition: Signed<indexed::Edition> = record(&folder.join("edition"))?;
    let pass: Pass = record(&folder.join("pass"))?;
    pass.verify(pins, viewer.id)?;
    let offer = &pass.purchase.offer;
    edition.verify(offer.issuer)?;
    let film = &edition.body;
    film.validate()?;
    ensure!(
        pass.purchase.accepted.issuer == viewer
            && types::now()? <= offer.body.through
            && edition.reference()? == offer.body.edition
            && film.root == offer.body.root
            && film.logical_bytes == offer.body.logical_bytes
            && film.logical_bytes <= 64 << 20,
        "unavailable edition"
    );
    let us = film.segments[0].duration_us;
    ensure!(
        us.is_multiple_of(1_000_000) && film.segments.iter().all(|s| s.duration_us == us),
        "expected uniform whole-second cuts"
    );
    let segment = u32::try_from(us / 1_000_000)?;
    let seconds = segment * u32::try_from(film.segments.len())?;
    ensure!((1..=40).contains(&seconds), "unsupported duration");
    let item = Item {
        label: film.title.clone(),
        seconds,
        segment,
        revision: pass.activation.reference()?.to_string(),
        through: offer.body.through,
        profile: "webm-av1-opus-320x180-25-mono",
    };
    Ok((item, edition))
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = args.next().context("missing private directory")?;
    let dir = Path::new(&root);
    // Only the local operator supplies the attachment and viewer pin.
    // Membership verification reads roles from the attachment without
    // opening any service or wallet.
    ensure!(fs::metadata(dir.join("attachment.json"))?.len() <= 128 * 1024);
    let pins = Network::open(dir)?;
    let name = String::from_utf8(read(&dir.join("viewer"), 128)?)?;
    let viewer = pins.attachment.role(name.trim())?;
    let action = args.next().context("expected action")?;
    if action == "list" {
        ensure!(args.next().is_none());
        let mut items = Vec::new();
        for slot in 1..=9 {
            let folder = dir.join(slot.to_string());
            if !folder.try_exists()? {
                break;
            }
            items.push(inspect(&folder, &pins, viewer)?.0);
        }
        ensure!(!items.is_empty());
        serde_json::to_writer(io::stdout().lock(), &items)?;
        return Ok(());
    }

    ensure!(action == "play");
    let slot = args.next().context("expected item")?;
    let revision = args.next().context("expected revision")?;
    let start = args.next().context("expected start time")?;
    ensure!(args.next().is_none());
    let slot: u8 = slot.to_str().context("invalid item")?.parse()?;
    ensure!((1..=9).contains(&slot));
    let folder = dir.join(slot.to_string());
    let (item, edition) = inspect(&folder, &pins, viewer)?;
    ensure!(revision.to_str() == Some(item.revision.as_str()));
    let start: u32 = start.to_str().context("invalid time")?.parse()?;
    ensure!(start < item.seconds && start.is_multiple_of(item.segment));
    let child: Child = record(&folder.join("share"))?;
    let source = Cache {
        // Only the trusted operator may select a host cache. No raw block
        // operation is exposed by this adapter. inspect verified the pass.
        host: env::var_os("TN_HOST_CACHE")
            .map(|p| Installation::open(Path::new(&p))?.cache(512 << 20))
            .transpose()?,
        blocks: Blocks::at(&folder.join("blocks")),
        through: item.through,
    };
    let screening = indexed::Screening {
        publisher: edition.issuer,
        member: viewer.id,
        edition: &edition,
        child: &child,
        session: &folder,
    };
    let selection = Selection {
        start: (start / item.segment) as usize,
        ..Selection::default()
    };
    screening.play(&source, &selection, io::stdout().lock())?;
    Ok(())
}

fn main() {
    if run().is_err() {
        eprintln!("Cached selection unavailable");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use webm::indexed::Source;

    #[test]
    fn expired_pass_refuses_an_already_cached_block() -> Result<()> {
        let root = std::env::temp_dir().join(format!("media-source-{}", crypto::Id::new()?));
        let host = Installation::open(&root)?;
        let data = b"encrypted recording";
        let address = Address::of(data);
        let cache = host.cache(8192)?;
        cache.put(address, data)?;
        let mut source = Cache {
            blocks: Blocks::at(&root.join("absent")),
            host: Some(cache),
            through: types::now()? + 60,
        };
        assert_eq!(source.fetch(address)?, data);
        source.through = types::now()? - 1;
        assert!(
            source
                .fetch(address)
                .unwrap_err()
                .to_string()
                .contains("expired")
        );
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
