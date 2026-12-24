//! No provider files are opened by the client SDK. The node owns validation,
//! export and the irreversible retirement decision.
use super::*;
use backup::operator::{Cutoff, Export, Files, Operator, Package, digest};
use crypto::{Id, Signed};
use protocol::resources::Collection;
use std::collections::{BTreeMap, BTreeSet};

fn collect(home: &Path, dir: &Path, out: &mut Files) -> Result<()> {
    if !dir.try_exists()? {
        return Ok(());
    }
    for item in dir.read_dir()? {
        let item = item?;
        let path = item.path();
        ensure!(
            !item.file_type()?.is_symlink(),
            "unexpected link in provider"
        );
        if item.file_type()?.is_dir() {
            collect(home, &path, out)?;
        } else if path.extension().is_some_and(|x| x == "json") {
            let name = item.file_name();
            let name = name.to_str().context("invalid event name")?;
            ensure!(
                name.len() == 25 && name.is_ascii() && name[..20].parse::<u64>().is_ok(),
                "unexpected provider event"
            );
            out.insert(
                path.strip_prefix(home)?
                    .to_str()
                    .context("invalid location")?
                    .into(),
                fs::read_to_string(&path)?,
            );
        }
    }
    Ok(())
}
fn cutoff(home: &Path, pins: &Pins, retired: bool, restore: bool) -> Result<(Operator, Files)> {
    pins.validate(home, &pins.alias)?;
    let (net, admin) = pins.service(home, "network")?;
    let (data, provider) = pins.service(home, "ids")?;
    let dir = net.directory()?;
    let storage =
        identity::collections::Collections::new(&data.providers, &provider, admin.credential());
    let mut directory = Files::new();
    let mut bulk = Files::new();
    for file in ["pins", "network/attachment.json", "ids/attachment.json"] {
        directory.insert(file.into(), fs::read_to_string(home.join(file))?);
    }
    collect(home, &net.providers, &mut directory)?;
    collect(home, &data.providers, &mut bulk)?;
    let mut streams = BTreeMap::new();
    let mut definitions = Files::new();
    let mut subjects = BTreeSet::new();
    let mut peers = BTreeSet::new();
    let mut collections = BTreeSet::new();
    for (file, bytes) in directory.iter().chain(&bulk) {
        if !file.contains("/providers/") {
            continue;
        }
        let (name, seq) = file.rsplit_once('/').context("invalid path")?;
        let count = streams.entry(name.to_string()).or_insert(0u64);
        *count += 1;
        ensure!(seq == format!("{:020}.json", *count), "gap in {name}");
        let path: Vec<_> = name.split('/').collect();
        let owner = match path.first() {
            Some(&"network") => admin.id(),
            Some(&"ids") => provider.id(),
            _ => anyhow::bail!("unexpected provider path"),
        };
        ensure!(
            path.get(2).is_some_and(|id| *id == owner.to_string()),
            "wrong provider stream"
        );
        match path.as_slice() {
            ["network", "providers", _, "irs", "peers", peer] => {
                peers.insert(peer.parse::<Id>()?);
            }
            ["network", "providers", _, "irs", subject] => {
                subjects.insert(subject.parse::<Id>()?);
            }
            ["network", "providers", _, "offers", _] => {
                let claim: Signed<client::invitation::Offer> = serde_json::from_str(bytes)?;
                claim.verify(admin.credential())?;
            }
            ["network", "providers", _, "ncs"] => {
                let _: circuit::CircuitEvent = serde_json::from_str(bytes)?;
            }
            [
                "ids",
                "providers",
                _,
                "collections",
                network,
                subject,
                label,
            ] => {
                ensure!(
                    *network == admin.credential().storage_key().to_string(),
                    "foreign local history"
                );
                collections.insert((subject.parse()?, label.parse()?));
                let event: Value = serde_json::from_str(bytes)?;
                if let Some(d) = event
                    .get("Defined")
                    .or_else(|| event.get("Imported")?.get("definition"))
                {
                    definitions.insert(name.into(), serde_json::to_string(d)?);
                }
            }
            _ => anyhow::bail!("unexpected operator stream {name}"),
        }
    }
    for peer in peers {
        dir.peer_authority(&admin, peer)?
            .context("missing peer history")?;
    }
    for subject in subjects {
        dir.audit_subject(subject)?;
        if restore {
            dir.suspend_imports(&admin, subject)?;
        }
    }
    for (subject, collection) in collections {
        let payloads = storage.audit_offline(
            Collection {
                subject,
                collection,
            },
            restore,
        )?;
        // Include only accepted data, excluding incomplete uploads and mutable
        // placement hints. Recovery serves these bytes directly.
        for path in payloads {
            let name = path
                .strip_prefix(home)?
                .to_str()
                .context("invalid path")?
                .to_owned();
            bulk.insert(name, backup::operator::encode_payload(&fs::read(path)?));
        }
    }
    let record = Cutoff {
        network: admin.credential(),
        ids: provider.credential(),
        retired,
        directory: digest(&directory)?,
        histories: digest(&bulk)?,
        streams,
        definitions,
    };
    Ok((
        Operator {
            network: admin.sign(record.clone())?,
            ids: provider.sign(record)?,
            directory,
        },
        bulk,
    ))
}
fn approval(detail: &str) -> Result<()> {
    use std::io::Write;
    let mut console = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")?;
    writeln!(console, "{detail}")?;
    write!(console, "Type yes > ")?;
    console.flush()?;
    requests::confirm(&mut console)
}
pub fn snapshot(home: &Path, recipient: &[u8; 32], roles: &[String], retire: bool) -> Result<()> {
    let _guard = setup::lock(home)?;
    let exclusive = fs::File::open(home)?;
    exclusive.try_lock()?;
    let pins = Pins::open(home)?;
    let fence = home.join("retired");
    ensure!(retire || !fence.try_exists()?, "retired operator");
    let (operator, bulk) = cutoff(home, &pins, retire, false)?;
    let mut keys = vec![];
    for role in roles {
        ensure!(matches!(role.as_str(), "network" | "ids"), "unknown role");
        let (_, wallet) = pins.service(home, role)?;
        approval(&format!(
            "Export {role} signing key {} to recipient fingerprint {}. This permits operating the service.",
            wallet.id(),
            crypto::Address::of(recipient)
        ))?;
        keys.push(Package::wrap(
            format!("operator:{role}"),
            &wallet,
            recipient,
        )?);
    }
    if retire {
        approval(
            "Retire this operator permanently at this exact cutoff. Retain the archive and a verified kit.",
        )?;
        store::save(&fence, &operator.network)?;
    }
    serde_json::to_writer(
        io::stdout(),
        &Export {
            operator,
            bulk,
            keys,
        },
    )?;
    Ok(())
}
pub fn reconcile(home: &Path, owners: &[Id]) -> Result<()> {
    let _guard = setup::lock(home)?;
    ensure!(
        home.ends_with(".installing/operator"),
        "reconcile only in an isolated installation"
    );
    let pins: Pins = store::load(&home.join("pins"))?;
    ensure!(
        pins.network.endpoint.local_path()?
            == home
                .parent()
                .unwrap()
                .parent()
                .context("missing destination")?
                .join("operator/directory"),
        "changed location"
    );
    let expected: Signed<Cutoff> = serde_json::from_reader(io::stdin())?;
    expected.verify(pins.network.issuer)?;
    ensure!(
        expected.body.retired && cutoff(home, &pins, true, false)?.0.network == expected,
        "unverified final cutoff"
    );
    cutoff(home, &pins, true, true)?;
    let (lab, admin) = pins.service(home, "network")?;
    let mut keep = owners.to_vec();
    keep.extend([admin.id(), pins.ids.id]);
    circuit::Ncs::at(&lab.providers, admin.credential()).restrict_recovered(&admin, &keep)?;
    Ok(())
}
