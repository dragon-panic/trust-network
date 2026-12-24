mod binding;
mod trial;
use super::{World, identity_resources::prepare, service_fixture};
use anyhow::{Context, Result, ensure};
use circuit::Circuit;
use cucumber::{given, then, when};
use lab::Lab;
use std::{fs, process::Command};
use trust_network::{
    Address, Id, Signed, Wallet,
    authorization::{Grant, Permission, Revoke, Rights},
    launch::subscription::Subscription,
    resources::{
        Change, Collection, Content, Cursor, Item, Notice, Query, Record, Request, Submission,
        Target,
    },
};
use trust_tests::media::{
    Edition, Segment,
    watchlist::{self, Entry},
};

#[derive(Default)]
pub struct Case {
    trial: Option<Box<trial::Trial>>,
    open: Option<Circuit>,
    cursor: Option<Cursor>,
    subscription: Option<Signed<Grant>>,
    selected: Option<Entry>,
    refused: Option<String>,
}

fn collection(lab: &Lab) -> Result<Collection> {
    Ok(watchlist::collection(lab.attachment.role("mira")?.id))
}
fn first(w: &World) -> Result<Item> {
    Ok(collection(w.lab()?)?.item(w.resources.entries[0].edition))
}
fn issue(lab: &Lab, subject: &str, target: Target, right: Permission) -> Result<Signed<Grant>> {
    lab.wallet("mira")?.sign(Grant {
        issuance: Id::new()?,
        network: lab.attachment.role("network")?,
        subject: lab.attachment.role(subject)?.id.into(),
        service: lab.attachment.role("ids")?.id,
        profile: "ids/2".into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![right]),
        through: u64::MAX,
    })
}
fn accept(lab: &Lab, target: Target, grant: &Signed<Grant>) -> Result<Address> {
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("mira")?, &provider, "ids/2", |c| {
        service_host::resource_client(lab, &provider, c)?.grant(target, grant.clone())
    })
}
fn query(lab: &Lab) -> Result<Query> {
    Ok(Query {
        linked_to: None,
        collection: collection(lab)?,
        schema: None,
        after: None,
        limit: 1,
    })
}
fn denied<T: std::fmt::Debug>(result: Result<T>) {
    assert_eq!(
        result.unwrap_err().to_string(),
        "resource permission denied"
    );
}

#[given("Mira saved two films and granted the player access to one entry")]
fn save(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let mut entries = vec![];
    for title in ["The ferry", "The last bus"] {
        let edition = owner.sign(Edition {
            title: title.into(),
            root: Address::of(title.as_bytes()),
            segments: vec![Segment {
                bytes: 188,
                duration_us: 1_000_000,
            }],
        })?;
        let path = lab.path.join(title);
        fs::write(&path, serde_json::to_vec(&edition)?)?;
        let result = Command::new(service_fixture())
            .arg("watchlist")
            .arg(&lab.path)
            .arg("save")
            .arg(path)
            .args(["--note", title])
            .output()?;
        ensure!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8(result.stdout)?.trim(),
            edition.reference()?.to_string()
        );
        entries.push(Entry::new(
            &edition,
            owner.credential(),
            Some(title.into()),
        )?);
    }
    let result = Command::new(service_fixture())
        .arg("watchlist")
        .arg(&lab.path)
        .args([
            "share",
            &entries[0].edition.to_string(),
            "player",
            &u64::MAX.to_string(),
        ])
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    w.resources.entries = entries;
    Ok(())
}

