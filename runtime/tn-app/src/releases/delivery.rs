//! The publisher's IDS release is an inline document. Only a second, exact
//! record identifies the encrypted stream. Opening the former buys no blocks.
use super::*;
use crate::lineage::Lineage;
use trust_network::{
    Authority, Signer, archive, profiles,
    public::{self, Proof, Reliance},
    resolution::KeyHistory,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub envelope: Envelope,
    pub history: Signed<KeyHistory>,
}

impl Listing {
    pub fn record(&self, item: Item, revision: u64, delivery: Exact) -> Result<Record> {
        ensure!(
            delivery.schema == BUNDLE && delivery.revision > 0,
            "invalid delivery address"
        );
        let declaration = self.envelope.inspect()?;
        ensure!(
            Application::of(&declaration).network == self.history.issuer.id,
            "different signing network"
        );
        KeyHistory::verify(
            &self.history,
            self.history.issuer,
            Envelope::signer(&declaration),
        )?;
        let value = serde_json::to_vec(self)?;
        ensure!(
            revision > 0 && value.len() <= trust_network::resources::MAX_VALUE_BYTES,
            "invalid release record"
        );
        Ok(Record {
            item,
            schema: SCHEMA.into(),
            revision,
            content: Content::Document {
                definition: None,
                links: vec![Relation {
                    name: "bundle".into(),
                    target: Link::Revision(delivery),
                }],
                value,
            },
        })
    }

    fn open(record: &Record) -> Result<(Self, Exact)> {
        let Content::Document {
            definition: None,
            links,
            value,
        } = &record.content
        else {
            anyhow::bail!("expected a release document")
        };
        let [
            Relation {
                name,
                target: Link::Revision(delivery),
            },
        ] = links.as_slice()
        else {
            anyhow::bail!("expected one exact bundle")
        };
        ensure!(
            name == "bundle" && delivery.schema == BUNDLE && record.schema == SCHEMA,
            "wrong release link"
        );
        Ok((serde_json::from_slice(value)?, delivery.clone()))
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub network: Credential,
    pub pin: Exact,
    pub release: Proof,
    pub lineage: Lineage,
}

/// Re-derive executable facts from authenticated bytes after every restart.
pub struct Candidate {
    pub evidence: Evidence,
    pub declaration: Declaration,
    pub envelope: Envelope,
    pub delivery: Exact,
}

impl Evidence {
    pub fn inspect(&self, network: Credential) -> Result<Candidate> {
        ensure!(
            network == self.network && self.pin.schema == SCHEMA,
            "wrong application network"
        );
        self.release.verify(
            network,
            &Link::Revision(self.pin.clone()),
            Reliance::Historical,
        )?;
        let stored = self
            .release
            .accepted
            .as_ref()
            .context("release suspended")?;
        let (listing, delivery) = Listing::open(&stored.record.body)?;
        let declaration = listing.envelope.inspect()?;
        ensure!(
            Application::of(&declaration).network == network.id
                && listing.history == self.lineage.history,
            "substituted recognition"
        );
        self.lineage
            .verify(network, Envelope::signer(&declaration))?;
        if let Some(proof) = &self.lineage.accepted {
            let origin = proof
                .accepted
                .as_ref()
                .context("missing original release")?;
            let (original, _) = Listing::open(&origin.record.body)?;
            ensure!(
                original.envelope.bundle == listing.envelope.bundle
                    && original.envelope.declaration == listing.envelope.declaration
                    && original.envelope.signature == listing.envelope.signature,
                "unrelated historical acceptance"
            );
        }
        Ok(Candidate {
            evidence: self.clone(),
            declaration,
            envelope: listing.envelope,
            delivery,
        })
    }
}

impl Candidate {
    pub fn resolve(network: &Authority, reader: &impl Signer, target: &Target) -> Result<Self> {
        ensure!(
            target.link.schema() == SCHEMA,
            "expected application release"
        );
        let release = network.public_copy(reader, &target.link)?;
        let pin = release
            .observation
            .body
            .release
            .as_ref()
            .context("release suspended")?
            .pin
            .clone();
        let stored = release.accepted.as_ref().context("missing release")?;
        let (listing, _) = Listing::open(&stored.record.body)?;
        let d = listing.envelope.inspect()?;
        ensure!(
            Application::of(&d).network == network.issuer.id
                && target
                    .digest
                    .is_none_or(|h| listing.envelope.bundle.sha256 == h),
            "different application network or digest"
        );
        let signer = Envelope::signer(&d);
        let lineage = if stored.record.issuer == signer {
            Lineage::observe_accepted(network, &listing.history, signer, &release)?
        } else {
            Lineage::observe(network, &listing.history, signer)?
        };
        Evidence {
            network: network.issuer,
            pin,
            release,
            lineage,
        }
        .inspect(network.issuer)
    }

    pub fn application(&self) -> Application {
        Application::of(&self.declaration)
    }

    pub fn exact(&self) -> String {
        address(
            self.evidence.network.id,
            Link::Revision(self.evidence.pin.clone()),
        )
    }

    pub fn fetch(
        &self,
        network: &Authority,
        reader: &impl Signer,
        supplier: Credential,
        cache: &impl archive::Cache,
    ) -> Result<(Vec<u8>, Proof)> {
        ensure!(network.issuer == self.evidence.network, "wrong attachment");
        let proof = network.public_copy(reader, &Link::Revision(self.delivery.clone()))?;
        let mut edition = self.reader(&proof)?;
        ensure!(
            network.locate(supplier.id, profiles::ARCHIVE)?.credential == supplier,
            "supplier changed"
        );
        let mut source = archive::open(network, reader, supplier)?;
        let mut wire = Vec::new();
        let mut remaining = 4096;
        edition.copy(
            |hash| {
                ensure!(remaining > 0, "delivery graph too large");
                remaining -= 1;
                if let Some(bytes) = cache.get(hash)? {
                    return Ok(bytes);
                }
                let bytes = source.buy(hash)?;
                cache.put(hash, &bytes)?;
                Ok(bytes)
            },
            &mut wire,
        )?;
        ensure!(edition.verified(), "incomplete application delivery");
        Ok((self.envelope.decode(&wire)?, proof))
    }

    pub fn reader(&self, proof: &Proof) -> Result<trust_network::data::Edition> {
        let reader = public::edition(self.evidence.network, &self.delivery, proof)?;
        ensure!(
            (1..=encoding::MAX_WIRE as u64).contains(&reader.payload().length),
            "invalid delivery size"
        );
        Ok(reader)
    }
}
