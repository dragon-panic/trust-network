mod lab;
use anyhow::{Context, Result, bail, ensure};
use lab::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
};
use trust_local_storage::{Installation, atomic, cache::Local};
use trust_network::{
    Address, Id, Wallet,
    archive::Cache,
    resources::{Content, Exact, Link, Relation},
};

fn input(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        (1..=MAX_BYTES).contains(&(bytes.len() as u64)),
        "invalid input size"
    );
    Ok(bytes)
}

#[derive(Default, Serialize)]
struct Transfer {
    // Only successful zero-price purchases count. The client rejects paid offers.
    delivery_charges: u64,
    supplier_bytes: BTreeMap<String, usize>,
    cache_hits: usize,
}

struct Buyer<'a> {
    lab: &'a Lab,
    reader: &'a Wallet,
    cache: Local,
    transfer: Transfer,
}

impl<'a> Buyer<'a> {
    fn new(lab: &'a Lab, index: usize) -> Result<Self> {
        let reader = &lab.readers[index];
        let cache =
            Installation::open(&lab.root.join(format!("cache-{index}")))?.cache(192 << 20)?;
        Ok(Self {
            lab,
            reader,
            cache,
            transfer: Transfer::default(),
        })
    }

    // Jo separately approves a copy of one encrypted pack on her other device.
    // A local cache hit alone must never announce or serve those blocks.
    fn share_on_device(&self, pin: &Exact) -> Result<()> {
        let mut edition = self.lab.edition(self.reader, pin)?;
        let mut blocks = BTreeMap::new();
        edition.copy(
            |hash| {
                let bytes = self.cache.get(hash)?.context("missing shared block")?;
                blocks.insert(hash, bytes.clone());
                Ok(bytes)
            },
            io::sink(),
        )?;
        ensure!(edition.verified(), "unverified device seed");
        self.lab.archive(self.reader, &self.lab.device)?.deposit(
            Id::new()?,
            &blocks,
            std::time::UNIX_EPOCH.elapsed()?.as_secs() + 3600,
        )?;
        Ok(())
    }

    // Every attempt rechecks IDS access, including a fully cached copy.
    fn fetch(
        &mut self,
        pin: &Exact,
        disclose_to: Option<&Wallet>,
        interrupt: bool,
    ) -> Result<Vec<u8>> {
        let mut edition = self.lab.edition(self.reader, pin)?;
        let mut service = None;
        let mut output = Vec::new();
        let root = edition.root();
        edition.copy(
            |hash| {
                if let Some(bytes) = self.cache.get(hash)? {
                    self.transfer.cache_hits += 1;
                    return Ok(bytes);
                }
                if interrupt && hash != root {
                    bail!("chapter interrupted");
                }
                let seller = disclose_to.context("supplier disclosure not approved")?;
                if service.is_none() {
                    service = Some(self.lab.archive(self.reader, seller)?);
                }
                let client = service.as_mut().unwrap();
                let quote = client.quote(hash)?;
                let (bytes, _) = client.fetch(Id::new()?, &quote)?;
                self.transfer.delivery_charges += quote.body.terms.price;
                self.cache.put(hash, &bytes)?;
                *self
                    .transfer
                    .supplier_bytes
                    .entry(seller.id().to_string())
                    .or_default() += bytes.len();
                Ok(bytes)
            },
            &mut output,
        )?;
        ensure!(edition.verified(), "unverified read");
        Ok(output)
    }
}

fn extension(source: &Path, output: &Path) -> Result<Value> {
    let mut lab = Lab::new()?;
    let bytes = input(source)?;
    let pin = lab.publish("decoder", EXTENSION, &bytes)?;
    lab.allow(&lab.author, &pin, &lab.readers[0])?;
    let mut buyer = Buyer::new(&lab, 0)?;
    let recovered = buyer.fetch(&pin, Some(&lab.sellers[0]), false)?;
    ensure!(recovered == bytes, "decoder changed");
    atomic(output, &recovered, false)?;
    Ok(
        json!({"address":lab.address(&pin),"sha256":Address::of(&recovered).to_string(),"size":recovered.len(),"delivery":buyer.transfer}),
    )
}