#[when("the player opens that entry through the SDK")]
fn player(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let result = Command::new(super::record_directory::consumer()?)
        .arg(lab.path.join("attachment.json"))
        .arg(lab.path.join("wallets/player.json"))
        .arg("--watchlist")
        .arg(first(w)?.key.to_string())
        .arg(service_fixture())
        .arg("serve-ids")
        .arg(&lab.path)
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(lab.path.join("entry"), &result.stdout)?;
    w.access.selected = Some(serde_json::from_slice(&result.stdout)?);
    Ok(())
}
#[then("it sees the selected edition and note")]
fn selected(w: &mut World) {
    assert_eq!(w.access.selected.as_ref(), Some(&w.resources.entries[0]));
}
#[then("it cannot list the watchlist, learn its size or start paid playback without a pass")]
fn restricted(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("player")?, &provider, "ids/2", |c| {
        let mut player = service_host::resource_client(lab, &provider, c)?;
        denied(player.list(query(lab)?));
        denied(player.snapshot(Target::Collection(collection(lab)?)));
        for key in [w.resources.entries[1].edition, Address::of(b"missing")] {
            denied(player.read(collection(lab)?.item(key), Entry::SCHEMA));
        }
        Ok(())
    })?;
    let result = Command::new(service_fixture())
        .current_dir(&lab.path)
        .args([
            "play",
            "The ferry",
            "entry",
            "receipts",
            "attachment.json",
            "wallets/player.json",
            "--",
            service_fixture(),
            "serve-ids",
            ".",
        ])
        .output()?;
    assert!(!result.status.success() && result.stdout.is_empty());
    let reason = String::from_utf8(result.stderr)?;
    ensure!(reason.contains("missing field `access`"), "{reason}");
    assert!(!lab.path.join("receipts").exists());
    Ok(())
}

fn subscribe(w: &mut World, read: bool) -> Result<()> {
    prepare(w, 1)?;
    let lab = w.lab()?;
    let target = Target::Collection(collection(lab)?);
    let grant = issue(lab, "society", target, target.subscribe())?;
    accept(lab, target, &grant)?;
    if read {
        accept(lab, target, &issue(lab, "society", target, target.read())?)?;
    }
    let provider = lab.wallet("ids")?;
    let mut open = lab.ncs()?.establish(
        &lab.directory()?,
        &lab.wallet("society")?,
        &provider,
        "ids/2",
    )?;
    let snapshot = service_host::resource_client(lab, &provider, &mut open)?.snapshot(target)?;
    if read {
        let page = snapshot.page.context("missing entries")?;
        assert_eq!(page.records.len(), 1);
        assert_eq!(Entry::decode(&page.records[0])?, w.resources.entries[0]);
    } else {
        assert!(snapshot.page.is_none());
    }
    w.access.open = Some(open);
    w.access.cursor = Some(snapshot.cursor);
    w.access.subscription = Some(grant);
    Ok(())
}
#[given("the society has a watchlist snapshot and its cursor")]
#[given("the society has separate read and subscription grants on an open circuit")]
fn reading(w: &mut World) -> Result<()> {
    subscribe(w, true)
}
#[given("the society may receive notices but cannot read the entries")]
fn notices(w: &mut World) -> Result<()> {
    subscribe(w, false)
}
#[when("Mira edits a note before the society's first poll")]
#[when("Mira updates a private note")]
fn edit(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.wallet("ids")?;
    let mut entry = w.resources.entries[0].clone();
    entry.note = Some("Private Sunday screening".into());
    lab.session(&owner, &provider, "ids/2", |c| {
        service_host::resource_client(lab, &provider, c)?.submit(1, entry.sign(&owner, 1)?)?;
        Ok(())
    })?;
    w.resources.entries[0] = entry;
    Ok(())
}
#[then("polling from the snapshot cursor returns the edit")]
#[then("the society receives the permitted change notice without the note")]
fn changed(w: &mut World) -> Result<()> {
    let item = first(w)?;
    let target = Target::Collection(item.collection);
    let lab = w.lab.as_ref().unwrap();
    let provider = lab.wallet("ids")?;
    let mut client =
        service_host::resource_client(lab, &provider, w.access.open.as_mut().unwrap())?;
    let cursor = w.access.cursor.unwrap();
    let batch = client.poll(target, cursor)?;
    assert_eq!(
        batch.notices,
        vec![Notice {
            item,
            revision: 2,
            change: Change::Replaced
        }]
    );
    assert_eq!(client.poll(target, cursor)?, batch);
    assert!(client.poll(target, batch.cursor)?.notices.is_empty());
    Ok(())
}
#[then("a local stop withholds the queued notice and a fresh watch can poll it again")]
fn local_stop(w: &mut World) -> Result<()> {
    let item = first(w)?;
    let target = Target::Collection(item.collection);
    let lab = w.lab.as_ref().unwrap();
    let provider = lab.wallet("ids")?;
    let mut client =
        service_host::resource_client(lab, &provider, w.access.open.as_mut().unwrap())?;
    let cursor = w.access.cursor.unwrap();
    let mut watch = Subscription::start(&mut client, target, cursor)?;
    let queued = watch.poll()?;
    assert_eq!(watch.stop(), cursor);
    assert!(watch.deliver(queued, |_| panic!("late notice")).is_err());
    assert!(watch.poll().is_err());

    // Resume on the same circuit, with no new grant or remote cancellation.
    let mut resumed = Subscription::start(&mut client, target, cursor)?;
    let reply = resumed.poll()?;
    let mut received = vec![];
    resumed.deliver(reply, |batch| {
        received.extend_from_slice(&batch.notices);
        Ok(())
    })?;
    assert_eq!(
        received,
        [Notice {
            item,
            revision: 2,
            change: Change::Replaced
        }]
    );
    assert_ne!(resumed.stop(), cursor);
    Ok(())
}

