use super::World;
use anyhow::{Context, Result, ensure};
use cucumber::{given, then, when};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use trust_tests::{
    cas::Child,
    crypto::Signed,
    reader::load,
    swarm::{self, custody::UploadReceipt},
};

pub(super) fn call(dir: &Path, args: &[&str]) -> Result<Output> {
    Ok(Command::new(crate::share_bin())
        .current_dir(dir)
        .args(args)
        .output()?)
}
pub(super) fn ok(dir: &Path, args: &[&str]) -> Result<Output> {
    let result = call(dir, args)?;
    ensure!(
        result.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(result)
}
pub(super) fn fixture(w: &World, hosts: &[(&str, &str)]) -> Result<(String, Vec<String>)> {
    let d = &w.temp.0;
    ok(d, &["init", "network"])?;
    let lab = trust_tests::lab::Lab::open(&d.join("network"))?;
    trust_tests::payment::Payment::at(&lab.providers, &lab.wallet("payment")?)
        .issue(lab.attachment.role("jo")?.id, 500)?;
    fs::write(d.join("film"), vec![7u8; 10_000])?;
    ok(
        d,
        &["cas", "pack", "film", "blocks", "share", "--mode", "small"],
    )?;
    let child: Child = load(&d.join("share"))?;
    let mut items = fs::read_dir(d.join("blocks"))?
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    items.sort();
    assert_eq!(items.len(), 4);
    for (host, capacity) in hosts {
        ok(
            d,
            &[
                "swarm",
                "init",
                host,
                "--capacity",
                capacity,
                "--period-seconds",
                "3600",
                "--installment",
                "12",
                "--credits-per-kib",
                "1",
            ],
        )?;
        ok(
            d,
            &[
                "swarm",
                "enroll",
                "network",
                &format!("{host}/offer.json"),
                "mira",
                "jo",
                "reader",
            ],
        )?;
    }
    Ok((child.share.root.to_string(), items))
}
pub(super) fn agree(
    d: &Path,
    host: &str,
    owner: &str,
    name: &str,
    root: &str,
    items: &[String],
) -> Result<()> {
    let list = format!("{name}-list");
    fs::write(d.join(&list), items.join("\n"))?;
    ok(
        d,
        &[
            "swarm",
            "agree",
            &format!("{host}/offer.json"),
            &format!("network/wallets/{owner}.json"),
            root,
            "blocks",
            &list,
            name,
        ],
    )?;
    Ok(())
}
pub(super) fn place(d: &Path, host: &str, owner: &str, name: &str) -> Result<Output> {
    call(
        d,
        &[
            "swarm",
            "place",
            "network",
            &format!("{host}/offer.json"),
            &format!("network/wallets/{owner}.json"),
            name,
            "blocks",
            &format!("{name}-receipt"),
        ],
    )
}
#[given("a publisher and three new household storage endpoints in separate directories")]
fn three(w: &mut World) -> Result<()> {
    let (root, items) = fixture(w, &[("alice", "8192"), ("bob", "8192"), ("carol", "8192")])?;
    for (host, start) in [("alice", 0), ("bob", 1), ("carol", 2)] {
        agree(
            &w.temp.0,
            host,
            "mira",
            &format!("{host}-term"),
            &root,
            &items[start..start + 2],
        )?;
    }
    fs::write(w.temp.0.join("ordered"), items.join("\n"))?;
    Ok(())
}
#[when("the households receive signed agreements for different subsets")]
fn placed(w: &mut World) -> Result<()> {
    for host in ["alice", "bob", "carol"] {
        let r = place(&w.temp.0, host, "mira", &format!("{host}-term"))?;
        ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
    Ok(())
}
#[then(
    "their verified receipts cover the release and each serves presence for only its retained subset"
)]
fn covered(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let root = load::<Child>(&d.join("share"))?.share.root.to_string();
    let list = fs::read_to_string(d.join("ordered"))?;
    for (i, host) in ["alice", "bob", "carol"].iter().enumerate() {
        let offer = format!("{host}/offer.json");
        let receipt: Signed<UploadReceipt> = load(&d.join(format!("{host}-term-receipt")))?;
        receipt.verify(swarm::offer(&d.join(&offer))?.issuer)?;
        assert_eq!(
            (receipt.body.stored_bytes, receipt.body.block_count),
            (8192, 2)
        );
        let mut args = vec![
            "swarm",
            "have",
            "network",
            &offer,
            "network/wallets/reader.json",
            &root,
        ];
        args.extend(list.lines());
        let have: Vec<bool> = serde_json::from_slice(&ok(d, &args)?.stdout)?;
        assert_eq!(
            have,
            (0..4).map(|j| (i..i + 2).contains(&j)).collect::<Vec<_>>()
        );
    }
    Ok(())
}
#[then("ending an overlapping agreement keeps the other publisher's block until its own term ends")]
fn preserve(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let root = load::<Child>(&d.join("share"))?.share.root.to_string();
    let list = fs::read_to_string(d.join("ordered"))?;
    let address = list.lines().next().context("empty list")?.to_owned();
    agree(
        d,
        "alice",
        "jo",
        "jo-term",
        &root,
        std::slice::from_ref(&address),
    )?;
    let r = place(d, "alice", "jo", "jo-term")?;
    ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    for (owner, term, exists) in [("mira", "alice-term", true), ("jo", "jo-term", false)] {
        ok(
            d,
            &[
                "swarm",
                "end",
                "network",
                "alice/offer.json",
                &format!("network/wallets/{owner}.json"),
                term,
            ],
        )?;
        ok(d, &["swarm", "sweep", "alice"])?;
        assert_eq!(d.join("alice/blocks").join(&address).exists(), exists);
    }
    Ok(())
}
#[given("two signed custody requests competing for the last block of household capacity")]
fn last(w: &mut World) -> Result<()> {
    let (root, items) = fixture(w, &[("alice", "4096")])?;
    for (i, owner) in ["mira", "jo"].iter().enumerate() {
        agree(&w.temp.0, "alice", owner, owner, &root, &items[i..=i])?;
    }
    Ok(())
}
#[when("the two publishers concurrently place their distinct blocks")]
fn race(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    std::thread::scope(|s| -> Result<()> {
        let a = s.spawn(|| place(d, "alice", "mira", "mira"));
        let b = s.spawn(|| place(d, "alice", "jo", "jo"));
        let mut winners = Vec::new();
        for (owner, r) in [("mira", a.join().unwrap()?), ("jo", b.join().unwrap()?)] {
            if r.status.success() {
                winners.push(owner);
            } else {
                ensure!(
                    String::from_utf8_lossy(&r.stderr).contains("insufficient provider capacity"),
                    "{}",
                    String::from_utf8_lossy(&r.stderr)
                );
            }
        }
        assert_eq!(winners.len(), 1);
        fs::write(d.join("winner"), winners[0])?;
        Ok(())
    })
}
#[then(
    "exactly one receipt is issued and restarting and replaying the winner keeps one retained block"
)]
fn once(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let owner = fs::read_to_string(d.join("winner"))?;
    let receipt = fs::read(d.join(format!("{owner}-receipt")))?;
    let r = place(d, "alice", &owner, &owner)?;
    ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(receipt, fs::read(d.join(format!("{owner}-receipt")))?);
    assert_eq!(fs::read_dir(d.join("alice/blocks"))?.count(), 1);
    let entries = fs::read_dir(d.join("alice/custody"))?.collect::<std::io::Result<Vec<_>>>()?;
    assert_eq!(
        entries
            .iter()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .count(),
        2
    );
    Ok(())
}

