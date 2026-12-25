//! Public application records. Reading a listing or a signed declaration
//! requires no Archive order, executable approval or active desktop.
mod delivery;
mod encoding;
pub mod feeds;
pub mod publish;
pub use delivery::{Candidate, Evidence, Listing};
pub use encoding::Encoding;

use anyhow::{Context, Result, ensure};
use app_runtime::admission::{Declaration, MAX_PACKAGE, Package};
use serde::{Deserialize, Serialize};
use trust_network::{
    Address, Credential, Id, Signed, publications,
    resources::{
        Collection, Content, Exact, Item, Link, Payload, Record, Relation, address::ResourceAddress,
    },
};

pub const SCHEMA: &str = "tn/application-release/1";
pub const BUNDLE: &str = "tn/application-bundle/1";
pub const DESCRIPTOR: &str = "tn/application/1";
pub const COLLECTION: &str = "tn-applications";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
pub struct Application {
    pub network: Id,
    pub subject: Id,
}

pub fn address(network: Id, link: Link) -> String {
    ResourceAddress {
        network: Some(network),
        link,
    }
    .to_string()
}

pub fn latest(item: Item, schema: &str) -> Link {
    Link::Address {
        item,
        schema: schema.into(),
    }
}

impl Application {
    pub fn of(d: &Declaration) -> Self {
        Self {
            network: Id::from_bytes(d.network),
            subject: Id::from_bytes(d.subject),
        }
    }

    pub fn descriptor(self) -> Link {
        latest(
            Collection::named(self.subject, COLLECTION).item(Address::of(b"descriptor")),
            DESCRIPTOR,
        )
    }

    pub fn describe(self, feed: Item, revision: u64) -> Result<Record> {
        ensure!(
            feed.collection.subject == self.subject && revision > 0,
            "foreign feed or invalid revision"
        );
        Ok(Record {
            item: self.descriptor().item(),
            revision,
            schema: DESCRIPTOR.into(),
            content: Content::Document {
                definition: None,
                links: vec![Relation {
                    name: "releases".into(),
                    target: latest(feed, publications::SCHEMA),
                }],
                value: serde_json::to_vec(&self)?,
            },
        })
    }

    pub fn feed(self, issuer: Credential, descriptor: &Signed<Record>) -> Result<Link> {
        Record::verify(descriptor, issuer, self.descriptor().item(), DESCRIPTOR)?;
        let Content::Document { links, .. } = &descriptor.body.content else {
            anyhow::bail!("missing application feed")
        };
        let [relation] = links.as_slice() else {
            anyhow::bail!("ambiguous application feed")
        };
        ensure!(
            descriptor.body == self.describe(relation.target.item(), descriptor.body.revision)?,
            "invalid descriptor"
        );
        Ok(relation.target.clone())
    }
}

/// The signer covers the original declaration bytes, including whitespace.
/// A distributor can't rewrite names, order or requested access.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub signature: Vec<u8>,
    pub declaration: Vec<u8>,
    pub bundle: Payload,
    pub encoding: Encoding,
}

impl Envelope {
    pub fn new(bytes: &[u8], encoding: Encoding) -> Result<Self> {
        let package = Package::parse(bytes)?;
        let envelope = Self {
            signature: package.signature.to_vec(),
            declaration: package.raw.to_vec(),
            bundle: Payload::of(bytes),
            encoding,
        };
        envelope.inspect()?;
        Ok(envelope)
    }

    pub fn inspect(&self) -> Result<Declaration> {
        let declaration = Declaration::verify(&self.declaration, &self.signature)?;
        ensure!(
            self.bundle.length == (68 + self.declaration.len() + declaration.length) as u64
                && self.bundle.length <= MAX_PACKAGE as u64,
            "wrong signed bundle size"
        );
        Ok(declaration)
    }

    pub fn verify(&self, bytes: &[u8]) -> Result<Declaration> {
        ensure!(
            bytes.len() <= MAX_PACKAGE && Payload::of(bytes) == self.bundle,
            "wrong signed bundle"
        );
        let package = Package::parse(bytes)?;
        ensure!(
            package.raw == self.declaration && package.signature.as_slice() == self.signature,
            "declaration changed after inspection"
        );
        self.inspect()
    }

