use super::World;
use anyhow::{Context, Result};
use cucumber::{given, then, when};
use lab::Lab;
use std::{fs, sync::Barrier};
use trust_network::{
    Address, Pattern, Signed, Wallet,
    resources::{
        Collection, Content, Definition, Exact, Page, Query, Record, Reply, Request, Stored,
        Submission,
    },
};
use trust_tests::media::{
    Edition, Segment,
    watchlist::{self, Entry},
};

const RATING: &str = "reviews/rating/1";

#[derive(Default)]
pub struct Case {
    pub(super) entries: Vec<Entry>,
    pages: Vec<Page>,
    edits: Vec<Signed<Record>>,
    winner: Option<usize>,
    accepted: Option<Exact>,
    refused: Option<String>,
    advertisements: Vec<Signed<Record>>,
    replacement: Option<Wallet>,
}

fn collection(lab: &Lab) -> Result<Collection> {
    Ok(watchlist::collection(lab.attachment.role("mira")?.id))
}

fn call(lab: &Lab, request: Request) -> Result<Reply> {
    lab.call(
        &lab.wallet("mira")?,
        "ids",
        request.pattern(),
        &request,
        |provider, caller, message| {
            service_host::endpoint::resources(lab, provider, caller, message)
        },
    )
}

pub(super) fn prepare(w: &mut World, revisions: u64) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let target = collection(lab)?;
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
        entries.push(Entry::new(
            &edition,
            owner.credential(),
            Some(title.into()),
        )?);
    }
    let provider = lab.wallet("ids")?;
    lab.session(&owner, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &provider, c)?;
        client.define(Definition {
            metadata: Default::default(),
            collection: target,
            schemas: vec![Entry::SCHEMA.into(), RATING.into()],
        })?;
        for i in 0..revisions {
            entries[0].note = Some(format!("edit {}", i + 1));
            client.submit(1, entries[0].sign(&owner, i)?)?;
        }
        Ok(())
    })?;
    w.resources.entries = entries;
    Ok(())
}

fn submission(lab: &Lab, record: Signed<Record>) -> Result<Request> {
    Ok(Request::Submit(Box::new(Submission {
        provider: lab.attachment.role("ids")?.id,
        assignment_revision: 1,
        expected_revision: record.body.revision - 1,
        record,
    })))
}

fn list(lab: &Lab, after: Option<Address>) -> Result<Page> {
    let provider = lab.wallet("ids")?;
    lab.session(&lab.wallet("mira")?, &provider, "ids/2", |c| {
        service_host::resource_client(lab, &provider, c)?.list(Query {
            linked_to: None,
            collection: collection(lab)?,
            schema: Some(Entry::SCHEMA.into()),
            after,
            limit: 1,
        })
    })
}

#[given("Mira has two watchlist entries and a rating in one collection")]
fn mixed(w: &mut World) -> Result<()> {
    prepare(w, 1)?;
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let rating = owner.sign(Record {
        item: collection(lab)?.item(Address::of(b"rating")),
        schema: RATING.into(),
        revision: 1,
        content: Content::Value(b"5".to_vec()),
    })?;
    call(lab, submission(lab, rating)?)?;
    call(
        lab,
        submission(lab, w.resources.entries[1].sign(&owner, 0)?)?,
    )?;
    Ok(())
}

#[when("she requests watchlist entries one per page")]
fn query(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let first = list(lab, None)?;
    let second = list(lab, Some(first.next.context("expected a second page")?))?;
    assert!(second.next.is_none());
    w.resources.pages = vec![first, second];
    Ok(())
}

#[then("the two pages contain both entries exactly once and no rating")]
fn both(w: &mut World) -> Result<()> {
    let mut found = vec![];
    for page in &w.resources.pages {
        assert_eq!(page.records.len(), 1);
        found.push(Entry::decode(&page.records[0])?);
    }
    assert_eq!(found.len(), 2);
    assert!(
        w.resources
            .entries
            .iter()
            .all(|entry| found.contains(entry))
    );
    Ok(())
}

