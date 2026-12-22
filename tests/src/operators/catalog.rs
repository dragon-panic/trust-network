//! An operator pins a publisher when listing. The buyer pins the edition
//! reference from a film link and verifies the two original signatures.
use super::*;
use {
    crate::media::{self, indexed, membership},
    circuit::Pattern,
    crypto::Address,
};

#[derive(Serialize, Deserialize)]
pub struct Listing {
    pub edition: Signed<indexed::Edition>,
    pub offer: Signed<membership::Offer>,
}
#[derive(Serialize, Deserialize)]
enum Query {
    IndexedEditionV1(Address),
}
impl Listing {
    fn validate(&self, publisher: Credential) -> Result<Address> {
        self.edition.verify(publisher)?;
        self.edition.body.validate()?;
        self.offer.verify(publisher)?;
        let edition = self.edition.reference()?;
        ensure!(
            self.offer.body.edition == edition
                && self.offer.body.root == self.edition.body.root
                && self.offer.body.logical_bytes == self.edition.body.logical_bytes,
            "offer covers another edition"
        );
        Ok(edition)
    }
    pub fn list(&self, lab: &Network, publisher: Credential) -> Result<Address> {
        lab.wallet("catalog")?;
        ensure!(
            lab.resolve(publisher.id)?.credential == publisher,
            "publisher differs from network"
        );
        let edition = self.validate(publisher)?;
        let dir = lab.providers.join("listings");
        std::fs::create_dir_all(&dir)?;
        media::save(&dir.join(edition.to_string()), self)?;
        Ok(edition)
    }
    pub fn open(
        lab: &Network,
        viewer: &Wallet,
        catalog: Credential,
        reference: Address,
    ) -> Result<Self> {
        let listing: Self = lab
            .channel(viewer, catalog, "fixture/catalog/1")?
            .call(Pattern::Query, &Query::IndexedEditionV1(reference))?;
        ensure!(
            listing.validate(listing.edition.issuer)? == reference,
            "different edition from catalog"
        );
        Ok(listing)
    }
}
pub(super) fn serve(lab: &Network, stream: Stream) -> Result<()> {
    let (input, output) = stream.split();
    service_host::endpoint::serve(
        lab,
        input,
        output,
        &[("catalog", "fixture/catalog/1")],
        |_, service, caller, Query::IndexedEditionV1(reference)| {
            caller.for_service(service.credential(), Pattern::Query)?;
            load::<Listing>(&lab.providers.join("listings").join(reference.to_string()))
                .context("unknown indexed edition")
        },
    )
}
