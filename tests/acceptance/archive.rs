use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use trust_internet::{
    archive::{Archive, BLOCK, DeliveryGrant, Inventory, Parcel, Purpose, Share, pack, unpack},
    archive_client::ArchiveClient,
    crypto::{Address, Signed, Wallet},
    identity::{IdentityData, Locator},
};

#[derive(Default)]
pub(super) struct Case {
    pub bytes: Vec<u8>,
    pub share: Option<Share>,
    parcel: Option<Parcel>,
    receipt: Option<Signed<Inventory>>,
    failure: Option<String>,
    sample: Option<Signed<trust_internet::audit::Audit>>,
    replica: Option<(Wallet, Signed<Inventory>)>,
}

fn setup(w: &mut World, retain: bool) -> Result<()> {
    w.init(true)?;
    let data = (0..BLOCK * 2 + 17)
        .map(|i| ((i * 37) % 256) as u8)
        .collect::<Vec<_>>();
    let (share, parcel) = pack(&data)?;
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let mira = lab.wallet("mira")?;
    let receipt = if retain {
        Some(
            ArchiveClient {
                network: lab,
                host: &host,
            }
            .retain(&mira, &parcel, 80, 10)?,
        )
    } else {
        Archive::at(&lab.providers, &host).provision(mira.id(), 100)?;
        None
    };
    w.archive = Case {
        bytes: data,
        share: Some(share),
        parcel: Some(parcel),
        receipt,
        ..Case::default()
    };
    Ok(())
}
#[given("a private multiblock file retained for Mira")]
fn retained(w: &mut World) -> Result<()> {
    setup(w, true)
}
#[given("an observer who can reach the archive")]
fn connected(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    lab.session(
        &lab.wallet("observer")?,
        &lab.wallet("archive")?,
        |_| Ok(()),
    )
}
#[when("the observer presents just the root and a block address")]
fn uninvited(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let root = w.archive.share.as_ref().unwrap().root;
    w.archive.failure = Some(
        ArchiveClient {
            network: lab,
            host: &host,
        }
        .read(
            &lab.wallet("observer")?,
            root,
            Purpose::Retrieval,
            20,
            |fetch| fetch(root),
        )
        .unwrap_err()
        .to_string(),
    );
    Ok(())
}
#[then("the archive refuses delivery")]
fn refused(w: &mut World) {
    let err = w.archive.failure.as_deref().unwrap();
    assert!(
        err.contains("no delivery grant") || err.contains("expired"),
        "{err}"
    );
}
#[then("the archive has recorded zero retrieval bytes")]
fn no_retrieval(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert_eq!(
        Archive::at(&lab.providers, &lab.wallet("archive")?)
            .traffic()?
            .retrieval_bytes,
        0
    );
    Ok(())
}

fn grant(
    w: &World,
    host: &Wallet,
    reader: &Wallet,
    purpose: Purpose,
    through: u64,
    byte_limit: u64,
) -> Result<()> {
    let lab = w.lab()?;
    ArchiveClient { network: lab, host }.grant(
        &lab.wallet("mira")?,
        &DeliveryGrant {
            reference: Some(trust_internet::crypto::Id::new()?),
            root: w.archive.share.as_ref().unwrap().root,
            reader: reader.id(),
            purpose,
            through,
            byte_limit,
        },
    )
}
#[when("Mira grants a reader enough delivery and gives her the private share")]
fn authorize(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    grant(
        w,
        &lab.wallet("archive")?,
        &lab.wallet("reader")?,
        Purpose::Retrieval,
        80,
        500_000,
    )
}
#[then("the reader reconstructs every byte including the zero bytes")]
fn read_all(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let share = w.archive.share.as_ref().unwrap();
    let bytes = ArchiveClient {
        network: lab,
        host: &host,
    }
    .read(
        &lab.wallet("reader")?,
        share.root,
        Purpose::Retrieval,
        20,
        |fetch| unpack(share, fetch),
    )?;
    assert_eq!(bytes, w.archive.bytes);
    Ok(())
}
#[then("the host's retained blocks contain ciphertext")]
fn cipher(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let blocks = lab
        .providers
        .join(host.id().to_string())
        .join("archive/blocks");
    let parcel = w.archive.parcel.as_ref().unwrap();
    for cipher in &parcel.blocks {
        assert_eq!(
            std::fs::read(blocks.join(Address::of(cipher).to_string()))?,
            *cipher
        );
        assert!(!cipher.windows(64).any(|v| v == &w.archive.bytes[..64]));
    }
    let mut altered = serde_json::to_value(w.archive.share.as_ref().unwrap())?;
    altered["key"] = serde_json::to_value(trust_internet::crypto::random::<32>()?)?;
    let wrong_key: Share = serde_json::from_value(altered)?;
    let error = unpack(&wrong_key, |address| {
        Ok(std::fs::read(blocks.join(address.to_string()))?)
    })
    .unwrap_err();
    assert!(error.to_string().contains("authentication failed"));
    Ok(())
}
#[when("one stored block changes after acceptance")]
fn corrupt(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let reader = lab.wallet("reader")?;
    grant(w, &host, &reader, Purpose::Retrieval, 80, 500_000)?;
    let share = w.archive.share.as_ref().unwrap();
    let first = &w.archive.parcel.as_ref().unwrap().blocks[0];
    let path = lab
        .providers
        .join(host.id().to_string())
        .join("archive/blocks")
        .join(Address::of(first).to_string());
    let mut changed = first.clone();
    changed[40] ^= 1;
    std::fs::write(path, changed)?;
    w.archive.failure = Some(
        ArchiveClient {
            network: lab,
            host: &host,
        }
        .read(&reader, share.root, Purpose::Retrieval, 20, |fetch| {
            unpack(share, fetch)
        })
        .unwrap_err()
        .to_string(),
    );
    Ok(())
}
#[then("the receiver cannot produce a verified file")]
fn integrity(w: &mut World) {
    assert!(
        w.archive
            .failure
            .as_deref()
            .unwrap()
            .contains("digest mismatch")
    );
}