#[when(
    "one block is durable but the publisher disconnects before completing its two-block inventory"
)]
fn interrupted(w: &mut World) -> Result<()> {
    use std::process::Stdio;
    use trust_tests::{
        cas::Blocks,
        circuit::Pattern,
        crypto::{Address, Wallet},
        lab::Lab,
        swarm::{custody::Agreement, service::Request},
        transport::Channel,
    };
    let d = &w.temp.0;
    let terms: Signed<Agreement> = load(&d.join("alice-term"))?;
    let offer = swarm::offer(&d.join("alice/offer.json"))?;
    let actor: Wallet = load(&d.join("network/wallets/mira.json"))?;
    let mut server = Command::new(crate::share_bin())
        .args(["swarm", "serve", "network", "alice"])
        .current_dir(d)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut channel = Channel::connect(
        server.stdout.take().context("server output")?,
        server.stdin.take().context("server input")?,
        Lab::open(&d.join("network"))?
            .attachment
            .role("network")?
            .id,
        &actor,
        offer.issuer,
    )?;
    let funds =
        swarm::settlement::prepay(&*Lab::open(&d.join("network"))?, &actor, &offer, &terms)?;
    let r: Address = channel.call(
        Pattern::Command,
        &Request::AcceptFunded(Box::new((terms.clone(), funds))),
    )?;
    let address = terms.body.inventory[0].address;
    channel.call::<_, ()>(
        Pattern::Command,
        &Request::Put {
            agreement: r,
            address,
            block: Blocks::at(&d.join("blocks")).get(address)?,
        },
    )?;
    let incomplete =
        channel.call::<_, Signed<UploadReceipt>>(Pattern::Command, &Request::Finish(r));
    assert!(incomplete.is_err());
    server.kill()?;
    server.wait()?;
    assert_eq!(fs::read_dir(d.join("alice/blocks"))?.count(), 1);
    Ok(())
}
#[then(
    "the restarted provider advertises neither block until the publisher retries and obtains the receipt"
)]
fn retry_partial(w: &mut World) -> Result<()> {
    use trust_tests::swarm::custody::Agreement;
    let d = &w.temp.0;
    let terms: Signed<Agreement> = load(&d.join("alice-term"))?;
    let root = terms.body.root.to_string();
    let addresses: Vec<_> = terms
        .body
        .inventory
        .iter()
        .map(|b| b.address.to_string())
        .collect();
    let have = || -> Result<Vec<bool>> {
        let mut args = vec![
            "swarm",
            "have",
            "network",
            "alice/offer.json",
            "network/wallets/reader.json",
            &root,
        ];
        args.extend(addresses.iter().map(String::as_str));
        Ok(serde_json::from_slice(&ok(d, &args)?.stdout)?)
    };
    assert_eq!(have()?, [false, false]);
    let result = place(d, "alice", "mira", "alice-term")?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(have()?, [true, true]);
    assert_eq!(fs::read_dir(d.join("alice/blocks"))?.count(), 2);
    Ok(())
}

