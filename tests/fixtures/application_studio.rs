//! Disposable application publisher for the acceptance network. Only the
//! fixture holds both the private operator homes and application signing key.
use crate::{
    archive_trade::start,
    block_market::provision_role,
    personal_network::Node,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Context, Result, ensure};
use ed25519_dalek::{Signer as _, SigningKey};
use local_storage::{Installation, Space};
use serde_json::json;
use service_host::directory_host::{Enrollment, enroll};
use std::time::SystemTime;
use tn_app::releases::{
    Encoding, address, latest,
    publish::{Options, Published, Publisher, definition},
};
use trust_network::{
    Address, Credential, Id, Wallet,
    publications::{self, Document, Entry, Form, Reference, Review},
    resolution::{ChangeProof, KeyChange, Lookup, Registration},
    resources::{Collection, Link},
};

pub(crate) struct Studio {
    pub owner: Wallet,
    pub archive: Credential,
    pub photographer: Wallet,
    pub through: u64,
    key: SigningKey,
    _node: Node,
}

fn signing_pair(id: Id) -> Result<(Wallet, SigningKey)> {
    let seed = crypto::random::<32>()?;
    let wallet = Wallet::from_json(&serde_json::to_vec(&json!({ "id": id, "seed": seed }))?)?;
    Ok((wallet, SigningKey::from_bytes(&seed)))
}

