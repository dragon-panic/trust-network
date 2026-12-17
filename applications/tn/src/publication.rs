use crate::{
    catalog::Session,
    local::{Home, Pin, load, private_dir, save},
    private,
};
use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::PathBuf;
use trust_network::{
    Address, Id, Signer, profiles,
    public::{Evidence, History, Proof, Scope},
    publications::{self, Document, FOLLOW, Follow, Review, SCHEMA},
    resources::{Link, address::ResourceAddress},
};

#[derive(Subcommand)]
pub enum Action {
    /// Derive the one well-known publication address in this context.
    Home { subject: Option<Id> },
    /// Preview a complete selection. Supply the returned digest to sign and submit.
    Edit {
        address: String,
        file: PathBuf,
        #[arg(long)]
        expected: u64,
        #[arg(long)]
        approve: Option<Address>,
    },
    /// Preview the exact placement, then approve making its locator public.
    Disclose {
        address: String,
        #[arg(long)]
        approve: Option<Address>,
    },
    /// Release an exact inline publication. Use the current release sequence.
    Release {
        exact: String,
        #[arg(long)]
        expected: u64,
    },
    /// Suspend a release without deleting the item.
    Suspend {
        address: String,
        #[arg(long)]
        expected: u64,
    },
    /// Read a public selection directly or accept a bounded observation from a chosen Directory.
    Public {
        address: String,
        #[arg(long, requires = "max_age")]
        directory: Option<Id>,
        #[arg(long, requires = "directory")]
        max_age: Option<u64>,
    },
    /// Save a public proof and, for recordings, fetch blocks from a zero-price Archive.
    Save {
        exact: String,
        #[arg(long)]
        archive: Option<Id>,
    },
    /// Verify a saved copy locally, optionally extracting the payload to a new file.
    Offline {
        exact: String,
        #[arg(long)]
        extract: Option<PathBuf>,
    },
    /// Relay a verified release or withdrawal to a chosen Directory.
    Seed { address: String, directory: Id },
    /// Verify and read one publication without following any of its references.
    Open { address: String },
    /// Sign a note about the exact edition at this link.
    Review {
        exact: String,
        text: String,
        #[arg(long)]
        public: bool,
    },
    /// Save a stable source in a private collection without visiting it.
    Follow {
        name: String,
        address: String,
        #[arg(long)]
        label: Vec<String>,
        #[arg(long)]
        quiet: bool,
        #[arg(long, default_value_t = 0)]
        max_age: u64,
        #[arg(long)]
        offline: bool,
    },
    /// Check one source and commit its verified pin and seen IDs together.
    Refresh {
        name: String,
        item: Address,
        #[arg(long)]
        public: bool,
        #[arg(long, requires = "public")]
        directory: Option<Id>,
    },
}