#[given("three partial providers with tracker links from Alice through Bob to Carol")]
fn linked(w: &mut World) -> Result<()> {
    three(w)?;
    placed(w)?;
    let d = &w.temp.0;
    for host in ["alice", "bob", "carol"] {
        ok(
            d,
            &[
                "swarm",
                "enroll",
                "network",
                &format!("{host}/offer.json"),
                "alice/offer.json",
                "bob/offer.json",
                "carol/offer.json",
            ],
        )?;
    }
    for (n, b) in [("bob", "alice"), ("carol", "bob")] {
        ok(
            d,
            &["swarm", "join", "network", n, &format!("{b}/offer.json")],
        )?;
    }
    Ok(())
}
pub(super) fn announced_addresses(d: &Path) -> Result<(String, String)> {
    let root = load::<Child>(&d.join("share"))?.share.root.to_string();
    let list = fs::read_to_string(d.join("ordered"))?;
    Ok((
        root,
        list.lines()
            .nth(2)
            .context("missing shared block")?
            .to_owned(),
    ))
}
#[when("Alice and Bob announce root leases and Carol announces just one ciphertext block")]
fn announced(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, block) = announced_addresses(d)?;
    for host in ["alice", "bob"] {
        ok(
            d,
            &[
                "swarm",
                "announce",
                "network",
                host,
                "alice/offer.json",
                &root,
            ],
        )?;
    }
    ok(
        d,
        &[
            "swarm",
            "announce",
            "network",
            "carol",
            "bob/offer.json",
            &block,
            "--block",
        ],
    )?;
    Ok(())
}
fn lookup(d: &Path, entry: &str, address: &str, isolated: bool) -> Result<swarm::tracker::Lookup> {
    let offer = format!("{entry}/offer.json");
    let mut args = vec![
        "swarm",
        "lookup",
        "network",
        "network/wallets/reader.json",
        &offer,
        address,
    ];
    if isolated {
        args.push("--block");
    }
    Ok(serde_json::from_slice(&ok(d, &args)?.stdout)?)
}
#[then(
    "a reader starting at Alice reaches Carol through Bob and confirms exactly which hosts have the block"
)]
fn find_host(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, block) = announced_addresses(d)?;
    let result = lookup(d, "alice", &root, false)?;
    assert_eq!(result.trace.len(), 3);
    for (hop, name) in result.trace.iter().zip(["alice", "bob", "carol"]) {
        assert!(hop.answered);
        assert_eq!(
            hop.peer,
            swarm::offer(&d.join(format!("{name}/offer.json")))?
                .issuer
                .id
        );
    }
    assert_eq!(result.candidates.len(), 2);
    for (name, by_root) in [("bob", true), ("carol", false)] {
        let mut args = vec![
            "swarm",
            "locate",
            "network",
            "network/wallets/reader.json",
            "alice/offer.json",
            &block,
        ];
        if by_root {
            args.extend(["--root", &root]);
        }
        let actual: Vec<Signed<swarm::Provider>> = serde_json::from_slice(&ok(d, &args)?.stdout)?;
        assert_eq!(
            actual,
            vec![swarm::offer(&d.join(format!("{name}/offer.json")))?]
        );
    }
    Ok(())
}
#[then(
    "a withdrawal during Carol's outage converges on recovery without reviving the earlier lease"
)]
fn recovery(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, _) = announced_addresses(d)?;
    let alice_id = swarm::offer(&d.join("alice/offer.json"))?.issuer.id;
    let old = lookup(d, "carol", &root, false)?
        .candidates
        .into_iter()
        .find(|l| l.issuer.id == alice_id)
        .context("missing original announcement")?;
    let secret = d.join("carol/wallet.json");
    let moved = d.join("offline-carol");
    fs::rename(&secret, &moved)?;
    let announcement = ok(
        d,
        &[
            "swarm",
            "announce",
            "network",
            "alice",
            "bob/offer.json",
            &root,
            "--withdraw",
        ],
    )?;
    let (_lease, copies): (Signed<swarm::tracker::Lease>, usize) =
        serde_json::from_slice(&announcement.stdout)?;
    assert_eq!(copies, 2);
    let result = lookup(d, "bob", &root, false)?;
    assert_eq!(result.candidates.len(), 1);
    assert!(result.trace.iter().any(|h| !h.answered));
    fs::rename(moved, secret)?;
    ok(d, &["swarm", "sync", "network", "bob", "bob/offer.json"])?;
    let alice = swarm::offer(&d.join("alice/offer.json"))?.issuer.id;
    let carol = swarm::offer(&d.join("carol/offer.json"))?;
    let key = swarm::tracker::Key::Root(root.parse()?);
    let current = swarm::tracker::Tracker::at(&d.join("carol"), carol.issuer)
        .latest(key, alice)?
        .context("missing synchronized withdrawal")?;
    assert!(current.body.withdrawn);
    assert_eq!(current.body.revision, 2);
    use std::process::Stdio;
    use trust_tests::{circuit::Pattern, lab::Lab, swarm::service::Request, transport::Channel};
    let mut peer = Command::new(crate::share_bin())
        .args(["swarm", "serve", "network", "carol"])
        .current_dir(d)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut channel = Channel::connect(
        peer.stdout.take().context("no output")?,
        peer.stdin.take().context("no input")?,
        Lab::open(&d.join("network"))?
            .attachment
            .role("network")?
            .id,
        &load::<trust_network::Wallet>(&d.join("network/wallets/reader.json"))?,
        carol.issuer,
    )?;
    let error = channel
        .call::<_, ()>(Pattern::Command, &Request::Record(Box::new(old)))
        .expect_err("older lease revived");
    ensure!(
        error
            .to_string()
            .contains("stale or conflicting lease revision"),
        "{error}"
    );
    drop(channel);
    ensure!(peer.wait()?.success());

    assert_eq!(lookup(d, "carol", &root, false)?.candidates.len(), 1);
    Ok(())
}
#[then("an expired isolated-block advertisement disappears from discovery")]
fn expires(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (_, block) = announced_addresses(d)?;
    let next = ok(
        d,
        &[
            "swarm",
            "announce",
            "network",
            "carol",
            "bob/offer.json",
            &block,
            "--block",
            "--ttl",
            "2",
        ],
    )?;
    let (lease, _): (Signed<swarm::tracker::Lease>, usize) = serde_json::from_slice(&next.stdout)?;
    while trust_tests::sharing::now()? < lease.body.until {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(lookup(d, "alice", &block, true)?.candidates.is_empty());
    Ok(())
}
