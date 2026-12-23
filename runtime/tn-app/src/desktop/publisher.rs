//! Native publisher commands. This role owns a dedicated application key.
//! No guest proposal, participant approval or agent record request reaches it.
use crate::{release, storage};
use anyhow::{Context, Result, bail, ensure};
use app_runtime::admission::{MAX_DECLARATION, Package, SIGNING_DOMAIN};
use ed25519_dalek::{Signer as _, SigningKey};
use rustix::fs::{Mode, OFlags, open};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Read,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
};
use tn_app::releases::{
    Encoding, address, latest,
    publish::{Options, Publisher, definition},
};
use trust_network::{
    Address, Authority, Credential, Id, Wallet, local_operator, profiles, publications,
    resolution::Lookup,
};

pub const USAGE: &str = "tn-app publisher init HOME NETWORK [WALLET] | enroll HOME | assign HOME | placement HOME | setup HOME APPROVAL | sign HOME DECLARATION COMPONENT SEQUENCE NEW_BUNDLE | retain HOME SHA256 ARCHIVE_GUID THROUGH | (publish HOME BUNDLE | resume HOME) SHA256 ARCHIVE_GUID THROUGH [--latest-after N] [--feed-after N] [--encoding identity|packbits]";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attachment {
    subject: Id,
    network: Authority,
}

struct Private(Vec<u8>);
impl Drop for Private {
    fn drop(&mut self) {
        crypto::wipe(&mut self.0);
    }
}

fn private(path: &Path, directory: bool) -> Result<File> {
    let mut flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
    if directory {
        flags |= OFlags::DIRECTORY;
    }
    let file = File::from(open(path, flags, Mode::empty())?);
    let m = file.metadata()?;
    ensure!(
        m.uid() == rustix::process::geteuid().as_raw()
            && m.mode() & 0o077 == 0
            && (directory || (m.is_file() && m.nlink() == 1)),
        "expected a private signing directory or owner-only regular file"
    );
    Ok(file)
}

fn wallet(path: &Path) -> Result<(Wallet, Private)> {
    let mut bytes = Private(Vec::with_capacity(4097));
    private(path, false)?.take(4097).read_to_end(&mut bytes.0)?;
    ensure!(bytes.0.len() <= 4096, "oversize application wallet");
    let owner =
        Wallet::from_json(&bytes.0).map_err(|_| anyhow::anyhow!("invalid application wallet"))?;
    Ok((owner, bytes))
}

fn empty_home(home: &Path) -> Result<File> {
    if !home.try_exists()? {
        fs::DirBuilder::new().mode(0o700).create(home)?;
    }
    let lock = private(home, true)?;
    lock.try_lock()?;
    ensure!(
        fs::read_dir(home)?.next().is_none(),
        "signing home must be empty"
    );
    Ok(lock)
}