pub fn run(home: &Home, ctx: Option<&Pin>, action: Action) -> Result<Value> {
    let (pin, _) = home.context(ctx)?;
    let network = pin.issuer.id;
    let session = || Session::open(home, Some(&pin));
    match action {
        Action::Home { subject } => Ok(json!(
            publications::home(network, subject.unwrap_or(pin.subject)).to_string()
        )),
        Action::Edit {
            address,
            file,
            expected,
            approve,
        } => {
            let item = if address == "home" {
                publications::home(network, pin.subject).link.item()
            } else if address.starts_with("ids:") {
                let Link::Address { item, schema } = publications::select(network, &address)?
                else {
                    anyhow::bail!("edit a stable publication address")
                };
                ensure!(schema == SCHEMA, "wrong publication schema");
                item
            } else {
                session()?.item(&address)?
            };
            ensure!(
                item.collection.subject == pin.subject,
                "owner signature required"
            );
            ensure!(
                file.metadata()?.len() <= publications::MAX_DOCUMENT as u64,
                "publication too large"
            );
            let document: Document = load(&file)?;
            let draft = document.prepare(network, item, expected)?;
            let uri = ResourceAddress {
                network: Some(network),
                link: Link::Address {
                    item,
                    schema: SCHEMA.into(),
                },
            }
            .to_string();
            let digest = Address::of(&serde_json::to_vec(&(pin.issuer, &draft.record))?);
            let Some(approved) = approve else {
                return Ok(
                    json!({"address":uri,"revision":draft.record.revision,"document":document,"stream":draft.stream.is_some(),"approve":digest.to_string()}),
                );
            };
            ensure!(approved == digest, "publication changed, preview again");
            let s = session()?;
            let mut route = s.network.open_collection(&s.signer, item.collection)?;
            let revision = route.revision();
            let mut client = route.client();
            client
                .describe(item.collection)?
                .context("undefined publication collection")?
                .check_record(&draft.record)?;
            let signed = s.signer.sign(draft.record)?;
            let accepted = match draft.stream {
                Some(bytes) => client.submit_data(revision, signed, bytes.as_slice())?,
                None => client.submit(revision, signed)?,
            };
            Ok(
                json!({"address":uri,"revision":accepted.revision,"exact":s.uri(Link::Revision(accepted))}),
            )
        }
        Action::Disclose { address, approve } => {
            let s = session()?;
            let collection = s.reference(&address)?.item().collection;
            ensure!(collection.subject == pin.subject, "wrong publication owner");
            let route = s.network.open_collection(&s.signer, collection)?;
            let assignment = route
                .resolution()
                .body
                .assignment
                .clone()
                .context("missing placement")?;
            let digest = Address::of(&serde_json::to_vec(&(pin.issuer, collection, &assignment))?);
            let Some(approved) = approve else {
                return Ok(
                    json!({"subject":pin.subject.to_string(),"placement":assignment,"approve":digest.to_string()}),
                );
            };
            ensure!(digest == approved, "placement changed, preview again");
            s.network.disclose_placement(&s.signer, assignment)?;
            Ok(json!({"disclosed":address}))
        }
        Action::Release { exact, expected } => {
            let s = session()?;
            let Link::Revision(edition) = s.reference(&exact)? else {
                anyhow::bail!("release an exact publication")
            };
            ensure!(edition.schema == SCHEMA, "expected publication");
            let link = Link::Address {
                item: edition.item,
                schema: SCHEMA.into(),
            };
            let stored = s.read(&exact, Some(SCHEMA))?;
            Document::open(
                network,
                &Link::Revision(edition.clone()),
                stored.resolution.body.credential,
                &stored.record,
                |_| anyhow::bail!("release streams with root-bound material through the SDK"),
            )?;
            let release = trust_network::public::Release {
                pin: edition,
                material: None,
            };
            let proof = s
                .network
                .change_release(&s.signer, &link, expected, Some(release))?;
            Ok(json!({"address":s.uri(link),"sequence":proof.observation.body.sequence}))
        }
        Action::Suspend { address, expected } => {
            let s = session()?;
            let link = s.reference(&address)?;
            let proof = s.network.change_release(&s.signer, &link, expected, None)?;
            Ok(json!({"withdrawn":true,"sequence":proof.observation.body.sequence}))
        }
        Action::Save { exact, archive } => {
            let s = session()?;
            let target = publications::select(network, &exact)?;
            let Link::Revision(edition) = &target else {
                anyhow::bail!("save an exact edition")
            };
            let proof = public_read(&s, &target, None, 0)?;
            let dir = s.dir.join("copies").join(edition.digest.to_string());
            private_dir(&dir)?;
            let mut supplier = if let Some(id) = archive {
                let provider = s.network.locate(id, profiles::ARCHIVE)?.credential;
                Some(trust_network::archive::open(
                    &s.network, &s.signer, provider,
                )?)
            } else {
                None
            };
            copy_public(
                pin.issuer,
                edition,
                &proof,
                |hash| {
                    let bytes = supplier
                        .as_mut()
                        .context("select an Archive with --archive")?
                        .buy(hash)?;
                    save(&dir.join(hash.to_string()), &bytes, true)?;
                    Ok(bytes)
                },
                std::io::sink(),
            )?;
            save(&dir.join("proof"), &proof, true)?;
            Ok(json!({"saved":exact}))
        }
        Action::Offline { exact, extract } => {
            use std::os::unix::fs::OpenOptionsExt;
            let Link::Revision(edition) = publications::select(network, &exact)? else {
                anyhow::bail!("open an exact saved edition")
            };
            let dir = pin
                .directory(home)?
                .join("copies")
                .join(edition.digest.to_string());
            let proof: Proof = load(&dir.join("proof")).context("missing saved proof")?;
            let read =
                |hash: Address| load(&dir.join(hash.to_string())).context("missing saved content");
            copy_public(pin.issuer, &edition, &proof, read, std::io::sink())?;
            if let Some(path) = extract {
                let file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(path)?;
                copy_public(pin.issuer, &edition, &proof, read, file)?;
            }
            Ok(json!({"verified":exact}))
        }
        Action::Seed { address, directory } => {
            let s = session()?;
            let target = s.reference(&address)?;
            let outbox = s.dir.join("pending-seeds");
            private_dir(&outbox)?;
            let key = Address::of(&serde_json::to_vec(&(
                pin.issuer,
                directory,
                target.item(),
                target.schema(),
            ))?)
            .to_string();
            let _lock = lock_file(&outbox.join(format!("{key}.lock")))?;
            let path = outbox.join(key);
            let current = public_read(&s, &target, None, 0)?;
            let sequence = current.observation.body.sequence;
            let proof = if path.try_exists()? {
                pending(load(&path)?, current, pin.issuer, &target, now()?)?
            } else {
                current
            };
            save(&path, &proof, true)?;
            let peer = s.network.locate(directory, profiles::DIRECTORY)?.credential;
            let hash = s
                .network
                .directory(&s.signer, peer)?
                .seed(Evidence::Edition(Box::new(proof)))?;
            std::fs::remove_file(path)?;
            std::fs::File::open(outbox)?.sync_all()?;
            Ok(
                json!({"directory":directory.to_string(),"sequence":sequence,"bundle":hash.to_string()}),
            )
        }
        Action::Public {
            address,
            directory,
            max_age,
        } => {
            let s = session()?;
            let target = s.reference(&address)?;
            ensure!(target.schema() == SCHEMA, "expected publication");
            let proof = public_read(&s, &target, directory, max_age.unwrap_or(0))?;
            let observation = &proof.observation.body;
            let Some(stored) = proof.accepted else {
                return Ok(
                    json!({"withdrawn":true,"sequence":observation.sequence,"observed":observation.observed}),
                );
            };
            let (edition, document) = Document::open(
                network,
                &target,
                stored.resolution.body.credential,
                &stored.record,
                |_| anyhow::bail!("use the SDK with an approved Archive"),
            )?;
            Ok(
                json!({"sequence":observation.sequence,"observed":observation.observed,"exact":s.uri(Link::Revision(edition)),"document":document}),
            )
        }
        Action::Review {
            exact,
            text,
            public,
        } => {
            let s = session()?;
            let Link::Revision(edition) = s.reference(&exact)? else {
                anyhow::bail!("review needs an exact link")
            };
            if public {
                public_read(&s, &Link::Revision(edition.clone()), None, 0)?;
            } else {
                s.read(&exact, None)?;
            }
            let review = Review {
                network,
                edition,
                text,
            }
            .sign(&s.signer)?;
            Ok(json!({"review":review}))
        }
        Action::Open { address } => {
            let s = session()?;
            let target = s.reference(&address)?;
            ensure!(target.schema() == SCHEMA, "expected publication");
            let item = target.item();
            let mut route = s.network.open_collection(&s.signer, item.collection)?;
            let mut client = route.client();
            let mut reader = client.open_item(item, SCHEMA)?;
            let stored = reader.metadata().clone();
            let (edition, document) = Document::open(
                network,
                &target,
                stored.resolution.body.credential,
                &stored.record,
                |_| {
                    let mut bytes = vec![];
                    reader.copy(&(), &mut bytes)?;
                    Ok(bytes)
                },
            )?;
            Ok(
                json!({"publisher":item.collection.subject.to_string(),"exact":s.uri(Link::Revision(edition)),"document":document}),
            )
        }
        Action::Follow {
            name,
            address,
            label,
            quiet,
            max_age,
            offline,
        } => {
            let mut follow = Follow::new(network, &address)?;
            follow.labels = label;
            follow.notify = !quiet;
            follow.max_age_seconds = max_age;
            private::run(
                home,
                Some(&pin),
                private::Action::Deposit {
                    name,
                    update: None,
                    schema: FOLLOW.into(),
                    value: serde_json::to_vec(&follow)?,
                    offline,
                },
            )
        }
        Action::Refresh {
            name,
            item,
            public,
            directory,
        } => {
            let state = private::run(
                home,
                Some(&pin),
                private::Action::Get {
                    name: name.clone(),
                    item,
                    schema: FOLLOW.into(),
                    offline: false,
                },
            )?;
            let mut follow: Follow = serde_json::from_str(
                state["value"]
                    .as_str()
                    .context("expected a private follow")?,
            )?;
            ensure!(follow.network == network, "select the followed network");
            let expected = state["revision"]
                .as_u64()
                .context("missing follow revision")?;
            let s = session()?;
            let prior = follow.clone();
            let mut status = json!({"changed":false,"new_entries":[]});
            let changed = if public {
                let target = Link::Address {
                    item: follow.source,
                    schema: SCHEMA.into(),
                };
                let proof = public_read(&s, &target, directory, follow.max_age_seconds)?;
                let observation = &proof.observation.body;
                status["observed"] = json!(observation.observed);
                status["withdrawn"] = json!(observation.release.is_none());
                let age = if directory.is_some() {
                    follow.max_age_seconds
                } else {
                    trust_network::public::WINDOW
                };
                follow.refresh_public(pin.issuer, &proof, now()?, age, |_| {
                    anyhow::bail!("use the SDK with an approved Archive")
                })?
            } else {
                let mut route = s
                    .network
                    .open_collection(&s.signer, follow.source.collection)?;
                let mut client = route.client();
                let mut reader = client.open_item(follow.source, SCHEMA)?;
                let stored = reader.metadata().clone();
                follow.refresh(
                    network,
                    stored.resolution.body.credential,
                    &stored.record,
                    |_| {
                        let mut bytes = vec![];
                        reader.copy(&(), &mut bytes)?;
                        Ok(bytes)
                    },
                )?
            };
            if prior != follow {
                private::run(
                    home,
                    Some(&pin),
                    private::Action::Deposit {
                        name,
                        update: Some((item, expected)),
                        schema: FOLLOW.into(),
                        value: serde_json::to_vec(&follow)?,
                        offline: false,
                    },
                )?;
            }
            if let Some(selection) = changed {
                status["changed"] = json!(true);
                status["new_entries"] = json!(selection.new_entries);
                status["document"] = json!(selection.document);
                status["exact"] = json!(s.uri(Link::Revision(selection.pin)));
            }
            Ok(status)
        }
    }
}

