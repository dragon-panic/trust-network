//! One authorized batch per fresh journal. Compute medians with five independent batches per size.
use anyhow::Result;
use std::{fs, path::Path, time::Instant};
use trust_internet::{
    crypto::{Address, Id, Wallet},
    screening::{Batch, Entry, Report, Screening, Side, Terms, list_digest},
};

fn event_bytes(path: &Path) -> Result<u64> {
    let mut total = 0;
    for item in fs::read_dir(path)? {
        let item = item?;
        let kind = item.file_type()?;
        if kind.is_dir() {
            total += event_bytes(&item.path())?;
        } else if item.path().extension().is_some_and(|s| s == "json") {
            total += item.metadata()?.len();
        }
    }
    Ok(total)
}

fn run(root: &Path, stored: u32, count: u32) -> Result<(usize, u64, u128)> {
    let viewer = Wallet::new()?;
    let host = Wallet::new()?;
    let clearer = Wallet::new()?;
    let t = clearer.sign(Terms {
        block_profile: Default::default(),
        session: Id::new()?,
        payee: Id::new()?,
        delivery_picodollars_per_byte: 10,
        release: Address::of(b"cost fixture"),
        viewer: viewer.credential(),
        providers: vec![host.credential()],
        catalogs: vec![],
        allowance: u64::from(stored) * u64::from(count),
        extent: u64::from(count),
        royalty: 900,
        referral_bps: 1000,
    })?;
    let s = Screening::open(root, clearer.credential(), &t)?;
    let base = event_bytes(root)?;
    let addresses: Vec<_> = (0..count).map(|p| Address::of(&p.to_be_bytes())).collect();
    let digest = list_digest(trust_internet::crypto::random()?, &addresses)?;
    let authorization = t.reference()?;
    let start = Instant::now();
    let request = viewer.sign(Batch {
        authorization,
        provider: host.credential(),
        nonce: Id::new()?,
        count,
        list_digest: digest,
        introduction: None,
    })?;
    let mut evidence = serde_json::to_vec(&request)?.len();
    let request = s.request(request)?;
    for (actor, side) in [(&host, Side::Sent), (&viewer, Side::Received)] {
        let entries = (0..count)
            .map(|position| Entry {
                position,
                bytes: stored,
                coverage: (side == Side::Received)
                    .then_some((u64::from(position), u64::from(position) + 1)),
            })
            .collect();
        let report = actor.sign(Report {
            request,
            side,
            entries,
        })?;
        evidence += serde_json::to_vec(&report)?.len();
        s.report(report)?;
    }
    let elapsed = start.elapsed().as_micros();
    assert_eq!(s.state()?.statement()?.remaining, 0);
    Ok((evidence, event_bytes(root)? - base, elapsed))
}

fn main() -> Result<()> {
    println!(
        "stored_bytes,positions,payload_bytes,median_signed_bytes,median_journal_bytes,median_us"
    );
    for stored in [4096, 262144] {
        for count in [1, 16, 64, 256] {
            let (mut signed, mut events, mut durations) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..5 {
                let dir = std::env::temp_dir().join(format!("screening-cost-{}", Id::new()?));
                let measurement = run(&dir, stored, count);
                if dir.exists() {
                    fs::remove_dir_all(dir)?;
                }
                let (s, e, t) = measurement?;
                signed.push(s);
                events.push(e);
                durations.push(t);
            }
            signed.sort_unstable();
            events.sort_unstable();
            durations.sort_unstable();
            println!(
                "{stored},{count},{},{},{},{}",
                u64::from(stored) * u64::from(count),
                signed[2],
                events[2],
                durations[2]
            );
        }
    }
    Ok(())
}
