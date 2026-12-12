//! A publisher sells edition access once. The key desk can activate an accepted
//! offer from its posting after the publisher has departed.
use super::indexed::Draft;
use anyhow::{Result, ensure};
use std::{collections::BTreeSet, path::Path};
pub use swarm::membership::*;
use {
    cas::{self, Blocks},
    crypto::{Address, Credential, Signed, Wallet},
    runtime::Network,
    store::load,
    swarm::retention::Term,
    types::now,
};
fn custody(
    draft: &Draft,
    blocks: &Blocks,
    terms: &[Term],
    time: u64,
) -> Result<(Vec<Address>, u64)> {
    let film = &draft.edition.body;
    film.validate()?;
    ensure!(
        draft.child.share.root == film.root && draft.child.logical_bytes == film.logical_bytes,
        "staged share differs from edition"
    );
    // Derive the inventory from the authenticated index, including continuations.
    // An edited staging list cannot make a missing block look redundant.
    let mut all = BTreeSet::new();
    let mut data = BTreeSet::new();
    cas::read_child_batched(
        &draft.child,
        0..film.logical_bytes,
        |a| {
            all.insert(a);
            blocks.get(a)
        },
        |batch| {
            data.extend(batch.iter().copied());
            Ok(())
        },
        std::io::sink(),
    )?;
    let mut hosts = BTreeSet::new();
    let mut receipts = Vec::new();
    let mut through = u64::MAX;
    let mut copies = std::collections::BTreeMap::<Address, usize>::new();
    ensure!(terms.len() == 3, "expected three funded custody terms");
    for term in terms {
        term.validate()?;
        term.agreement.verify(draft.edition.issuer)?;
        let a = &term.agreement.body;
        ensure!(
            hosts.insert(term.offer.issuer.id),
            "repeated custody provider"
        );
        ensure!(
            a.root == film.root && a.start <= time && time < a.end,
            "wrong or inactive custody"
        );
        for item in &a.inventory {
            ensure!(
                all.contains(&item.address) && item.bytes == 262144,
                "unrelated custody item"
            );
            *copies.entry(item.address).or_default() += 1;
        }
        // Custody uses an exclusive end. A membership uses an inclusive deadline.
        through = through.min(a.end - 1);
        receipts.push(term.receipt.reference()?);
    }
    for address in all {
        let needed = if data.contains(&address) { 2 } else { 3 };
        ensure!(
            copies.get(&address).copied().unwrap_or(0) >= needed,
            "insufficient custody for {address}, need {needed} providers"
        );
    }
    receipts.sort();
    Ok((receipts, through))
}

pub fn release(
    lab: &Network,
    publisher: &Wallet,
    staging: &Path,
    terms: &[Term],
    credits: u64,
    delegate: Option<Credential>,
) -> Result<Signed<Offer>> {
    ensure!(credits > 0, "membership price must be positive");
    let draft: Draft = load(&staging.join("draft.json"))?;
    draft.edition.verify(publisher.credential())?;
    let (receipts, through) = custody(&draft, &Blocks::at(&staging.join("blocks")), terms, now()?)?;
    let key_service = lab.attachment.role("collection")?;
    if let Some(delegate) = delegate {
        ensure!(
            delegate.id != key_service.id
                && terms.iter().all(|t| {
                    t.offer.issuer.id != delegate.id && t.offer.issuer.id != key_service.id
                }),
            "expected distinct delegation recipients"
        );
    }
    let offer = publisher.sign(Offer {
        edition: draft.edition.reference()?,
        root: draft.edition.body.root,
        logical_bytes: draft.edition.body.logical_bytes,
        key_service,
        delegate,
        clearer: lab.attachment.role("clearer")?,
        custodian: lab.attachment.role("payment")?,
        credits,
        through,
        receipts,
    })?;
    deposit(lab, publisher, offer.clone(), draft.child)?;
    Ok(offer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::indexed::{Edition, Format, Span};
    use cas::{Child, Mode};
    use crypto::Id;
    use std::io::Read;
    use swarm::{
        self, Provider, Stored,
        custody::{Agreement, UploadReceipt},
    };

    #[test]
    fn independent_data_and_index_redundancy() -> Result<()> {
        let owner = Wallet::new()?;
        let dir = std::env::temp_dir().join(format!("kerux-custody-{}", Id::new()?));
        let store = Blocks::at(&dir);
        let bytes = 188 * 1500;
        let mut addresses = Vec::new();
        let (share, stats) = cas::pack(
            std::io::repeat(0).take(bytes),
            bytes,
            &[],
            Mode::Large,
            |a, b| {
                addresses.push(a);
                store.put(a, b)
            },
        )?;
        assert_eq!((stats.data_blocks, stats.index_blocks), (2, 1));
        let root = share.root;
        let edition = owner.sign(Edition {
            format: Format::KeruxCasV1,
            title: "Test".to_owned(),
            root,
            logical_bytes: bytes,
            segments: vec![Span {
                offset: 0,
                bytes,
                duration_us: 1,
            }],
        })?;
        let draft = Draft {
            input: root,
            edition,
            child: Child {
                share,
                logical_bytes: bytes,
            },
            // Empty advisory lists force the readiness decision to use the encrypted index.
            data: vec![],
            index: vec![],
        };
        let term = |indices: &[usize]| -> Result<Term> {
            let host = Wallet::new()?;
            let offer = host.sign(Provider {
                endpoint: dir.clone(),
                payout: host.credential(),
                capacity: 1 << 20,
                period_seconds: 100,
                installment: 12,
                credits_per_kib: 1,
            })?;
            let mut items = indices
                .iter()
                .map(|i| Stored {
                    address: addresses[*i],
                    bytes: 262144,
                })
                .collect::<Vec<_>>();
            items.sort_by_key(|i| i.address);
            let (inventory, stored_bytes) = swarm::custody::inventory(&items)?;
            let agreement = owner.sign(Agreement {
                id: Id::new()?,
                offer: offer.reference()?,
                root,
                start: 1,
                end: 101,
                inventory: items,
            })?;
            let receipt = host.sign(UploadReceipt {
                agreement: agreement.reference()?,
                inventory,
                stored_bytes,
                block_count: indices.len() as u64,
                prepayment: Some(root),
            })?;
            Ok(Term {
                offer,
                agreement,
                receipt,
            })
        };
        let mut terms = [term(&[0, 2])?, term(&[1, 2])?, term(&[0, 1, 2])?];
        assert_eq!(custody(&draft, &store, &terms, 50)?.1, 100);
        terms[2] = term(&[0, 1])?;
        assert!(
            custody(&draft, &store, &terms, 50)
                .unwrap_err()
                .to_string()
                .contains("need 3")
        );
        terms[2] = term(&[0, 2])?;
        assert!(
            custody(&draft, &store, &terms, 50)
                .unwrap_err()
                .to_string()
                .contains("need 2")
        );
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
