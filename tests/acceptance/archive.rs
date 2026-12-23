use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use trust_tests::{
    archive::{Archive, Inventory},
    archive_client::ArchiveClient,
    crypto::{Address, Signed, Wallet},
    objects::{BLOCK, Parcel, Share, pack, unpack},
};

#[derive(Default)]
pub(super) struct Case {
    pub bytes: Vec<u8>,
    pub share: Option<Share>,
    parcel: Option<Parcel>,
    receipt: Option<Signed<Inventory>>,
    failure: Option<String>,
    sample: Option<Signed<trust_tests::audit::Audit>>,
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
        Archive::at(&lab.providers, &host).provision(mira.id(), 1, 100)?;
        None
    };
    *w.archive = Case {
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
        "content-archive/3",
        |_| Ok(()),
    )
}
#[when("the observer buys a known hash without a private share")]
fn uninvited(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let root = w.archive.share.as_ref().unwrap().root;
    let bytes = ArchiveClient {
        network: lab,
        host: &host,
    }
    .read(&lab.wallet("observer")?, 20, |fetch| fetch(root))?;
    ensure!(Address::of(&bytes) == root);
    w.archive.bytes = bytes;
    Ok(())
}
#[then("the observer receives only the ciphertext")]
fn ciphertext(w: &mut World) {
    let block = &w.archive.bytes;
    assert!(w.archive.parcel.as_ref().unwrap().blocks.contains(block));
    assert!(trust_tests::crypto::open(&[0; 32], block).is_err());
}
#[then("the archive refuses delivery")]
fn refused(w: &mut World) {
    let err = w.archive.failure.as_deref().unwrap();
    assert!(err.contains("block unavailable"), "{err}");
}
#[when("Mira gives the reader the private share")]
fn authorize(w: &mut World) -> Result<()> {
    ensure!(w.archive.share.is_some());
    Ok(())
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
    .read(&lab.wallet("reader")?, 20, |fetch| unpack(share, fetch))?;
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
        .join("market/blocks");
    let parcel = w.archive.parcel.as_ref().unwrap();
    for cipher in &parcel.blocks {
        assert_eq!(
            std::fs::read(blocks.join(Address::of(cipher).to_string()))?,
            *cipher
        );
        assert!(!cipher.windows(64).any(|v| v == &w.archive.bytes[..64]));
    }
    let mut altered = serde_json::to_value(w.archive.share.as_ref().unwrap())?;
    altered["key"] = serde_json::to_value(trust_tests::crypto::random::<32>()?)?;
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
    let share = w.archive.share.as_ref().unwrap();
    let first = &w.archive.parcel.as_ref().unwrap().blocks[0];
    let path = lab
        .providers
        .join(host.id().to_string())
        .join("market/blocks")
        .join(Address::of(first).to_string());
    let mut changed = first.clone();
    changed[40] ^= 1;
    std::fs::write(path, changed)?;
    w.archive.failure = Some(
        ArchiveClient {
            network: lab,
            host: &host,
        }
        .read(&reader, 20, |fetch| unpack(share, fetch))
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
            .contains("corrupt block")
    );
}

#[when("a named auditor buys one inventory block by hash")]
fn audit(w: &mut World) -> Result<()> {
    run_audit(w, 20)
}
fn run_audit(w: &mut World, observed: u64) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let reader = lab.wallet("reader")?;
    let receipt = w.archive.receipt.as_ref().unwrap();
    let report = ArchiveClient {
        network: lab,
        host: &host,
    }
    .read(&reader, 20, |fetch| {
        trust_tests::audit::sample_inventory(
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
    assert_eq!(sample.outcome, trust_tests::audit::Observation::Matched);
    assert!(
        w.archive
            .receipt
            .as_ref()
            .unwrap()
            .body
            .inventory
            .block(sample.expected)
            .is_ok()
    );
    Ok(())
}
#[then("the audit byte count equals the size of the returned ciphertext")]
fn audit_bytes(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert_eq!(
        Archive::at(&lab.providers, &lab.wallet("archive")?)
            .market()
            .dispatched_bytes()?,
        w.archive.sample.as_ref().unwrap().body.samples[0].bytes
    );
    Ok(())
}
#[when("a buyer returns after retention expires")]
fn expired(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let reader = lab.wallet("reader")?;
    let root = w.archive.share.as_ref().unwrap().root;
    w.archive.failure = Some(
        ArchiveClient {
            network: lab,
            host: &host,
        }
        .read(&reader, 80, |f| f(root))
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
    lab.register(&replica)?;
    for role in ["mira", "reader"] {
        lab.ncs()?.permit(
            &lab.wallet("ncs")?,
            trust_network::Id::new()?,
            lab.attachment.role(role)?.id,
            replica.id(),
            true,
        )?;
    }
    let mira = lab.wallet("mira")?;
    let old = lab.wallet("archive")?;
    let inv = &w.archive.receipt.as_ref().unwrap().body;
    let blocks = ArchiveClient {
        network: lab,
        host: &old,
    }
    .read(&mira, 20, |f| {
        inv.inventory
            .blocks
            .iter()
            .map(|b| b.hash)
            .map(f)
            .collect::<Result<Vec<_>>>()
    })?;
    Archive::at(&lab.providers, &replica).provision(mira.id(), 0, 500_000)?;
    let receipt = ArchiveClient {
        network: lab,
        host: &replica,
    }
    .retain(
        &mira,
        &Parcel {
            root: w.archive.share.as_ref().unwrap().root,
            blocks,
        },
        80,
        20,
    )?;
    std::fs::rename(
        lab.providers.join(old.id().to_string()).join("market"),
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
    .read(&lab.wallet("reader")?, 21, |f| unpack(share, f))?;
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
#[when("the operator raises the limit, restores the lower limit and restarts the archive")]
fn temporary_raise(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let archive = Archive::at(&lab.providers, &host);
    let customer = lab.attachment.role("mira")?.id;
    assert_eq!(archive.provision(customer, 2, 500_000)?, 3);
    assert_eq!(archive.provision(customer, 3, 100)?, 4);
    w.lab = Some(lab::Lab::open(&lab.path)?);
    Ok(())
}
#[then("concurrent retries recover the raise without changing capacity")]
fn retry_raise(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.wallet("archive")?;
    let archive = Archive::at(&lab.providers, &host);
    let customer = lab.attachment.role("mira")?.id;
    assert_eq!(
        super::history::concurrent_retries(|| archive.provision(customer, 2, 500_000))?,
        [3, 3]
    );
    for expected in [2, 5] {
        assert!(
            archive
                .provision(customer, expected, 800_000)
                .unwrap_err()
                .to_string()
                .contains("capacity revision conflict")
        );
    }
    let stream = super::history::provider_stream(w, "archive", "capacity")?;
    assert_eq!(super::history::revisions(&stream)?, 4);
    Ok(())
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
            .contains("invalid storage request")
    );
    assert!(
        !w.lab()?
            .providers
            .join(w.lab()?.attachment.role("archive")?.id.to_string())
            .join("market/blocks")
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
    assert_eq!(sample.outcome, trust_tests::audit::Observation::Late);
    assert!(sample.bytes > 0 && sample.observed_at > report.body.deadline);
    still_retained(w)
}