    pub fn decode(&self, wire: &[u8]) -> Result<Vec<u8>> {
        self.inspect()?;
        let bytes = self.encoding.decode(wire, self.bundle.length as usize)?;
        self.verify(&bytes)?;
        Ok(bytes)
    }

    pub fn signer(d: &Declaration) -> Credential {
        Credential {
            id: Id::from_bytes(d.subject),
            key: d.publisher,
        }
    }
}

/// Content addresses require a separately chosen exact IDS reference for
/// online recognition. No implicit reverse lookup or feed subscription.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub link: Link,
    pub digest: Option<Address>,
}

impl Target {
    pub fn parse(network: Id, uri: &str, evidence: Option<&str>) -> Result<Self> {
        let (uri, digest) = if let Some(hash) = uri.strip_prefix("sha256:") {
            let hash: Address = hash.parse()?;
            ensure!(uri == format!("sha256:{hash}"), "noncanonical digest");
            (
                evidence.context("supply an exact IDS release address")?,
                Some(hash),
            )
        } else {
            ensure!(evidence.is_none(), "unexpected release address");
            (uri, None)
        };
        let address: ResourceAddress = uri.parse()?;
        ensure!(
            address.network == Some(network) && address.link.schema() == SCHEMA,
            "expected a release on the selected network"
        );
        ensure!(
            digest.is_none() || matches!(address.link, Link::Revision(_)),
            "exact release required"
        );
        Ok(Self {
            link: address.link,
            digest,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::Wallet;

    const NOTES: &[u8] = include_bytes!("../../../applications/fixtures/notes.tnapp");

    #[test]
    fn detached_inspection_cannot_be_substituted() -> Result<()> {
        let mut envelope = Envelope::new(NOTES, Encoding::Identity)?;
        let d = envelope.inspect()?;
        assert_eq!(d.app, "Notes");
        assert_eq!(d.sequence, 2);
        assert_eq!(d, envelope.verify(NOTES)?);
        let other = include_bytes!("../../../applications/fixtures/notes-readonly.tnapp");
        assert_eq!(d.sha256, Package::parse(other)?.declaration.sha256);
        envelope.bundle = Payload::of(other);
        assert!(envelope.verify(other).is_err());
        envelope.signature[0] ^= 1;
        assert!(envelope.inspect().is_err());
        Ok(())
    }

    #[test]
    fn descriptor_and_content_links_bind_their_owners() -> Result<()> {
        let owner = Wallet::new()?;
        let app = Application {
            network: Id::new()?,
            subject: owner.id(),
        };
        let home = publications::home(app.network, app.subject);
        let feed = Collection::named(app.subject, "issues").item(Address::of(b"releases"));
        let record = owner.sign(app.describe(feed, 1)?)?;
        assert_ne!(app.descriptor().item(), home.link.item());
        assert_eq!(app.feed(owner.credential(), &record)?.item(), feed);
        let mut wrong = app;
        wrong.network = Id::new()?;
        assert!(wrong.feed(owner.credential(), &record).is_err());
        wrong.subject = Id::new()?;
        assert!(wrong.describe(feed, 1).is_err());
        let pin = Exact {
            item: feed,
            schema: SCHEMA.into(),
            revision: 1,
            digest: Address::of(b"record"),
        };
        let exact = address(app.network, Link::Revision(pin));
        let stable = address(app.network, latest(feed, SCHEMA));
        let hash = format!("sha256:{}", Address::of(NOTES));
        assert!(Target::parse(app.network, &hash, None).is_err());
        assert!(Target::parse(app.network, &hash, Some(&stable)).is_err());
        assert!(Target::parse(wrong.network, &hash, Some(&exact)).is_err());
        assert_eq!(
            Target::parse(app.network, &hash, Some(&exact))?.digest,
            Some(Address::of(NOTES))
        );
        Ok(())
    }
}