fn init(home: &Path, attachment: &str, existing: Option<&String>) -> Result<Value> {
    let pin = release::read_limit(Path::new(attachment), 64 * 1024)?;
    let network: Authority = if serde_json::from_slice::<Value>(&pin)?
        .get("networks")
        .is_some()
    {
        Authority::from_attachment(&pin)?
    } else {
        serde_json::from_slice(&pin)?
    };
    network.connection_method()?;
    let owner = match existing {
        Some(path) => wallet(Path::new(path))?.0,
        None => Wallet::new()?,
    };
    let _lock = empty_home(home)?;
    let bytes = Private(serde_json::to_vec(&owner)?);
    storage::atomic(&home.join("wallet"), &bytes.0, false)?;
    let pin = Attachment {
        subject: owner.id(),
        network,
    };
    storage::atomic(
        &home.join("publisher.json"),
        &serde_json::to_vec(&pin)?,
        false,
    )?;
    Ok(json!({
        "subject": owner.id().to_string(),
        "key_sha256": Address::of(&owner.credential().key).to_string(),
        "network": pin.network.issuer.id.to_string(),
        "network_key_sha256": Address::of(&pin.network.issuer.key).to_string(),
        "collection": definition(owner.id()).collection.collection.to_string(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeKey {
    id: Id,
    seed: [u8; 32],
}

impl Drop for CodeKey {
    fn drop(&mut self) {
        crypto::wipe(&mut self.seed);
    }
}

pub const DEV_USAGE: &str =
    "tn-app dev init DIR | sign DIR DECLARATION COMPONENT SEQUENCE NEW_BUNDLE";

/// A private project namespace fills the network field for operator builds.
/// There is no authority attachment and no publication or agent operation.
pub fn developer(args: &[String]) -> Result<Value> {
    let [cmd, dir, rest @ ..] = args else {
        bail!(DEV_USAGE)
    };
    let home = Path::new(dir);
    let key = home.join("development.key");
    let journal =
        || storage::Installation::open(&home.join("journal"))?.local_scope("tn/developer/1");
    match (cmd.as_str(), rest) {
        ("init", []) => {
            let _lock = empty_home(home)?;
            let owner = Wallet::new()?;
            let namespace = Id::new()?;
            let bytes = Private(serde_json::to_vec(&owner)?);
            storage::atomic(&key, &bytes.0, false)?;
            journal()?.save("identity", &(namespace, owner.credential()))?;
            Ok(json!({
                "namespace": namespace.to_string(),
                "subject": owner.id().to_string(),
                "key_sha256": Address::of(&owner.credential().key).to_string(),
            }))
        }
        ("sign", [_, _, _, _]) => {
            let lock = private(home, true)?;
            lock.try_lock()?;
            let (owner, secret) = wallet(&key)?;
            let journal = journal()?;
            let (namespace, expected) = journal
                .load::<(Id, Credential)>("identity")?
                .context("missing development identity")?;
            ensure!(owner.credential() == expected, "different development key");
            sign(namespace, expected, &secret, &journal, rest)
        }
        _ => bail!(DEV_USAGE),
    }
}

fn sign(
    network: Id,
    owner: Credential,
    wallet: &Private,
    journal: &storage::Space,
    inputs: &[String],
) -> Result<Value> {
    let [declaration, component, sequence, output] = inputs else {
        bail!("expected DECLARATION COMPONENT SEQUENCE NEW_BUNDLE")
    };
    let sequence: u64 = sequence.parse()?;
    let mut fields: Value =
        serde_json::from_slice(&release::read_limit(Path::new(declaration), 64 * 1024)?)?;
    let wasm = release::read_limit(Path::new(component), 1 << 20)?;
    let values = fields
        .as_object_mut()
        .context("expected a declaration object")?;
    for (name, expected) in [
        ("network", json!(network)),
        ("subject", json!(owner.id)),
        ("publisher", json!(owner.key)),
        ("sequence", json!(sequence)),
        ("length", json!(wasm.len())),
        ("sha256", json!(Address::of(&wasm))),
    ] {
        ensure!(
            values.get(name).is_none_or(|value| *value == expected),
            "inconsistent {name}"
        );
        values.insert(name.to_owned(), expected);
    }
    values.entry("description").or_insert(json!(""));
    let raw = serde_json::to_vec(&fields)?;
    ensure!(raw.len() <= MAX_DECLARATION, "oversize declaration");
    let mut bundle = vec![0; 64];
    bundle.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    bundle.extend_from_slice(&raw);
    bundle.extend_from_slice(&wasm);
    Package::parse(&bundle).context("invalid declaration or component")?;

    // Code signatures use a different domain from the wallet's typed records.
    let secret: CodeKey = serde_json::from_slice(&wallet.0)
        .map_err(|_| anyhow::anyhow!("invalid application key"))?;
    let key = SigningKey::from_bytes(&secret.seed);
    ensure!(
        secret.id == owner.id && key.verifying_key().to_bytes() == owner.key,
        "wrong application key"
    );
    bundle[..64].copy_from_slice(&key.sign(&[SIGNING_DOMAIN, &raw].concat()).to_bytes());
    Package::verify(&bundle)?;
    let digest = Address::of(&bundle);
    let _lock = journal.lock()?;
    if let Some((last, prior)) = journal.load::<(u64, Address)>("signed")? {
        ensure!(
            sequence > last || (sequence == last && digest == prior),
            "release sequence already used or superseded"
        );
    }
    // A failed output write may be retried with exactly the same inputs.
    journal.save("signed", &(sequence, digest))?;
    storage::atomic(&std::path::absolute(output)?, &bundle, false)?;
    Ok(json!({"sha256": digest.to_string(), "bytes": bundle.len(), "declaration": fields}))
}

fn placement(publisher: &Publisher<'_, Wallet>, approval: Option<&str>) -> Result<Value> {
    let network = publisher.network;
    let definition = definition(publisher.signer.id());
    let query = Lookup::new(
        publisher.signer.id(),
        Some(definition.collection.collection),
    )?;
    let current = network.private_lookup(publisher.signer, &query)?.body;
    ensure!(
        current.credential == publisher.signer.credential(),
        "publisher credential changed"
    );
    let assignment = current
        .assignment
        .context("unassigned application collection")?;
    let digest = Address::of(&serde_json::to_vec(&(
        "tn/application-placement/1",
        network.issuer,
        current.credential,
        &definition,
        &assignment,
    ))?);
    if let Some(approved) = approval {
        ensure!(
            approved == digest.to_string(),
            "review application placement again"
        );
        publisher.setup(&assignment)?;
    }
    Ok(json!({
        "approval": digest.to_string(),
        "network": network.issuer.id.to_string(),
        "subject": publisher.signer.id().to_string(),
        "ids": assignment.locator.ids.id.to_string(),
        "placement": assignment,
        "definition": definition,
        "disclosed": approval.is_some(),
    }))
}

fn options(args: &[String]) -> Result<(Encoding, Option<u64>, Option<u64>)> {
    let (mut encoding, mut latest, mut feed) = (None, None, None);
    for pair in args.chunks(2) {
        let [flag, arg] = pair else { bail!(USAGE) };
        match flag.as_str() {
            "--encoding" if encoding.is_none() => {
                encoding = Some(match arg.as_str() {
                    "identity" => Encoding::Identity,
                    "packbits" => Encoding::Packbits,
                    _ => bail!(USAGE),
                })
            }
            "--latest-after" if latest.is_none() => latest = Some(arg.parse()?),
            "--feed-after" if feed.is_none() => feed = Some(arg.parse()?),
            _ => bail!(USAGE),
        }
    }
    Ok((encoding.unwrap_or(Encoding::Identity), latest, feed))
}

pub fn run(args: &[String]) -> Result<Value> {
    let [cmd, home, rest @ ..] = args else {
        bail!(USAGE)
    };
    let home = Path::new(home);
    if cmd == "init" {
        ensure!((1..=2).contains(&rest.len()), USAGE);
        return init(home, &rest[0], rest.get(1));
    }
    let lock = private(home, true)?;
    lock.try_lock()?;
    let mut pin = Vec::new();
    private(&home.join("publisher.json"), false)?
        .take(65537)
        .read_to_end(&mut pin)?;
    ensure!(pin.len() <= 65536, "oversize attachment");
    let Attachment { subject, network } = serde_json::from_slice(&pin)?;
    let (owner, secret) = wallet(&home.join("wallet"))?;
    ensure!(owner.id() == subject, "different application identity");
    let journal = storage::Installation::open(&home.join("journal"))?.scope(
        network.issuer,
        subject,
        "tn/publisher/1",
    )?;
    let publisher = Publisher {
        network: &network,
        signer: &owner,
        journal: &journal,
    };
    match (cmd.as_str(), rest) {
        ("sign", _) => sign(
            network.issuer.id,
            owner.credential(),
            &secret,
            &journal,
            rest,
        ),
        ("enroll", []) => {
            local_operator::enroll(&network, &owner)?;
            Ok(json!({"enrolled": subject.to_string()}))
        }
        ("assign", []) => {
            local_operator::assign(&network, &owner, definition(subject).collection)?;
            placement(&publisher, None)
        }
        ("placement", []) => placement(&publisher, None),
        ("setup", [approval]) => placement(&publisher, Some(approval)),
        ("publish" | "resume" | "retain", args) => {
            let (input, args) = if cmd == "publish" {
                let (path, rest) = args.split_first().context(USAGE)?;
                (Some(path), rest)
            } else {
                (None, args)
            };
            let [sha256, supplier, through, flags @ ..] = args else {
                bail!(USAGE)
            };
            let digest: Address = sha256.parse()?;
            ensure!(digest.to_string() == *sha256, "noncanonical digest");
            ensure!(cmd != "retain" || flags.is_empty(), USAGE);
            let (encoding, latest_after, feed) = options(flags)?;
            let bundle = input
                .map(|path| release::read(Path::new(path)))
                .transpose()?;
            if let Some(bytes) = &bundle {
                ensure!(Address::of(bytes) == digest, "different application bundle");
            }
            let through = through.parse()?;
            let archive = network
                .locate(supplier.parse()?, profiles::ARCHIVE)?
                .credential;
            if cmd == "retain" {
                let receipts = publisher.retain_at(digest, archive, through)?;
                return Ok(
                    json!({"sha256":sha256, "archive":archive, "through":through, "receipts": receipts}),
                );
            }
            let options = Options {
                archive,
                through,
                encoding,
                latest: latest_after,
                feed,
            };
            let result = match bundle {
                Some(bytes) => publisher.publish(&bytes, &options)?,
                None => publisher.resume(digest, &options)?,
            };
            Ok(json!({
                "exact": result.exact_link(),
                "latest": result.latest_link(),
                "feed": result.feed.as_ref().map(|pin| address(network.issuer.id, latest(pin.item, publications::SCHEMA))),
                "published": result,
            }))
        }
        _ => bail!(USAGE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn owner_signs_exact_bytes_once_per_sequence() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("tn-sign-{}", Id::new()?));
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        let issuer = Wallet::new()?.credential();
        let authority = Authority::local(issuer, &dir.join("network"))?;
        let pin = dir.join("attachment");
        fs::write(&pin, serde_json::to_vec(&authority)?)?;
        let home = dir.join("publisher");
        let declaration = dir.join("declaration");
        let component = dir.join("editor");
        let output = dir.join("release");
        let copy = dir.join("copy");
        let draft = include_bytes!("../../../../applications/notes/declaration.json");
        let wasm = include_bytes!("../../../../applications/fixtures/notes.wasm");
        fs::write(&declaration, draft)?;
        fs::write(&component, wasm)?;
        let init = || {
            run(&[
                "init".into(),
                home.display().to_string(),
                pin.display().to_string(),
            ])
        };
        let id = init()?;
        assert!(init().is_err());
        let produce = |n: u64, path: &Path| {
            run(&[
                "sign".into(),
                home.display().to_string(),
                declaration.display().to_string(),
                component.display().to_string(),
                n.to_string(),
                path.display().to_string(),
            ])
        };
        assert!(produce(0, &output).is_err());
        let signature = produce(1, &output)?;
        let bytes = fs::read(&output)?;
        let release = Package::verify(&bytes)?;
        assert_eq!(release.component, wasm);
        assert_eq!(
            id["subject"],
            Id::from_bytes(release.declaration.subject).to_string()
        );
        assert_eq!(issuer.id, Id::from_bytes(release.declaration.network));
        assert_eq!(signature["sha256"], Address::of(&bytes).to_string());
        assert!(!signature.to_string().contains("seed"));
        assert!(produce(1, &output).is_err());
        let mut changed: Value = serde_json::from_slice(draft)?;
        changed["release"] = json!("1.0.1");
        fs::write(&declaration, serde_json::to_vec(&changed)?)?;
        assert!(produce(1, &copy).is_err());
        changed["length"] = json!(4);
        fs::write(&declaration, serde_json::to_vec(&changed)?)?;
        assert!(produce(2, &copy).is_err());
        fs::write(&declaration, draft)?;
        assert_eq!(signature, produce(1, &copy)?);
        assert_eq!(fs::read(copy)?, bytes);
        let wallet = home.join("wallet");
        fs::set_permissions(&wallet, fs::Permissions::from_mode(0o644))?;
        assert!(produce(2, &dir.join("second")).is_err());
        fs::set_permissions(&wallet, fs::Permissions::from_mode(0o600))?;
        let moved = home.join("other");
        fs::rename(&wallet, &moved)?;
        symlink(moved, wallet)?;
        assert!(produce(2, &dir.join("second")).is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn immutable_publication_is_the_default() -> Result<()> {
        assert_eq!(options(&[])?, (Encoding::Identity, None, None));
        let flags = |s: &str| options(&s.split_whitespace().map(str::to_owned).collect::<Vec<_>>());
        assert_eq!(
            flags("--latest-after 0 --feed-after 4 --encoding packbits")?,
            (Encoding::Packbits, Some(0), Some(4))
        );
        for invalid in [
            "--feed-after",
            "--latest-after 1 --latest-after 2",
            "--encoding other",
            "--unknown 0",
        ] {
            assert!(flags(invalid).is_err());
        }
        Ok(())
    }
}