#[then("a request for the record body fails")]
fn no_contents(w: &mut World) -> Result<()> {
    let item = first(w)?;
    let lab = w.lab.as_ref().unwrap();
    let provider = lab.wallet("ids")?;
    let mut client =
        service_host::resource_client(lab, &provider, w.access.open.as_mut().unwrap())?;
    denied(client.read(item, Entry::SCHEMA));
    denied(client.list(query(lab)?));
    denied(client.continue_snapshot(
        Target::Collection(item.collection),
        w.access.cursor.unwrap(),
        item.key,
    ));
    Ok(())
}
#[when("Mira withdraws the subscription grant")]
fn withdraw(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.wallet("ids")?;
    let grant = w.access.subscription.as_ref().unwrap().reference()?;
    let withdraw = || {
        lab.session(&owner, &provider, "ids/2", |c| {
            service_host::resource_client(lab, &provider, c)?
                .withdraw(collection(lab)?, owner.sign(Revoke { grant })?)
        })
    };
    let receipt = withdraw()?;
    trust_network::authorization::RevocationReceipt::verify(
        &receipt,
        provider.credential(),
        "ids/2",
        grant,
    )?;
    assert_eq!(withdraw()?, receipt);
    Ok(())
}
#[then("the next poll on that circuit fails")]
fn stopped(w: &mut World) -> Result<()> {
    let lab = w.lab.as_ref().unwrap();
    let provider = lab.wallet("ids")?;
    let mut client =
        service_host::resource_client(lab, &provider, w.access.open.as_mut().unwrap())?;
    let target = Target::Collection(collection(lab)?);
    let cursor = w.access.cursor.unwrap();
    denied(client.poll(target, cursor));
    denied(client.continue_snapshot(target, cursor, Address::of(b"after")));
    assert_eq!(client.list(query(lab)?)?.records.len(), 1);
    Ok(())
}
#[then("after restart the society can still read the list")]
fn restart(w: &mut World) -> Result<()> {
    w.access.open.take().unwrap().close();
    w.lab = Some(Lab::open(&w.temp.0.join("village"))?);
    let lab = w.lab()?;
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("society")?, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &provider, c)?;
        assert_eq!(
            Entry::decode(&client.list(query(lab)?)?.records[0])?,
            w.resources.entries[0]
        );
        Ok(())
    })
}
#[then("replaying the withdrawn grant cannot resume updates")]
fn replay(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let target = Target::Collection(collection(lab)?);
    assert_eq!(
        accept(lab, target, w.access.subscription.as_ref().unwrap())
            .unwrap_err()
            .to_string(),
        "grant withdrawn"
    );
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("society")?, &provider, "ids/2", |c| {
        denied(service_host::resource_client(lab, &provider, c)?.snapshot(target));
        Ok(())
    })
}