#[when("a named auditor retrieves one inventory block within the agreed budget")]
fn audit(w: &mut World) -> Result<()> {
    run_audit(w, 20)
}
fn run_audit(w: &mut World, observed: u64) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let reader = lab.wallet("reader")?;
    let receipt = w.archive.receipt.as_ref().unwrap();
    grant(w, &host, &reader, Purpose::Audit, 80, (BLOCK + 40) as u64)?;
    let report = ArchiveClient {
        network: lab,
        host: &host,
    }
    .read(&reader, receipt.body.root, Purpose::Audit, 20, |fetch| {
        trust_internet::audit::sample_inventory(
            &reader,
            host.credential(),
            receipt,
            1,
            21,
            fetch,
            || observed,
        )
    })?;
    w.archive.sample = Some(report);
    Ok(())
}
#[then("the sample matches the accepted address")]
fn sample(w: &mut World) -> Result<()> {
    let report = w.archive.sample.as_ref().unwrap();
    report.verify(w.lab()?.attachment.role("reader")?)?;
    let sample = &report.body.samples[0];
    assert_eq!(sample.received, Some(sample.expected));
    assert_eq!(sample.outcome, trust_internet::audit::Observation::Matched);
    assert!(
        w.archive
            .receipt
            .as_ref()
            .unwrap()
            .body
            .blocks
            .contains(&sample.expected)
    );
    Ok(())
}
#[then("the audit byte count equals the size of the returned ciphertext")]
fn audit_bytes(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert_eq!(
        Archive::at(&lab.providers, &lab.wallet("archive")?)
            .traffic()?
            .audit_bytes,
        w.archive.sample.as_ref().unwrap().body.samples[0].bytes
    );
    Ok(())
}
#[when("an authorized reader returns after her delivery term expires")]
fn expired(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let reader = lab.wallet("reader")?;
    let root = w.archive.share.as_ref().unwrap().root;
    grant(w, &host, &reader, Purpose::Retrieval, 30, 500_000)?;
    w.archive.failure = Some(
        ArchiveClient {
            network: lab,
            host: &host,
        }
        .read(&reader, root, Purpose::Retrieval, 31, |f| f(root))
        .unwrap_err()
        .to_string(),
    );
    Ok(())
}
#[then("the signed retention receipt still verifies")]
fn still_retained(w: &mut World) -> Result<()> {
    w.archive
        .receipt
        .as_ref()
        .unwrap()
        .verify(w.lab()?.attachment.role("archive")?)
}