#[then("each entry verifies against Mira's key and its requested address")]
fn verify(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    for stored in w.resources.pages.iter().flat_map(|p| &p.records) {
        let item = collection(lab)?.item(Entry::decode(stored)?.edition);
        stored.verify(
            lab.attachment.role("network")?,
            lab.attachment.role("ids")?,
            item,
            Entry::SCHEMA,
        )?;
        Record::verify(
            &stored.record,
            lab.attachment.role("mira")?,
            item,
            Entry::SCHEMA,
        )?;
    }
    Ok(())
}

#[given("two signed edits both expect revision 3 of the same entry")]
fn race(w: &mut World) -> Result<()> {
    prepare(w, 3)?;
    let owner = w.lab()?.wallet("mira")?;
    for note in ["Friday", "Sunday"] {
        let mut edit = w.resources.entries[0].clone();
        edit.note = Some(note.into());
        w.resources.edits.push(edit.sign(&owner, 3)?);
    }
    Ok(())
}

#[when("the IDS commits one edit and loses its reply")]
fn lose(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let ready = Barrier::new(2);
    let compete = |edit: &Signed<Record>| -> Result<()> {
        let provider = lab.wallet("ids")?;
        lab.session(&lab.wallet("mira")?, &provider, "ids/2", |c| {
            let frame = c.request(Pattern::Command, &submission(lab, edit.clone())?)?;
            ready.wait();
            let _lost = c.dispatch(&frame, |caller, request| {
                service_host::endpoint::resources(lab, &provider, caller, request)
            })?;
            Ok(())
        })
    };
    let edits = &w.resources.edits;
    let results = std::thread::scope(|scope| {
        let a = scope.spawn(|| compete(&edits[0]));
        let b = compete(&edits[1]);
        [a.join().unwrap(), b]
    });
    let winner = results
        .iter()
        .position(Result::is_ok)
        .context("neither edit committed")?;
    assert!(
        results[1 - winner]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("revision conflict")
    );
    w.resources.winner = Some(winner);
    Ok(())
}

#[when("the client retries both edits after the IDS restarts")]
fn retry(w: &mut World) -> Result<()> {
    let lab = Lab::open(&w.temp.0.join("village"))?;
    let winner = w.resources.winner.unwrap();
    let attempt = |i: usize| call(&lab, submission(&lab, w.resources.edits[i].clone())?);
    let Reply::Committed(exact) = attempt(winner)? else {
        unreachable!()
    };
    w.resources.refused = Some(attempt(1 - winner).unwrap_err().to_string());
    w.resources.accepted = Some(exact);
    w.lab = Some(lab);
    Ok(())
}

fn head(w: &World) -> Result<Stored> {
    let lab = w.lab()?;
    let item = collection(lab)?.item(w.resources.entries[0].edition);
    let Reply::Item {
        metadata: stored, ..
    } = call(lab, Request::Read(item))?
    else {
        unreachable!()
    };
    Ok(*stored)
}

#[then("the winning edit returns its original reference")]
fn original(w: &mut World) -> Result<()> {
    let winner = &w.resources.edits[w.resources.winner.unwrap()];
    let exact = w.resources.accepted.as_ref().unwrap();
    assert_eq!(exact.digest, winner.reference()?);
    exact.verify(&head(w)?.record, w.lab()?.attachment.role("mira")?)
}

#[then("the other edit fails with a revision conflict")]
#[then("the IDS refuses the edit")]
fn conflict(w: &mut World) {
    assert!(
        w.resources
            .refused
            .as_ref()
            .unwrap()
            .contains("revision conflict")
    );
}

#[then("the entry has exactly four revisions")]
fn four(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let target = collection(lab)?;
    assert_eq!(head(w)?.record.body.revision, 4);
    let stream = lab
        .providers
        .join(lab.attachment.role("ids")?.id.to_string())
        .join("collections")
        .join(lab.attachment.role("network")?.storage_key().to_string())
        .join(target.subject.to_string())
        .join(target.collection.to_string());
    let events = fs::read_dir(stream)?.collect::<std::io::Result<Vec<_>>>()?;
    // One definition and four accepted revisions. Neither retry appended an event.
    assert_eq!(
        events
            .iter()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
            .count(),
        5
    );
    Ok(())
}