impl Studio {
    /// Start with no service registration or optional home for the application.
    /// Jo and Mira can read directly. Additional readers need their own IRS
    /// and IDS admissions and can be named here to use the same Archive.
    pub fn new(ops: &Operators, readers: &[Id]) -> Result<Self> {
        let (owner, key) = signing_pair(Id::new()?)?;
        let photographer = Wallet::new()?;
        let mut participants = Vec::new();
        let mut permissions = Vec::new();
        for signer in [&owner, &photographer] {
            participants.push(signer.sign(Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?);
            permissions.extend([
                (signer.id(), ops.network.id()),
                (signer.id(), ops.locator(FIRST).ids.id),
            ]);
        }
        enroll(
            &ops.root.join("network"),
            Enrollment {
                participants,
                permissions,
                identity: None,
            },
        )?;
        let supplier = Wallet::new()?;
        let mut buyers = vec![owner.id(), ops.mira.id(), ops.jo.id()];
        buyers.extend_from_slice(readers);
        provision_role(ops, "release-storage", "archive", &supplier, &buyers)?;
        let studio = Self {
            owner,
            archive: supplier.credential(),
            photographer,
            through: SystemTime::UNIX_EPOCH.elapsed()?.as_secs() + 3600,
            key,
            _node: start(ops, "release-storage", "archive", &[])?,
        };
        let collection = definition(studio.owner.id()).collection;
        ops.directory.assign(
            &ops.network,
            studio.owner.id(),
            collection.collection,
            0,
            ops.locator(FIRST),
        )?;
        let assignment = ops
            .authority
            .private_lookup(
                &studio.owner,
                &Lookup::new(studio.owner.id(), Some(collection.collection))?,
            )?
            .body
            .assignment
            .context("missing studio placement")?;
        studio
            .publisher(ops, &studio.journal(ops)?)
            .setup(&assignment)?;
        Ok(studio)
    }

    pub fn rotate(&mut self, ops: &Operators) -> Result<()> {
        let (next, key) = signing_pair(self.owner.id())?;
        let proposal = KeyChange {
            network: ops.network.id(),
            previous: self.owner.credential(),
            next: next.credential(),
            expected_revision: ops.authority.resolve(self.owner.id())?.credential_revision,
        };
        ops.directory.change(
            &ops.network,
            ChangeProof {
                approval: self.owner.sign(proposal.clone())?,
                possession: next.sign(proposal)?,
            },
        )?;
        self.owner = next;
        self.key = key;
        Ok(())
    }

    pub fn bundle(&self, ops: &Operators, sequence: u64) -> Result<Vec<u8>> {
        ensure!((1..=3).contains(&sequence), "unknown Notes fixture");
        let mut d: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../applications/fixtures/notes.json"))?;
        d["sequence"] = json!(sequence);
        d["release"] = json!(format!("1.0.{}", sequence - 1));
        // The third release adds collection listing to the editor.
        if sequence < 3 {
            d.as_object_mut().unwrap().remove("list_on_open");
            d["optional"]
                .as_array_mut()
                .unwrap()
                .retain(|f| f != "library");
            d["permissions"]["optional"]
                .as_array_mut()
                .unwrap()
                .retain(|request| request[0] != "list-items");
        }
        self.sign_bundle(
            ops,
            d,
            include_bytes!("../../applications/fixtures/notes.wasm"),
        )
    }

    pub fn manager(&self, ops: &Operators) -> Result<Vec<u8>> {
        self.sign_bundle(
            ops,
            serde_json::from_slice(include_bytes!(
                "../../applications/fixtures/applications.json"
            ))?,
            include_bytes!("../../applications/fixtures/applications.wasm"),
        )
    }

    fn sign_bundle(
        &self,
        ops: &Operators,
        mut d: serde_json::Value,
        wasm: &[u8],
    ) -> Result<Vec<u8>> {
        d["network"] = json!(ops.network.id());
        d["subject"] = json!(self.owner.id());
        d["publisher"] = json!(self.owner.credential().key);
        let raw = serde_json::to_vec(&d)?;
        let signature = self
            .key
            .sign(&[b"tn-application-v1\0".as_slice(), &raw].concat());
        Ok([
            signature.to_bytes().as_slice(),
            &(raw.len() as u32).to_le_bytes(),
            &raw,
            wasm,
        ]
        .concat())
    }

    pub fn journal(&self, ops: &Operators) -> Result<Space> {
        Installation::open(&ops.root.join("publisher"))?.scope(
            ops.network.credential(),
            self.owner.id(),
            "releases",
        )
    }

    pub fn publisher<'a>(
        &'a self,
        ops: &'a Operators,
        journal: &'a Space,
    ) -> Publisher<'a, Wallet> {
        Publisher {
            network: &ops.authority,
            signer: &self.owner,
            journal,
        }
    }

    pub fn options(&self, previous: u64) -> Options {
        Options {
            archive: self.archive,
            through: self.through,
            encoding: Encoding::Packbits,
            latest: Some(previous),
            feed: Some(previous),
        }
    }

    pub fn publish(&self, ops: &Operators, sequence: u64) -> Result<Published> {
        self.publisher(ops, &self.journal(ops)?)
            .publish(&self.bundle(ops, sequence)?, &self.options(sequence - 1))
    }

    pub fn feed_link(&self, ops: &Operators) -> String {
        let item = definition(self.owner.id())
            .collection
            .item(Address::of(b"feed"));
        address(ops.network.id(), latest(item, publications::SCHEMA))
    }

    pub fn review(&self, ops: &Operators, published: &Published, previous: u64) -> Result<String> {
        let curator = &self.photographer;
        let collection = Collection::named(curator.id(), "recommendations");
        let client = publications::Client {
            network: &ops.authority,
            signer: curator,
        };
        if previous == 0 {
            ops.define(
                curator,
                collection,
                vec![publications::SCHEMA.into()],
                FIRST,
            )?;
            let (_, approved) = client.placement(collection)?;
            client.disclose(collection, approved)?;
        }
        let item = collection.item(Address::of(b"photography"));
        let endorsement = Review {
            network: ops.network.id(),
            edition: published.release.clone(),
            text: "Notes kept my captions when I lost reception.".into(),
        }
        .sign(curator)?;
        let feed = Document {
            title: "The photographer's tools".into(),
            description: String::new(),
            form: Form::Feed,
            presentation: None,
            entries: vec![Entry {
                id: "notes".into(),
                title: Some("Notes".into()),
                summary: None,
                tags: vec![],
                date: None,
                attribution: None,
                references: vec![Reference {
                    name: "editor".into(),
                    address: published.exact_link(),
                    review: Some(endorsement),
                }],
            }],
        };
        let draft = feed.prepare(ops.network.id(), item, previous)?;
        let approved = draft.approval(ops.network.credential())?;
        let pin = client.submit(draft, approved, |_, _| Ok(()))?;
        client.release(pin, previous)?;
        Ok(address(
            ops.network.id(),
            Link::Address {
                item,
                schema: publications::SCHEMA.into(),
            },
        ))
    }
}