const VALLEY: &str = "maps/valley.bin";
const CHAPTER: &str = "maps/chapter.bin";
const FILES: [(&str, &str, bool); 7] = [
    (VALLEY, "data", true),
    ("images/mill.rgba", "rgba8", true),
    (CHAPTER, "data", false),
    ("media/film.webm", "webm", false),
    ("media/music.opus", "opus", false),
    ("media/photo.png", "png", false),
    ("media/cue.opus", "opus", false),
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Digest {
    sha256: String,
    size: usize,
}

impl Digest {
    fn new(bytes: &[u8]) -> Self {
        Self {
            sha256: Address::of(bytes).to_string(),
            size: bytes.len(),
        }
    }
    fn check(&self, bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() == self.size && self.sha256 == Address::of(bytes).to_string(),
            "changed file"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Asset {
    address: String,
    #[serde(flatten)]
    digest: Digest,
    format: String,
    offline: bool,
}

type Catalog = BTreeMap<String, Asset>;

fn relation(name: &str, pin: Exact) -> Relation {
    Relation {
        name: name.into(),
        target: Link::Revision(pin),
    }
}

fn related(links: &[Relation], name: &str) -> Result<Exact> {
    let Some(Relation {
        target: Link::Revision(pin),
        ..
    }) = links.iter().find(|r| r.name == name)
    else {
        bail!("missing exact {name} link")
    };
    Ok(pin.clone())
}

fn filename(name: &str) -> &str {
    name.rsplit('/').next().unwrap()
}

/// Author and curator have separate collections and signing keys.
fn publish(lab: &mut Lab, dir: &Path) -> Result<[String; 2]> {
    let bytes = input(&dir.join("game.pkg"))?;
    let package = lab.publish("game.pkg", PACK, &bytes)?;
    let mut links = Vec::new();
    let mut catalog = Catalog::new();
    for (name, format, offline) in FILES {
        let path = dir.join(filename(name));
        if name.starts_with("media/") && !path.try_exists()? {
            continue;
        }
        let bytes = input(&path)?;
        let pin = lab.publish(name, PACK, &bytes)?;
        for reader in &lab.readers {
            lab.allow(&lab.author, &pin, reader)?;
        }
        catalog.insert(
            name.into(),
            Asset {
                address: lab.address(&pin),
                digest: Digest::new(&bytes),
                format: format.into(),
                offline,
            },
        );
        links.push(relation(filename(name), pin));
    }
    let manifest = lab.post(
        &lab.author,
        "catalog",
        MANIFEST,
        Content::Document {
            definition: None,
            links,
            value: serde_json::to_vec(&catalog)?,
        },
    )?;
    let release = lab.post(
        &lab.author,
        "game",
        RELEASE,
        Content::Document {
            definition: None,
            links: vec![
                relation("package", package.clone()),
                relation("assets", manifest.clone()),
            ],
            value: serde_json::to_vec(&Digest::new(&bytes))?,
        },
    )?;
    for reader in &lab.readers {
        for pin in [&release, &manifest, &package] {
            lab.allow(&lab.author, pin, reader)?;
        }
    }
    let review = lab.post(
        &lab.curator,
        "pick",
        REVIEW,
        Content::Linked {
            target: Link::Revision(release.clone()),
            value: b"Settlement game".to_vec(),
        },
    )?;
    lab.allow(&lab.curator, &review, &lab.readers[1])?;
    Ok([lab.address(&release), lab.address(&review)])
}

fn exchange(message: Value) -> Result<String> {
    println!("{message}");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().lock().take(1024).read_line(&mut line)?;
    ensure!(line.pop() == Some('\n'), "missing host request");
    Ok(line)
}

fn install(lab: &Lab, dir: &Path, index: usize, route: &str, interactive: bool) -> Result<Value> {
    let who = ["jo", "lee"][index];
    let dir = dir.join(who);
    fs::create_dir(&dir)?;
    let mut buyer = Buyer::new(lab, index)?;
    let actor = buyer.reader;
    let mut release = lab.exact(route)?;
    if index == 1 {
        let Content::Linked {
            target: Link::Revision(pin),
            ..
        } = lab.read(actor, &release, &lab.curator, REVIEW)?
        else {
            bail!("invalid recommendation")
        };
        release = pin;
    }
    let Content::Document { links, value, .. } = lab.read(actor, &release, &lab.author, RELEASE)?
    else {
        bail!("missing release")
    };
    let package = related(&links, "package")?;
    let manifest = related(&links, "assets")?;
    ensure!(package.schema == PACK, "package format");
    let digest: Digest = serde_json::from_slice(&value)?;
    let Content::Document { links, value, .. } =
        lab.read(actor, &manifest, &lab.author, MANIFEST)?
    else {
        bail!("missing catalog")
    };
    let catalog: Catalog = serde_json::from_slice(&value)?;
    ensure!(links.len() == catalog.len(), "unlisted pack");
    let mut packs = BTreeMap::new();
    for (name, asset) in &catalog {
        ensure!(
            FILES.contains(&(name.as_str(), asset.format.as_str(), asset.offline)),
            "unknown asset"
        );
        let pin = lab.exact(&asset.address)?;
        ensure!(
            pin.schema == PACK && pin == related(&links, filename(name))?,
            "changed pack"
        );
        packs.insert(name.as_str(), pin);
    }
    ensure!(
        FILES[..3]
            .iter()
            .all(|(name, _, _)| packs.contains_key(*name)),
        "missing game asset"
    );
    let game = buyer.fetch(&package, Some(&lab.sellers[index]), false)?;
    digest.check(&game)?;
    atomic(&dir.join("game.pkg"), &game, false)?;
    atomic(&dir.join("catalog.json"), &value, false)?;
    let mut opening_bytes = game.len();
    for (&name, pin) in &packs {
        let pack = &catalog[name];
        if pack.offline {
            let seller = if index == 1 && name == VALLEY {
                &lab.device
            } else {
                &lab.sellers[index]
            };
            let bytes = buyer.fetch(pin, Some(seller), false)?;
            pack.digest.check(&bytes)?;
            atomic(&dir.join(filename(name)), &bytes, false)?;
            opening_bytes += bytes.len();
        }
    }
    if index == 0 {
        buyer.share_on_device(&packs[VALLEY])?;
    }
    let mut details = json!({
        "map_supplier":if index == 1 { lab.device.id().to_string() } else { lab.sellers[0].id().to_string() },
        "network":lab.network().to_string(), "route":route,
        "network_credential":lab.network.credential(), "persona":actor.id().to_string(),
        "package":lab.address(&package), "manifest":lab.address(&manifest), "release":lab.address(&release),
        "package_sha256":digest.sha256,"catalog_sha256":Address::of(&value).to_string(),
        "opening_bytes":opening_bytes,"opening_archive_bytes":buyer.transfer.supplier_bytes.values().sum::<usize>(),
        "later_bytes":catalog.values().filter(|p| !p.offline).map(|p| p.digest.size).sum::<usize>()
    });
    if interactive {
        let address = exchange(json!({"reader":who,"details":details}))?;
        ensure!(
            address == catalog[VALLEY].address,
            "unexpected map revision"
        );
    }

    // The runtime address gets a new IDS read on a separate circuit.
    let pin = &packs[VALLEY];
    let mut client = lab.client(actor)?;
    let mut source = client.open_item(pin.item, PACK)?;
    ensure!(source.pin() == pin, "map revision changed");
    let mut map = Vec::new();
    source.copy(&(), &mut map)?;
    ensure!(source.verified(), "unverified IDS bytes");
    catalog[VALLEY].digest.check(&map)?;
    atomic(&dir.join("network.bin"), &map, false)?;
    if interactive {
        match exchange(json!({"reader":who,"ready":"network.bin"}))?.as_str() {
            "download" => (),
            "skip" => {
                details["delivery"] = json!(buyer.transfer);
                return Ok(details);
            }
            _ => bail!("unexpected download decision"),
        }
    }

    for (&name, pin) in &packs {
        let pack = &catalog[name];
        if pack.offline {
            continue;
        }
        if name == CHAPTER {
            let error = buyer
                .fetch(pin, Some(&lab.sellers[index]), true)
                .err()
                .context("chapter was already present")?;
            ensure!(
                error.root_cause().to_string() == "chapter interrupted",
                "{error:#}"
            );
        }
        let before = buyer.transfer.cache_hits;
        let bytes = buyer.fetch(pin, Some(&lab.sellers[1 - index]), false)?;
        if name == CHAPTER {
            ensure!(
                buyer.transfer.cache_hits > before,
                "resumed without the original root"
            );
        }
        pack.digest.check(&bytes)?;
        atomic(&dir.join(filename(name)), &bytes, false)?;
    }
    details["chapter_supplier"] = json!(lab.sellers[1 - index].id().to_string());
    details["delivery_charges"] = json!(buyer.transfer.delivery_charges);
    details["delivery"] = json!(buyer.transfer);
    Ok(details)
}

fn game(dir: &Path, interactive: bool) -> Result<Value> {
    let mut lab = Lab::new()?;
    let routes = publish(&mut lab, dir)?;
    let jo = install(&lab, dir, 0, &routes[0], interactive)?;
    let lee = install(&lab, dir, 1, &routes[1], interactive)?;
    for key in [
        "package",
        "manifest",
        "release",
        "package_sha256",
        "catalog_sha256",
    ] {
        ensure!(jo[key] == lee[key], "readers disagree on {key}");
    }
    Ok(json!({"jo":jo,"lee":lee}))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let report = match &args[..] {
        [flag, source, output] if flag == Path::new("--extension") => extension(source, output)?,
        [dir] => game(dir, false)?,
        [flag, dir] if flag == Path::new("--interactive") => game(dir, true)?,
        _ => bail!("expected [--interactive] DIR or --extension FILE OUTPUT"),
    };
    println!("{report}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::authorization::Revoke;

    #[test]
    fn neither_a_reader_grant_nor_a_cache_hit_authorizes_the_other() -> Result<()> {
        let mut lab = Lab::new()?;
        let bytes = vec![51; 9000];
        let pin = lab.publish("map", PACK, &bytes)?;
        let mut buyer = Buyer::new(&lab, 0)?;
        let supplier = &lab.sellers[0];
        assert!(buyer.fetch(&pin, Some(supplier), false).is_err());
        let grant = lab.allow(&lab.author, &pin, buyer.reader)?;
        assert!(buyer.fetch(&pin, None, false).is_err());
        assert!(buyer.transfer.supplier_bytes.is_empty());
        assert_eq!(buyer.fetch(&pin, Some(supplier), false)?, bytes);
        assert_eq!(buyer.fetch(&pin, None, false)?, bytes);
        let mut edition = lab.edition(buyer.reader, &pin)?;
        let edition_root = edition.root();
        assert!(
            edition
                .copy(
                    |hash| {
                        let mut block = buyer.cache.get(hash)?.unwrap();
                        if hash != edition_root {
                            block[0] ^= 1;
                        }
                        Ok(block)
                    },
                    io::sink()
                )
                .is_err()
        );
        assert!(!edition.verified());
        lab.client(&lab.author)?
            .withdraw(pin.item.collection, lab.author.sign(Revoke { grant })?)?;
        assert!(buyer.fetch(&pin, None, false).is_err());
        Ok(())
    }

    #[test]
    fn distinct_routes_and_suppliers_preserve_verified_bytes() -> Result<()> {
        let tmp = Lab::new()?;
        fs::write(tmp.root.join("game.pkg"), b"package")?;
        for (name, _, _) in FILES {
            fs::write(tmp.root.join(filename(name)), name.repeat(650))?;
        }
        let report = game(&tmp.root, false)?;
        assert_ne!(report["jo"]["route"], report["lee"]["route"]);
        assert_ne!(
            report["jo"]["chapter_supplier"],
            report["lee"]["chapter_supplier"]
        );
        for who in ["jo", "lee"] {
            let dir = tmp.root.join(who);
            let details = &report[who];
            assert_eq!(details["delivery_charges"], 0);
            assert_eq!(details["delivery"]["cache_hits"], 1);
            assert_eq!(
                fs::read(dir.join("network.bin"))?,
                fs::read(dir.join("valley.bin"))?
            );
            for (name, _, _) in FILES {
                assert_eq!(
                    fs::read(dir.join(filename(name)))?,
                    fs::read(tmp.root.join(filename(name)))?
                );
            }
        }
        Ok(())
    }
}