#[given("Mira signed a removal at revision 5")]
fn removal(w: &mut World) -> Result<()> {
    prepare(w, 4)?;
    let owner = w.lab()?.wallet("mira")?;
    let entry = &w.resources.entries[0];
    w.resources.edits = vec![
        watchlist::remove(&owner, entry.edition, 4)?,
        entry.sign(&owner, 4)?,
    ];
    Ok(())
}

#[given("the IDS committed the removal")]
fn remove(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    call(lab, submission(lab, w.resources.edits[0].clone())?)?;
    Ok(())
}

#[when("an edit expecting revision 4 arrives")]
fn delayed(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    w.resources.refused = Some(
        call(lab, submission(lab, w.resources.edits[1].clone())?)
            .unwrap_err()
            .to_string(),
    );
    Ok(())
}

#[then("a watchlist query omits the removed entry")]
fn absent(w: &mut World) -> Result<()> {
    assert!(list(w.lab()?, None)?.records.is_empty());
    assert!(head(w).is_err());
    Ok(())
}

fn advertise(lab: &Lab, profile: &str, description: &str, expected: u64) -> Result<Signed<Record>> {
    let host = lab.wallet("ids")?;
    let network = lab.wallet("network")?;
    let submission = trust_network::Descriptor {
        profile: profile.into(),
        description: description.into(),
    }
    .submission(&lab.wallet("calculator")?, host.id(), 1, expected)?;
    let record = submission.record.clone();
    identity::IdentityData::at(&lab.providers, host.credential(), network.credential()).publish(
        &host,
        submission,
        |q| lab.directory()?.answer(&network, q),
    )?;
    Ok(record)
}

#[given("a service advertises two profiles alongside its route")]
fn offers(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let first = advertise(lab, "addition/1", "whole numbers", 1)?;
    let second = advertise(lab, "printer/proofs/1", "proofs", 0)?;
    route(lab, "/first", 1)?;
    w.resources.advertisements = vec![first, second];
    Ok(())
}

fn route(lab: &Lab, endpoint: &str, revision: u64) -> Result<()> {
    use trust_network::resolution::{ServiceMethod, ServiceRegistration};
    let owner = lab.wallet("calculator")?;
    let admin = lab.wallet("network")?;
    lab.directory()?.register_service(
        &admin,
        owner.sign(ServiceRegistration {
            network: admin.id(),
            subject: owner.id(),
            profile: "addition/1".into(),
            credential_revision: 1,
            revision,
            methods: vec![ServiceMethod {
                method: "local-fifo/1".into(),
                endpoint: endpoint.into(),
            }],
        })?,
    )?;
    Ok(())
}

#[when("the service publishes a replacement route")]
fn move_route(w: &mut World) -> Result<()> {
    route(w.lab()?, "/second", 2)
}

#[then("a client can retrieve both original signed advertisements and the new route")]
fn visible(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let host = lab.attachment.role("ids")?;
    let actor = lab.attachment.role("calculator")?;
    let ids = identity::IdentityData::at(&lab.providers, host, lab.attachment.role("network")?);
    let lookup = directory::Lookup::new(actor.id, None)?;
    let answer = lab.directory()?.answer(&lab.wallet("network")?, &lookup)?;
    lookup.verify(&answer, lab.attachment.role("network")?)?;
    assert_eq!(answer.body.services[0].body.methods[0].endpoint, "/second");
    for (profile, record) in ["addition/1", "printer/proofs/1"]
        .iter()
        .zip(&w.resources.advertisements)
    {
        let publication = ids.publication(actor.id, profile)?;
        publication.verify(lab.attachment.role("network")?, host, actor.id)?;
        assert_eq!(&publication.stored.record, record);
    }
    Ok(())
}