/// Keep rollback state outside the replaceable Directory and its cursors.
/// Merge under a local lock so concurrent commands cannot undo a withdrawal.
fn public_read(s: &Session, target: &Link, directory: Option<Id>, max_age: u64) -> Result<Proof> {
    let scope = Scope::Edition(target.item(), target.schema().to_owned());
    let evidence = if let Some(id) = directory {
        let peer = s.network.locate(id, profiles::DIRECTORY)?.credential;
        s.network.directory(&s.signer, peer)?.discover(
            scope.clone(),
            max_age,
            &mut History::default(),
        )?
    } else {
        Evidence::Edition(Box::new(s.network.public_copy(&s.signer, target)?))
    };
    private_dir(&s.dir)?;
    let _lock = lock_file(&s.dir.join(".public.lock"))?;
    let path = s.dir.join("public-history");
    let mut history: History = if path.try_exists()? {
        load(&path)?
    } else {
        History::default()
    };
    let now = now()?;
    history.accept(
        s.network.issuer,
        &scope,
        &evidence,
        now,
        if directory.is_some() {
            max_age
        } else {
            trust_network::public::WINDOW
        },
    )?;
    save(&path, &history, true)?;
    let Evidence::Edition(proof) = evidence else {
        anyhow::bail!("expected public edition")
    };
    Ok(*proof)
}

