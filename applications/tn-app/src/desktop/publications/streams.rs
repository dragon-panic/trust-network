//! A publisher can retain a large selection before making its key public.
//! Only the selection's own ciphertext travels to the selected Archive.
use super::*;
use app_runtime::publications::Decision;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trust_network::{
    archive, cas, data::Edition, public::Release, publications::Draft, resources::Content,
};

pub(in crate::desktop) struct Stream {
    pub(super) draft: Draft,
    pub(super) stock: Stock,
}

pub(super) struct Stock {
    share: cas::Share,
    objects: BTreeMap<Address, Vec<u8>>,
}

#[derive(Serialize, Deserialize)]
struct Inventory {
    share: cas::Share,
    blocks: Vec<archive::Block>,
}

impl Stock {
    pub(super) fn save(self, space: &Space, digest: Address) -> Result<()> {
        let mut blocks = Vec::new();
        for (hash, bytes) in self.objects {
            let block = archive::Block::of(&bytes)?;
            ensure!(hash == block.hash, "wrong block");
            space.save(&format!("block/{hash}"), &bytes)?;
            blocks.push(block);
        }
        space.save(
            &format!("stock/{digest}"),
            &Inventory {
                share: self.share,
                blocks,
            },
        )
    }
}

impl Stream {
    pub(super) fn preview(&self, a: &Access<'_>, rows: &mut Vec<String>) -> Result<()> {
        let record = &self.draft.record;
        let address = a.uri(Link::Address {
            item: record.item,
            schema: record.schema.clone(),
        });
        rows.push(format!(
            "Sign one Merkle edition at {address} r{} for the assigned IDS? The IDS may use Archive storage. Public retention and key release are separate.",
            record.revision
        ));
        rows.push(format!(
            "Root {} · proposed record {}",
            self.stock.share.root,
            self.draft.approval(a.issuer())?
        ));
        rows.push(
            std::str::from_utf8(self.draft.stream.as_ref().context("missing document")?)?.into(),
        );
        Ok(())
    }
}

pub(super) struct Inspected {
    decision: Decision,
    detail: String,
    stock: Option<Inventory>,
    release: Release,
    assignment: trust_network::resolution::Assignment,
}

pub(in crate::desktop) struct Preview {
    decision: Decision,
    detail: String,
    change: decisions::Change,
}