#[given("Mira lets a delegate submit watchlist edits")]
fn delegate(w: &mut World) -> Result<()> {
    prepare(w, 1)?;
    let lab = w.lab()?;
    let target = Target::Item(first(w)?);
    accept(lab, target, &issue(lab, "player", target, target.submit())?)?;
    Ok(())
}
#[when("the delegate submits an edit signed only by the delegate")]
fn unsigned(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let delegate = lab.wallet("player")?;
    let mut entry = w.resources.entries[0].clone();
    entry.note = Some("not approved".into());
    let mut body = entry.sign(&delegate, 1)?.body;
    body.item = first(w)?;
    let request = Request::Submit(Box::new(Submission {
        provider: lab.attachment.role("ids")?.id,
        assignment_revision: 1,
        expected_revision: 1,
        record: delegate.sign(body)?,
    }));
    let error = lab
        .call(
            &delegate,
            "ids",
            request.pattern(),
            &request,
            |provider, caller, message| {
                service_host::endpoint::resources(lab, provider, caller, message)
            },
        )
        .unwrap_err();
    w.access.refused = Some(error.to_string());
    Ok(())
}
#[then("the IDS refuses it and the entry revision stays unchanged")]
fn refused(w: &mut World) -> Result<()> {
    assert_eq!(
        w.access.refused.as_deref(),
        Some("unrecognized signer for ids/record/2")
    );
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.wallet("ids")?;
    lab.session(&owner, &provider, "ids/2", |c| {
        let stored =
            service_host::resource_client(lab, &provider, c)?.read(first(w)?, Entry::SCHEMA)?;
        assert_eq!(stored.record.body.revision, 1);
        assert_eq!(Entry::decode(&stored)?, w.resources.entries[0]);
        Ok(())
    })?;
    lab.session(&lab.wallet("player")?, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &provider, c)?;
        denied(client.read(first(w)?, Entry::SCHEMA));
        let approved = w.resources.entries[0].sign(&owner, 1)?;
        assert_eq!(client.submit(1, approved)?.revision, 2);
        assert_eq!(
            client
                .submit(1, w.resources.entries[1].sign(&owner, 0)?)
                .unwrap_err()
                .to_string(),
            "resource permission denied"
        );
        Ok(())
    })
}

const COPY: &str = "records/evidence/1";
#[given("the player has no grant to list the watchlist")]
fn unapproved(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("mira")?, &provider, "ids/2", |c| {
        service_host::resource_client(lab, &provider, c)?.define(
            trust_network::resources::Definition {
                metadata: Default::default(),
                collection: collection(lab)?,
                schemas: vec![Entry::SCHEMA.into(), COPY.into()],
            },
        )
    })?;
    no_list(w)
}
#[when("Mira stores a copy of an unaccepted grant and a proposed credential")]
fn file(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.wallet("ids")?;
    let target = Target::Collection(collection(lab)?);
    let grant = issue(lab, "player", target, target.read())?;
    let proposed = Wallet::for_id(owner.id())?.credential();
    lab.session(&owner, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &provider, c)?;
        for bytes in [serde_json::to_vec(&grant)?, serde_json::to_vec(&proposed)?] {
            let item = target.collection().item(Address::of(&bytes));
            let signed = owner.sign(Record {
                item,
                schema: COPY.into(),
                revision: 1,
                content: Content::Value(bytes),
            })?;
            client.submit(1, signed.clone())?;
            assert_eq!(client.read(item, COPY)?.record, signed);
        }
        Ok(())
    })
}
#[then("the player still cannot list the watchlist")]
fn no_list(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("player")?, &provider, "ids/2", |c| {
        denied(service_host::resource_client(lab, &provider, c)?.list(query(lab)?));
        Ok(())
    })
}
#[then("the IRS still recognizes Mira's existing key")]
fn recognized(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    assert_eq!(lab.directory()?.credential(owner.id())?, owner.credential());
    Ok(())
}