fn lock_file(path: &std::path::Path) -> Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    lock.lock()?;
    Ok(lock)
}

fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

// Reuse the original signed bundle after a lost acknowledgment. A newer
// decision, rotation, move or expired observation needs a fresh bundle.
fn pending(
    old: Proof,
    current: Proof,
    issuer: trust_network::Credential,
    target: &Link,
    now: u64,
) -> Result<Proof> {
    use trust_network::public::{Reliance, WINDOW};
    let prior = &old.observation.body;
    let latest = &current.observation.body;
    if old.route.body.revision == current.route.body.revision
        && old.route.body.credential == current.route.body.credential
        && old.route.body.assignment == current.route.body.assignment
        && prior.sequence == latest.sequence
        && prior.release == latest.release
        && old
            .verify(
                issuer,
                target,
                Reliance::Cached {
                    now,
                    max_age: WINDOW,
                },
            )
            .is_ok()
    {
        return Ok(old);
    }
    Ok(current)
}

fn copy_public(
    network: trust_network::Credential,
    pin: &trust_network::resources::Exact,
    proof: &Proof,
    fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut sink: impl std::io::Write,
) -> Result<()> {
    use trust_network::{
        public::{Reliance, edition},
        resources::Content,
    };
    proof.verify(network, &Link::Revision(pin.clone()), Reliance::Historical)?;
    match &proof
        .accepted
        .as_ref()
        .context("missing public release")?
        .record
        .body
        .content
    {
        Content::MerkleV1 { .. } => {
            edition(network, pin, proof)?.copy(fetch, sink)?;
        }
        Content::Document { value, .. } | Content::Value(value) => sink.write_all(value)?,
        _ => anyhow::bail!("unsupported public copy"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::Wallet;

    #[test]
    fn retry_the_identical_seed_until_expiry_or_a_new_decision() -> Result<()> {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../interop/publications.json"))?;
        let prior: Proof = serde_json::from_value(fixture["proof"].clone())?;
        let network = prior.route.issuer;
        let target = publications::select(network.id, fixture["home"].as_str().unwrap())?;
        let key = |id: Id, seed: u8| {
            Wallet::from_json(&serde_json::to_vec(&json!({"id":id,"seed":vec![seed;32]}))?)
        };
        let irs = key(network.id, 5)?;
        let ids = key(prior.observation.issuer.id, 6)?;
        let mut next = prior.clone();
        let mut route = next.route.body;
        route.observed += 10;
        route.expires += 10;
        route.challenge = Id::new()?;
        let mut decision = next.observation.body;
        decision.observed += 10;
        decision.expires += 10;
        decision.challenge = route.challenge;
        next.route = irs.sign(route)?;
        next.observation = ids.sign(decision.clone())?;
        let retry =
            |current: &Proof, t| pending(prior.clone(), current.clone(), network, &target, t);
        assert_eq!(retry(&next, 1020)?, prior);
        assert_eq!(retry(&next, 1300)?, next);
        decision.release = None;
        decision.sequence += 1;
        next.observation = ids.sign(decision)?;
        next.accepted = None;
        assert_eq!(retry(&next, 1020)?, next);
        Ok(())
    }
}
