//! Delivery adapters for authenticated indexed cuts.
pub mod network;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Signed, Wallet};
use std::{io::Write, path::Path};
pub use webm::indexed::*;
use webm::progress;

struct Metered<'a, 'b>(&'a swarm::download::Download<'b>);
impl Source for Metered<'_, '_> {
    fn prepare(&self, addresses: &[Address]) -> Result<()> {
        self.0.prepare(addresses)
    }
    fn fetch(&self, address: Address) -> Result<Vec<u8>> {
        self.0.fetch(address)
    }
}

/// A household screening uses the same spending journal and membership
/// checks for a pipe, a file and an installed presentation session.
pub struct Paid<'a> {
    pub lab: &'a service_host::Network,
    pub viewer: &'a Wallet,
    pub pass: &'a super::membership::Pass,
    pub edition: &'a Signed<Edition>,
    pub suppliers: &'a Path,
    pub session: &'a Path,
    pub cap: u64,
    pub replace_order: Option<Address>,
    pub clearing_peer: Vec<std::ffi::OsString>,
    pub approved: Option<swarm::service::Approved<'a>>,
}
impl Paid<'_> {
    pub fn play(
        self,
        selection: &Selection,
        output: impl Write,
    ) -> Result<(Playback, swarm::download::Metrics)> {
        use payment::budget::Limit;
        let Self {
            lab,
            viewer,
            pass,
            edition,
            suppliers,
            session,
            cap,
            replace_order,
            clearing_peer,
            approved,
        } = self;
        let offer = &pass.purchase.offer;
        edition.verify(offer.issuer)?;
        edition.body.validate()?;
        anyhow::ensure!(
            edition.reference()? == offer.body.edition
                && edition.body.root == offer.body.root
                && edition.body.logical_bytes == offer.body.logical_bytes,
            "membership covers another edition"
        );
        let child = pass.issue(lab, viewer)?;
        let limit = Limit {
            payer: viewer.id(),
            purpose: offer.body.edition,
            cap,
        };
        let mut source = swarm::download::Download::for_screening(
            lab,
            viewer,
            suppliers,
            session,
            child.share.root,
            limit,
        )?;
        source.approved = approved;
        source.replace_order = replace_order;
        source.clearing_peer = clearing_peer;
        let screening = Screening {
            publisher: offer.issuer,
            member: viewer.id(),
            edition,
            child: &child,
            session,
        };
        let playback = screening.play(&Metered(&source), selection, output)?;
        Ok((playback, source.metrics))
    }
}

pub fn status(session: &Path) -> Result<serde_json::Value> {
    let spending = swarm::download::status(session)?;
    let edition = spending.purpose.context("not a screening session")?;
    let progress = progress::checkpoints(session, spending.viewer, spending.root)?;
    ensure!(
        progress.iter().all(|p| p.edition == edition),
        "checkpoint for another edition"
    );
    Ok(serde_json::json!({"progress":progress,"spending":spending}))
}