#[when("a second host accepts the same encrypted inventory and the first goes offline")]
fn replicate(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let replica = Wallet::new()?;
    let ids_admin = lab.wallet("ids")?;
    IdentityData::at(&lab.providers, ids_admin.credential()).associate(
        &ids_admin,
        None,
        replica.credential(),
    )?;
    lab.directory()?.assign(
        &lab.wallet("network")?,
        replica.id(),
        None,
        Locator {
            ids: ids_admin.credential(),
            access_point: "local".into(),
        },
    )?;
    for role in ["mira", "reader"] {
        lab.ncs()?.permit(
            &lab.wallet("ncs")?,
            lab.attachment.role(role)?.id,
            replica.id(),
            true,
        )?;
    }
    let mira = lab.wallet("mira")?;
    let old = lab.wallet("archive")?;
    let inv = &w.archive.receipt.as_ref().unwrap().body;
    grant(w, &old, &mira, Purpose::Retrieval, 80, 500_000)?;
    let blocks = ArchiveClient {
        network: lab,
        host: &old,
    }
    .read(&mira, inv.root, Purpose::Retrieval, 20, |f| {
        inv.blocks
            .iter()
            .copied()
            .map(f)
            .collect::<Result<Vec<_>>>()
    })?;
    Archive::at(&lab.providers, &replica).provision(mira.id(), 500_000)?;
    let receipt = ArchiveClient {
        network: lab,
        host: &replica,
    }
    .retain(
        &mira,
        &Parcel {
            root: inv.root,
            blocks,
        },
        80,
        20,
    )?;
    grant(
        w,
        &replica,
        &lab.wallet("reader")?,
        Purpose::Retrieval,
        80,
        500_000,
    )?;
    std::fs::rename(
        lab.providers.join(old.id().to_string()).join("archive"),
        w.temp.0.join("offline-archive"),
    )?;
    w.archive.replica = Some((replica, receipt));
    Ok(())
}
#[then("the original share reconstructs the file at the second host")]
fn replica_read(w: &mut World) -> Result<()> {
    let (replica, _) = w.archive.replica.as_ref().unwrap();
    let share = w.archive.share.as_ref().unwrap();
    let lab = w.lab()?;
    let bytes = ArchiveClient {
        network: lab,
        host: replica,
    }
    .read(
        &lab.wallet("reader")?,
        share.root,
        Purpose::Retrieval,
        21,
        |f| unpack(share, f),
    )?;
    assert_eq!(bytes, w.archive.bytes);
    Ok(())
}
#[then("the new retention receipt identifies the second host")]
fn new_receipt(w: &mut World) -> Result<()> {
    let (host, r) = w.archive.replica.as_ref().unwrap();
    ensure!(host.id() != w.lab()?.attachment.role("archive")?.id);
    r.verify(host.credential())
}

#[given("a publisher with less capacity than the proposed inventory")]
fn tiny(w: &mut World) -> Result<()> {
    setup(w, false)
}
#[when("the publisher asks the archive to retain the entire file")]
fn over_capacity(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let result = ArchiveClient {
        network: lab,
        host: &host,
    }
    .retain(
        &lab.wallet("mira")?,
        w.archive.parcel.as_ref().unwrap(),
        80,
        10,
    );
    w.archive.failure = Some(result.unwrap_err().to_string());
    Ok(())
}
#[then("the archive declines the inventory before issuing a receipt")]
fn refused_upload(w: &mut World) -> Result<()> {
    assert!(
        w.archive
            .failure
            .as_deref()
            .unwrap()
            .contains("capacity exceeded")
    );
    assert!(
        !w.lab()?
            .providers
            .join(w.lab()?.attachment.role("archive")?.id.to_string())
            .join("archive/blocks")
            .exists()
    );
    Ok(())
}

#[when("the sampled bytes arrive after the agreed deadline")]
fn late_sample(w: &mut World) -> Result<()> {
    run_audit(w, 22)
}
#[then("the auditor records the bytes as late and the host retains its original receipt")]
fn late_verdict(w: &mut World) -> Result<()> {
    let report = w.archive.sample.as_ref().unwrap();
    let sample = &report.body.samples[0];
    assert_eq!(sample.outcome, trust_internet::audit::Observation::Late);
    assert!(sample.bytes > 0 && sample.observed_at > report.body.deadline);
    still_retained(w)
}

#[when("Mira withdraws a reader's grant and the old authorization arrives again")]
fn repeat_revoked(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let owner = lab.wallet("mira")?;
    let reader = lab.wallet("reader")?;
    let root = w.archive.share.as_ref().unwrap().root;
    let grant = DeliveryGrant {
        reference: Some(trust_internet::crypto::Id::new()?),
        root,
        reader: reader.id(),
        purpose: Purpose::Retrieval,
        through: 80,
        byte_limit: 200_000,
    };
    let client = ArchiveClient {
        network: lab,
        host: &host,
    };
    client.grant(&owner, &grant)?;
    lab.call(
        &owner,
        "archive",
        trust_internet::circuit::Pattern::Command,
        &grant,
        |s, c, g| Archive::at(&lab.providers, s).revoke(c, &g),
    )?;
    let error = client.grant(&owner, &grant).unwrap_err();
    assert!(error.to_string().contains("revoked"));
    w.archive.failure = Some(
        client
            .read(&reader, root, Purpose::Retrieval, 25, |fetch| fetch(root))
            .unwrap_err()
            .to_string(),
    );
    Ok(())
}
#[then("the old grant stays revoked")]
fn stays_revoked(w: &mut World) {
    assert!(
        w.archive
            .failure
            .as_deref()
            .unwrap()
            .contains("no delivery grant")
    );
}