impl Preview {
    pub(super) fn show(&self, a: &Access<'_>, rows: &mut Vec<String>) -> Result<()> {
        self.change.show(a, rows);
        if let Some(share) = &self
            .change
            .release
            .as_ref()
            .context("missing release")?
            .material
        {
            rows.push(format!(
                "Storage confirmed. Publish the decryption key for root {}.",
                share.root
            ));
        }
        rows.push(self.detail.clone());
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Agreement {
    provider: Credential,
    id: Id,
    through: u64,
}

pub(in crate::desktop) struct Retention {
    publication: Preview,
    blocks: Vec<archive::Block>,
    terms: Agreement,
}

impl Retention {
    pub(super) fn preview(&self, rows: &mut Vec<String>) -> Result<()> {
        let bytes: u64 = self.blocks.iter().map(|b| u64::from(b.bytes)).sum();
        rows.push(format!(
            "Retain {} encrypted blocks ({bytes} bytes) for {} at Archive {} key {} for zero credits through {}? The supplier sees the layout. No public key release.",
            self.blocks.len(), self.publication.decision.address, self.terms.provider.id,
            Address::of(&self.terms.provider.key), self.terms.through));
        Ok(())
    }
}

impl Access<'_> {
    pub(super) fn supplier(&self) -> Option<Id> {
        self.work.files.as_ref()?.options.suppliers.first().copied()
    }

    pub(super) fn pack(&self, mut draft: Draft) -> Result<Reply> {
        let stock = self.build_stock(&mut draft)?;
        Ok(Reply::Confirm(Request::Stream(Box::new(Stream {
            draft,
            stock,
        }))))
    }

    pub(super) fn build_stock(&self, draft: &mut Draft) -> Result<Stock> {
        let item = draft.record.item;
        let previous = if draft.record.revision > 1 {
            let stored = self
                .client
                .network
                .open_collection(self.client.signer, item.collection)?
                .client()
                .inspect(item, Some(&draft.record.schema))?;
            ensure!(
                stored.record.body.revision == draft.record.revision - 1,
                "changed predecessor"
            );
            Some(stored.record.reference()?)
        } else {
            None
        };
        let Content::Data(payload) = draft.record.content else {
            anyhow::bail!("expected a selection stream")
        };
        let mut objects = BTreeMap::new();
        let bytes = draft.stream.as_deref().context("missing selection")?;
        let mode = if bytes.len() <= 65536 {
            cas::Mode::Small
        } else {
            cas::Mode::Large
        };
        let (share, _) = cas::merkle::pack(bytes, payload.length, mode, |hash, block| {
            objects.insert(hash, block.to_vec());
            Ok(())
        })?;
        draft.record.content = Content::MerkleV1 {
            payload,
            root: share.root,
            previous,
        };
        Ok(Stock { share, objects })
    }

    pub(super) fn block(&self, hash: Address) -> Result<Vec<u8>> {
        self.space
            .load(&format!("block/{hash}"))?
            .context("missing encrypted block")
    }

    pub(super) fn inspect_release(&self, decision: Decision) -> Result<Reply> {
        let pin = self.exact(&decision.address)?;
        let c = &self.client;
        let stored = c
            .network
            .open_collection(c.signer, pin.item.collection)?
            .client()
            .inspect(pin.item, Some(&pin.schema))?;
        let owner = stored.resolution.body.credential;
        pin.verify(&stored.record, owner)?;
        let mut stock = None;
        let mut fetch = || -> Result<Vec<u8>> {
            let inventory: Inventory = self
                .space
                .load(&format!("stock/{}", pin.digest))?
                .context("missing local release material")?;
            let mut edition = Edition::open(
                &pin,
                &stored.record,
                owner,
                &serde_json::to_vec(&inventory.share)?,
            )?;
            let mut bytes = vec![];
            edition.copy(|hash| self.block(hash), &mut bytes)?;
            stock = Some(inventory);
            Ok(bytes)
        };
        let detail = if pin.schema == sdk::SCHEMA {
            let (_, document) = Document::open(
                self.issuer().id,
                &Link::Revision(pin.clone()),
                owner,
                &stored.record,
                |_| fetch(),
            )?;
            format!(
                "All references become public. {}",
                serde_json::to_string(&document)?
            )
        } else {
            works::check_size(&stored.record)?;
            let bytes = match &stored.record.body.content {
                Content::Value(bytes) => bytes.clone(),
                _ => fetch()?,
            };
            works::describe(&pin.schema, &bytes)?
        };
        let release = Release {
            pin,
            material: stock.as_ref().map(|s| s.share.clone()),
        };
        let assignment = stored
            .resolution
            .body
            .assignment
            .context("missing assignment")?;
        self.discover(
            &[release.pin.item.collection],
            discovery::Next::Release(Box::new(Inspected {
                decision,
                detail,
                stock,
                release,
                assignment,
            })),
        )
    }

    pub(super) fn finish_inspection(&self, inspection: Inspected) -> Result<Reply> {
        let Inspected {
            decision,
            detail,
            stock,
            release,
            assignment,
        } = inspection;
        let c = &self.client;
        let change = self.publication(assignment, decision.expected, release)?;
        let publication = Preview {
            decision,
            detail,
            change,
        };
        let Some(stock) = stock else {
            return Ok(Reply::Confirm(Request::Release(Box::new(publication))));
        };
        let supplier = self.supplier().context("select an Archive")?;
        let provider = c.network.locate(supplier, profiles::ARCHIVE)?.credential;
        let prior: Option<Agreement> = self
            .space
            .load(&format!("agreement/{}/{supplier}", stock.share.root))?;
        let time = now()?;
        let terms = match prior {
            Some(a) if a.provider == provider && a.through > time => a,
            _ => Agreement {
                provider,
                id: Id::new()?,
                through: time + 31_536_000,
            },
        };
        Ok(Reply::Confirm(Request::Retain(Box::new(Retention {
            publication,
            blocks: stock.blocks,
            terms,
        }))))
    }

    pub(super) fn retain(&self, job: Retention) -> Result<Reply> {
        let Retention {
            publication,
            blocks,
            terms,
        } = job;
        let root = publication
            .change
            .release
            .as_ref()
            .context("missing release")?
            .material
            .as_ref()
            .context("missing root")?
            .root;
        ensure!(
            self.supplier() == Some(terms.provider.id) && now()? < terms.through,
            "changed terms"
        );
        self.space
            .save(&format!("agreement/{root}/{}", terms.provider.id), &terms)?;
        let mut buyer = archive::open(self.client.network, self.client.signer, terms.provider)?;
        let receipts = buyer.retain(terms.id, &blocks, terms.through, |hash| self.block(hash))?;
        self.space
            .save(&format!("storage/{}", terms.id), &receipts)?;
        Ok(Reply::Confirm(Request::Release(Box::new(publication))))
    }

    pub(super) fn release(&self, p: Preview) -> Result<Reply> {
        let sequence = self.decide(p.change)?;
        Ok(Reply::Text(format!("Public release sequence {sequence}")))
    }

    pub(super) fn public_bytes(&self, proof: &Proof) -> Result<Vec<u8>> {
        let pin = &proof
            .observation
            .body
            .release
            .as_ref()
            .context("no release")?
            .pin;
        let c = &self.client;
        let peer = c
            .network
            .locate(
                self.supplier().context("select an Archive")?,
                profiles::ARCHIVE,
            )?
            .credential;
        let trace = c.network.trace();
        let signer = c.signer.observed(trace);
        let mut supplier = archive::open(c.network, &signer, peer)?;
        let mut bytes = vec![];
        sdk::copy_public(
            self.issuer(),
            pin,
            proof,
            |hash| {
                let block = supplier.buy(hash)?;
                trace.delivery(peer.id, block.len());
                Ok(block)
            },
            &mut bytes,
        )?;
        Ok(bytes)
    }
}