#[when("Mira rotates her key during a watchlist session and tries the former key")]
fn rotate_open(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let old = lab.wallet("mira")?;
    let new = Wallet::for_id(old.id())?;
    let provider = lab.wallet("ids")?;
    let entry = &w.resources.entries[0];
    lab.session(&old, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &provider, c)?;
        let item = collection(lab)?.item(entry.edition);
        client.read(item, Entry::SCHEMA)?;
        lab.rotate(&old, &new)?;
        let edit = entry.sign(&old, 1)?;
        let failure = client.submit(1, edit.clone()).unwrap_err();
        assert!(failure.to_string().contains("credential changed"));
        lab.session(&new, &provider, "ids/2", |fresh| {
            let mut client = service_host::resource_client(lab, &provider, fresh)?;
            assert!(client.submit(1, edit).is_err());
            Ok(())
        })
    })?;
    w.resources.replacement = Some(new);
    Ok(())
}

#[then("the rejected edit leaves her original entry intact")]
fn intact(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let provider = lab.wallet("ids")?;
    let item = collection(lab)?.item(w.resources.entries[0].edition);
    lab.session(
        w.resources.replacement.as_ref().unwrap(),
        &provider,
        "ids/2",
        |c| {
            let stored =
                service_host::resource_client(lab, &provider, c)?.read(item, Entry::SCHEMA)?;
            assert_eq!(stored.record.body.revision, 1);
            assert_eq!(Entry::decode(&stored)?, w.resources.entries[0]);
            Ok(())
        },
    )
}

#[when("the IDS refuses a fourth revision under its three revision quota")]
fn full(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.wallet("ids")?;
    let admin = lab.wallet("network")?;
    let ids =
        identity::collections::Collections::new(&lab.providers, &provider, admin.credential())
            .with_revision_limit(3);
    let edit = submission(lab, w.resources.entries[0].sign(&owner, 1)?)?;
    let failure = ids
        .handle(owner.credential(), edit, |q| {
            lab.directory()?.answer(&admin, q)
        })
        .unwrap_err();
    assert!(failure.to_string().contains("collection full"));
    Ok(())
}

#[then("the directory still resolves Mira's signing key")]
fn resolves(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    assert_eq!(lab.lookup(&owner, owner.id())?, owner.credential());
    Ok(())
}

#[given("Mira fills a page with maximum-size values")]
fn fill_page(w: &mut World) -> Result<()> {
    use trust_network::resources::{MAX_PAGE, MAX_VALUE_BYTES};
    w.init(false)?;
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.wallet("ids")?;
    let collection = collection(lab)?;
    lab.session(&owner, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &provider, c)?;
        client.define(Definition {
            metadata: Default::default(),
            collection,
            schemas: vec!["example/octet-string/1".into()],
        })?;
        for i in 0..MAX_PAGE {
            let record = owner.sign(Record {
                item: collection.item(Address::of(&[i as u8])),
                schema: "example/octet-string/1".into(),
                revision: 1,
                content: Content::Value(vec![255; MAX_VALUE_BYTES]),
            })?;
            assert!(client.submit(2, record.clone()).is_err());
            client.submit(1, record)?;
        }
        Ok(())
    })
}

#[when("a second process serves the page over a resource circuit")]
fn fetch_page(w: &mut World) -> Result<()> {
    use trust_network::{resource_channel, resources::MAX_PAGE, with_channel};
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let provider = lab.attachment.role("ids")?;
    let network = lab.attachment.role("network")?;
    let command = [
        crate::service_fixture().into(),
        "serve-ids".into(),
        lab.path.clone().into_os_string(),
    ];
    let page = with_channel(&command, network, &owner, provider, "ids/2", |channel| {
        let mut client = resource_channel(network, provider, channel);
        client.list(Query {
            linked_to: None,
            collection: collection(lab)?,
            schema: Some("example/octet-string/1".into()),
            after: None,
            limit: MAX_PAGE,
        })
    })?;
    w.resources.pages.push(page);
    Ok(())
}

#[then("the reader verifies all six complete values")]
fn check_page(w: &mut World) {
    let page = &w.resources.pages[0];
    assert_eq!(page.records.len(), 6);
    assert!(page.next.is_none());
    for stored in &page.records {
        assert_eq!(stored.record.body.content, Content::Value(vec![255; 32768]));
    }
}
