#[path = "identity_resources/collision.rs"]
mod collision;
#[path = "identity_resources/import.rs"]
mod import;
#[path = "identity_resources/limits.rs"]
mod limits;

use serde::{Deserialize, Serialize};
use trust_network::{
    Address, Credential, Id, Inventory, Result, Signed, Statement, Wallet,
    authorization::{CircuitLimit, LimitRequest, Permission, Scope, ServiceProfile},
    resolution::{KeyHistory, KeyHistoryRequest, Lookup, Resolution},
    resources::{Collection, Content, Exact, MAX_VALUE_BYTES, Record},
};
use trust_tests::media::{Edition, watchlist::Entry};

#[derive(Serialize, Deserialize)]
struct Vectors {
    document: Signed<trust_network::resources::schema::Schema>,
    event: Signed<Record>,
    linked: Signed<Record>,
    assignments: (
        trust_network::resolution::ListAssignments,
        Signed<trust_network::resolution::Assignments>,
    ),
    owner: Credential,
    host: Credential,
    printer: Credential,
    profile: Signed<ServiceProfile>,
    proof_scope: Scope,
    proof_item_scope: Scope,
    collection_scope: Scope,
    restricted: Signed<trust_network::Connect>,
    restricted_reference: Address,
    observe: LimitRequest,
    accepted: std::result::Result<LimitRequest, String>,
    editions: LimitRequest,
    edition: Signed<Edition>,
    entry: Signed<Record>,
    pin: Signed<Record>,
    removal: Signed<Record>,
    removal_reference: Address,
    filing: Signed<Record>,
    filing_reference: Address,
    network: Credential,
    key_answer: (Lookup, Signed<Resolution>),
    key_history: (KeyHistoryRequest, Signed<KeyHistory>, Credential),
    statuses: [Signed<trust_network::resolution::SubjectStatus>; 3],
    collection_answer: (Lookup, Signed<Resolution>),
}

const EXAMPLES: &[u8] = include_bytes!("../../interop/identity_resources.json");

fn value(record: &Signed<Record>) -> &[u8] {
    let Content::Value(bytes) = &record.body.content else {
        panic!("expected inline value")
    };
    bytes
}

#[test]
fn python_and_sdk_agree_on_restricted_openings_and_accepted_limits() -> Result<()> {
    use trust_network::{profiles, resources::Target};
    let v: Vectors = serde_json::from_slice(EXAMPLES)?;
    let mut introduction = v.restricted;
    introduction.verify(v.owner)?;
    assert_eq!(introduction.reference()?, v.restricted_reference);
    assert_eq!(introduction.body.network, v.network);
    assert_eq!(introduction.body.service, v.host);
    assert_eq!(introduction.body.service_profile, profiles::IDS);
    assert_eq!(introduction.body.profile, protocol::RESTRICTED_PROFILE);
    assert!(introduction.body.supported());
    introduction.body.profile = protocol::PROFILE.into();
    assert!(introduction.verify(v.owner).is_err());

    let notes = v.entry.body.item.collection;
    let target = Target::Collection(notes);
    let mut observe = CircuitLimit {
        capabilities: vec![
            (target.subscribe(), notes.scope()?),
            (target.read(), notes.scope()?),
        ],
    };
    assert_eq!(v.observe.validate(profiles::IDS)?, observe);
    assert_eq!(v.observe, LimitRequest::new(profiles::IDS, &observe)?);
    assert_eq!(v.accepted, Ok(v.observe.clone()));
    observe.capabilities.reverse();
    assert_ne!(v.observe, LimitRequest::new(profiles::IDS, &observe)?);

    let editions = CircuitLimit {
        capabilities: vec![(
            Permission::Subscribe(profiles::PUBLISHED.into()),
            Scope::Id("Collection".into(), notes.collection),
        )],
    };
    assert_eq!(v.editions.validate(profiles::COLLECTION)?, editions);
    assert_eq!(
        v.editions,
        LimitRequest::new(profiles::COLLECTION, &editions)?
    );
    assert!(v.editions.validate(profiles::IDS).is_err());
    Ok(())
}

#[test]
fn python_and_sdk_agree_on_envelopes_signatures_and_scopes() -> Result<()> {
    let python = std::process::Command::new("python3")
        .arg("../interop/identity_resources.py")
        .output()?;
    assert!(
        python.status.success(),
        "{}",
        String::from_utf8_lossy(&python.stderr)
    );
    assert_eq!(python.stdout, EXAMPLES);
    let v: Vectors = serde_json::from_slice(EXAMPLES)?;
    assert_eq!(
        serde_json::to_vec(&v)?,
        EXAMPLES.strip_suffix(b"\n").unwrap()
    );
    v.document.verify(v.printer)?;
    v.event.verify(v.owner)?;
    Record::verify(&v.linked, v.owner, v.linked.body.item, "journal/note/1")?;
    let targets = v.linked.body.content.links().collect::<Vec<_>>();
    assert_eq!(targets[0].1.item(), v.entry.body.item);
    assert_eq!(targets[1].1.item(), v.event.body.item);
    trust_network::resources::schema::Schema::check(&v.document, &v.event.body)?;
    v.assignments
        .0
        .verify(&v.assignments.1, v.network, v.owner)?;
    let (request, history, recovered) = &v.key_history;
    assert_eq!(request.verify(history, v.network, *recovered)?, 3);
    assert_eq!(history.body.changes[0].possession.issuer, v.owner);
    assert_eq!(history.body.changes[1].approval.issuer, v.network);
    assert!(request.verify(history, v.network, v.owner).is_err());
    use trust_network::resolution::Participation::{Active, Expelled, Suspended};
    for (i, status) in [Suspended, Active, Expelled].into_iter().enumerate() {
        let decision = &v.statuses[i];
        decision.verify(v.network)?;
        assert_eq!(decision.body.subject, v.owner.id);
        assert_eq!(decision.body.revision, (i + 1) as u64);
        assert_eq!(decision.body.status, status);
    }
    v.profile.verify(v.printer)?;
    v.profile.body.validate()?;
    let key = Address::of(b"first proof");
    let definition = &v.profile.body.resources[0];
    assert_eq!(definition.raw_scope(b"first proof")?, v.proof_scope);
    let collection = v.entry.body.item.collection;
    assert_eq!(collection.scope()?, v.collection_scope);
    assert_eq!(collection.item(key).scope()?, v.proof_item_scope);

    let watch = collection.item(Address::of(b"watch later"));
    let entry = Entry::new(&v.edition, v.printer, Some("Watch on Sunday".into()))?;
    assert_eq!(serde_json::to_vec(&entry)?, value(&v.entry));
    let pin = Record::verify(&v.entry, v.owner, watch, Entry::SCHEMA)?;
    Record::verify(
        &v.pin,
        v.owner,
        collection.item(Address::of(b"bookmark")),
        "ids/exact/1",
    )?;
    assert_eq!(serde_json::to_vec(&pin)?, value(&v.pin));
    pin.verify(&v.entry, v.owner)?;
    assert!(pin.verify(&v.removal, v.owner).is_err());
    assert_eq!(v.removal.body.content, Content::Removed);
    assert_eq!(
        Record::verify(&v.removal, v.owner, watch, Entry::SCHEMA)?.digest,
        v.removal_reference
    );
    let inventory: Signed<Inventory> = serde_json::from_slice(value(&v.filing))?;
    inventory.verify(v.host)?;
    assert_eq!(
        Record::verify(
            &v.filing,
            v.owner,
            collection.item(inventory.reference()?),
            Inventory::SCHEMA
        )?
        .digest,
        v.filing_reference
    );

    // Resign the examples with the public fixture seed to compare the exact signing input.
    let owner = Wallet::from_json(&serde_json::to_vec(&serde_json::json!({
        "id": v.owner.id, "seed": (0u8..32).collect::<Vec<_>>()
    }))?)?;
    for record in [v.entry, v.pin, v.removal, v.filing] {
        assert_eq!(owner.sign(record.body.clone())?, record);
    }
    Ok(())
}

#[test]
fn answers_bind_a_fresh_request_and_only_one_requested_assignment() -> Result<()> {
    let v: Vectors = serde_json::from_slice(EXAMPLES)?;
    let expected =
        trust_network::ConnectionMethod::routed("016639c7-e80b-4c39-b135-a68029375a10".parse()?);
    for (request, reply) in [v.key_answer, v.collection_answer] {
        request.verify(&reply, v.network)?;
        let fresh = Lookup::new(request.subject, request.collection)?;
        assert!(fresh.verify(&reply, v.network).is_err());
        assert!(request.verify(&reply, v.host).is_err());
        assert_eq!(reply.body.credential, v.owner);
        assert_eq!(reply.body.credential_revision, 2);
        if let Some(placement) = &reply.body.assignment {
            let wire = &placement.locator.access_point;
            assert_eq!(wire, &expected.locator()?);
            assert_eq!(trust_network::ConnectionMethod::decode(wire)?, expected);
        } else {
            let methods = &reply.body.services[0].body.methods;
            assert_eq!(methods[0].method, "local-fifo/1");
            assert_eq!(methods[1].method, expected.method);
            assert_eq!(methods[1].endpoint, expected.endpoint);
        }
        assert_eq!(
            reply.body.assignment.map(|a| a.revision),
            request.collection.map(|_| 7)
        );
    }
    Ok(())
}

#[test]
fn reject_substituted_addresses_issuers_schemas_and_oversized_values() -> Result<()> {
    let v: Vectors = serde_json::from_slice(EXAMPLES)?;
    let owner = Wallet::new()?;
    let item = v.entry.body.item;
    let other = Collection {
        collection: Id::new()?,
        ..item.collection
    };
    assert!(Record::verify(&v.entry, v.owner, other.item(item.key), Entry::SCHEMA).is_err());
    assert!(Record::verify(&v.entry, v.owner, item, Inventory::SCHEMA).is_err());
    assert!(
        Record::verify(
            &owner.sign(v.entry.body.clone())?,
            owner.credential(),
            item,
            Entry::SCHEMA
        )
        .is_err()
    );
    assert!(
        Record::verify(
            &v.entry,
            Wallet::for_id(v.owner.id)?.credential(),
            item,
            Entry::SCHEMA
        )
        .is_err()
    );
    let mut unsigned = v.entry.clone();
    unsigned.signature.clear();
    assert!(Record::verify(&unsigned, v.owner, item, Entry::SCHEMA).is_err());
    let mut body = v.entry.body;
    body.item.collection.subject = owner.id();
    let verify = |body: Record| -> Result<Exact> {
        Record::verify(
            &owner.sign(body.clone())?,
            owner.credential(),
            body.item,
            &body.schema,
        )
    };
    body.content = Content::Value(vec![0; MAX_VALUE_BYTES]);
    verify(body.clone())?;
    body.content = Content::Value(vec![0; MAX_VALUE_BYTES + 1]);
    assert!(verify(body.clone()).is_err());
    body.content = Content::Digest(Address::of(b"external"));
    verify(body.clone())?;
    body.schema = "watchlist/0".into();
    assert!(verify(body.clone()).is_err());
    body.schema = Entry::SCHEMA.into();
    body.revision = 0;
    assert!(verify(body.clone()).is_err());
    let mut unknown = serde_json::to_value(body)?;
    unknown["unsigned"] = true.into();
    assert!(serde_json::from_value::<Record>(unknown).is_err());
    Ok(())
}

#[test]
fn a_key_change_needs_approval_and_possession_for_the_same_network_and_revision() -> Result<()> {
    use trust_network::resolution::{ChangeProof, KeyChange};

    let network = Id::new()?;
    let old = Wallet::new()?;
    let next = Wallet::for_id(old.id())?;
    let recovery = Wallet::new()?;
    let change = KeyChange {
        network,
        previous: old.credential(),
        next: next.credential(),
        expected_revision: 3,
    };
    let verify = |approval, possession| {
        ChangeProof {
            approval,
            possession,
        }
        .verify(network, old.credential(), 3, recovery.credential())
    };
    for approver in [&old, &recovery] {
        assert_eq!(
            verify(approver.sign(change.clone())?, next.sign(change.clone())?)?,
            next.credential()
        );
        assert!(verify(approver.sign(change.clone())?, old.sign(change.clone())?).is_err());
    }
    assert!(verify(next.sign(change.clone())?, next.sign(change.clone())?).is_err());
    for other in [
        KeyChange {
            network: Id::new()?,
            ..change.clone()
        },
        KeyChange {
            expected_revision: 2,
            ..change.clone()
        },
        KeyChange {
            next: Wallet::new()?.credential(),
            ..change.clone()
        },
    ] {
        assert!(verify(old.sign(other.clone())?, next.sign(change.clone())?).is_err());
        assert!(verify(old.sign(other.clone())?, next.sign(other)?).is_err());
    }
    Ok(())
}

#[test]
fn snapshot_pages_and_notices_follow_only_the_selected_history() -> Result<()> {
    use trust_network::resources::{Change, Definition, MAX_PAGE, Target};
    let path = std::env::temp_dir().join(format!("trust-feed-{}", Id::new()?));
    let lab = lab::Lab::initialize(&path, false)?;
    let owner = lab.wallet("mira")?;
    let host = lab.wallet("ids")?;
    let list = Collection::named(owner.id(), "media/watchlist/1");
    let all = Target::Collection(list);
    let schema = "notes/plain/1";
    let mut keys: Vec<_> = (0..=MAX_PAGE)
        .map(|n| Address::of(&n.to_be_bytes()))
        .collect();
    keys.sort();
    let first = list.item(keys[0]);
    let last = list.item(keys[MAX_PAGE]);
    let one = Target::Item(last);
    let value = |item, revision| {
        owner.sign(Record {
            item,
            revision,
            schema: schema.into(),
            content: Content::Value(vec![revision as u8]),
        })
    };
    let cursor = lab.session(&owner, &host, "ids/2", |c| {
        let mut client = service_host::resource_client(&lab, &host, c)?;
        client.define(Definition {
            metadata: Default::default(),
            collection: list,
            schemas: vec![schema.into()],
        })?;
        for key in keys {
            client.submit(1, value(list.item(key), 1)?)?;
        }
        let snapshot = client.snapshot(all)?;
        let observed = client.snapshot(one)?;
        let after = snapshot.page.unwrap().next.unwrap();
        client.submit(1, value(first, 2)?)?;
        assert_eq!(client.poll(one, observed.cursor)?.cursor, observed.cursor);
        assert!(client.poll(all, observed.cursor).is_err());
        client.submit(
            1,
            owner.sign(Record {
                item: last,
                schema: schema.into(),
                revision: 2,
                content: Content::Removed,
            })?,
        )?;
        let page = client.continue_snapshot(all, snapshot.cursor, after)?;
        assert_eq!(page.records.len(), 1);
        assert_eq!(page.records[0].record, value(last, 1)?);
        assert!(client.snapshot(one)?.page.unwrap().records.is_empty());
        let notices = client.poll(one, observed.cursor)?.notices;
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].change, Change::Removed);
        Ok(snapshot.cursor)
    })?;
    let lab = lab::Lab::open(&path)?;
    lab.session(&owner, &host, "ids/2", |c| {
        let mut client = service_host::resource_client(&lab, &host, c)?;
        let notices = client.poll(all, cursor)?.notices;
        assert_eq!(notices[0].item, first);
        assert_eq!(notices[1].item, last);
        for revision in 3..=64 {
            client.submit(1, value(first, revision)?)?;
        }
        let full = client.poll(all, cursor)?;
        assert_eq!(full.notices.len(), MAX_PAGE);
        assert_eq!(
            client.poll(all, full.cursor)?.notices[0].revision,
            MAX_PAGE as u64 + 1
        );
        client.submit(1, value(first, 65)?)?;
        assert!(
            client
                .poll(all, cursor)
                .unwrap_err()
                .to_string()
                .contains("expired cursor")
        );
        let fresh = client.snapshot(all)?;
        assert_eq!(fresh.page.unwrap().records[0].record.body.revision, 65);
        Ok(())
    })?;
    std::fs::remove_dir_all(path)?;
    Ok(())
}

#[test]
fn authorized_feed_continues_after_recovery_without_resigning_old_values() -> Result<()> {
    use trust_network::{
        authorization::{Grant, Rights},
        resolution::{ChangeProof, KeyChange},
        resources::{Definition, Target},
    };
    let path = std::env::temp_dir().join(format!("trust-recovery-{}", Id::new()?));
    let lab = lab::Lab::initialize(&path, false)?;
    let admin = lab.wallet("network")?;
    let old = lab.wallet("mira")?;
    let new = Wallet::for_id(old.id())?;
    let society = lab.wallet("society")?;
    let provider = lab.wallet("ids")?;
    let collection = Collection::named(old.id(), "media/watchlist/1");
    let item = collection.item(Address::of(b"Friday"));
    let target = Target::Item(item);
    let schema = "notes/text/1";
    let record = |revision| Record {
        item,
        schema: schema.into(),
        revision,
        content: Content::Value(vec![revision as u8]),
    };
    let signed = old.sign(record(1))?;
    lab.session(&old, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(&lab, &provider, c)?;
        client.define(Definition {
            metadata: Default::default(),
            collection,
            schemas: vec![schema.into()],
        })?;
        client.submit(1, signed.clone())?;
        client.grant(
            target,
            old.sign(Grant {
                issuance: Id::new()?,
                service: provider.id(),
                subject: society.id().into(),
                network: admin.credential(),
                profile: "ids/2".into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read(), target.subscribe()]),
                through: u64::MAX,
            })?,
        )?;
        Ok(())
    })?;
    lab.session(&society, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(&lab, &provider, c)?;
        let snapshot = client.snapshot(target)?;
        let change = KeyChange {
            network: admin.id(),
            previous: old.credential(),
            next: new.credential(),
            expected_revision: 1,
        };
        lab.directory()?.change(
            &admin,
            ChangeProof {
                approval: admin.sign(change.clone())?,
                possession: new.sign(change)?,
            },
        )?;
        assert_eq!(client.read(item, schema)?.record, signed);
        lab.session(&new, &provider, "ids/2", |c| {
            service_host::resource_client(&lab, &provider, c)?.submit(1, new.sign(record(2))?)?;
            Ok(())
        })?;
        let batch = client.poll(target, snapshot.cursor)?;
        assert_eq!(batch.notices.len(), 1);
        assert_eq!(batch.notices[0].revision, 2);
        client.read(item, schema)?.record.verify(new.credential())
    })?;
    std::fs::remove_dir_all(path)?;
    Ok(())
}

#[test]
fn release_retries_recover_the_original_proof_without_refreshing_it() -> Result<()> {
    use protocol::resources::{Definition, Link, Reply, Request};
    use trust_network::public::{Change, Disclosure, Proof, Query, Release, Reliance};

    let path = std::env::temp_dir().join(format!("trust-release-{}", Id::new()?));
    let lab = lab::Lab::initialize(&path, false)?;
    let admin = lab.wallet("network")?;
    let owner = lab.wallet("mira")?;
    let reader = lab.wallet("society")?;
    let provider = lab.wallet("ids")?;
    let collection = Collection::named(owner.id(), "media/watchlist/1");
    let item = collection.item(Address::of(b"Friday"));
    let schema = "notes/text/1";
    let pin = lab.session(&owner, &provider, "ids/2", |c| {
        let mut client = service_host::resource_client(&lab, &provider, c)?;
        client.define(Definition {
            metadata: Default::default(),
            collection,
            schemas: vec![schema.into()],
        })?;
        client.submit(
            1,
            owner.sign(Record {
                item,
                schema: schema.into(),
                revision: 1,
                content: Content::Value(vec![1]),
            })?,
        )
    })?;
    let lookup = || Lookup::new(owner.id(), Some(collection.collection));
    let assignment = lab
        .directory()?
        .answer(&admin, &lookup()?)?
        .body
        .assignment
        .unwrap();
    lab.directory()?.disclose(
        &admin,
        owner.credential(),
        Disclosure {
            collection,
            assignment,
            challenge: Id::new()?,
        },
    )?;
    let call = |actor: &Wallet, request: Request| -> Result<Proof> {
        let lab = lab::Lab::open(&path)?;
        let reply = lab.call(actor, "ids", request.pattern(), &request, |s, c, req| {
            service_host::endpoint::resources(&lab, s, c, req)
        })?;
        let Reply::Public(proof) = reply else {
            anyhow::bail!("missing proof")
        };
        Ok(*proof)
    };
    let route = || lab.directory()?.observe(&admin, &lookup()?);
    let change = |expected, release| -> Result<Change> {
        Ok(Change {
            item,
            schema: schema.into(),
            route: route()?,
            expected,
            release,
        })
    };
    let decide = |actor: &Wallet, expected, release| -> Result<Proof> {
        let change = change(expected, release)?;
        let proof = call(actor, Request::Release(Box::new(change.clone())))?;
        proof.verify_change(admin.credential(), &change)?;
        Ok(proof)
    };
    let release = Some(Release {
        pin,
        material: None,
    });
    // Capture the service result for comparison and drop the reply frame.
    let mut committed = None;
    lab.session(&owner, &provider, "ids/2", |c| {
        let first = Request::Release(Box::new(change(0, release.clone())?));
        let frame = c.request(first.pattern(), &first)?;
        let _lost = c.dispatch(&frame, |caller, request| {
            let reply = service_host::endpoint::resources(&lab, &provider, caller, request)?;
            if let Reply::Public(proof) = &reply {
                committed = Some(*proof.clone());
            }
            Ok(reply)
        })?;
        Ok(())
    })?;
    let original = committed.expect("missing original proof");
    let suspended = decide(&owner, 1, None)?;
    let journal = lab
        .providers
        .join(provider.id().to_string())
        .join("collections")
        .join(admin.credential().storage_key().to_string())
        .join(owner.id().to_string())
        .join(collection.collection.to_string());
    let revisions = || -> Result<usize> {
        let entries = journal.read_dir()?.collect::<std::io::Result<Vec<_>>>()?;
        Ok(entries
            .iter()
            .filter(|e| e.path().extension().is_some_and(|e| e == "json"))
            .count())
    };
    let count = revisions()?;
    let replacement = Wallet::for_id(owner.id())?;
    lab.rotate(&owner, &replacement)?;
    assert!(decide(&owner, 0, release.clone()).is_err());
    assert!(decide(&reader, 0, release.clone()).is_err());
    assert!(decide(&replacement, 0, None).is_err());
    assert!(decide(&replacement, 1, release.clone()).is_err());
    let gate = std::sync::Barrier::new(2);
    let retry = || {
        gate.wait();
        decide(&replacement, 0, release.clone())
    };
    std::thread::scope(|scope| -> Result<()> {
        let other = scope.spawn(retry);
        assert_eq!(retry()?, original);
        assert_eq!(other.join().unwrap()?, original);
        Ok(())
    })?;
    let observe = || -> Result<Proof> {
        let query = Query {
            item,
            schema: schema.into(),
            route: route()?,
        };
        let challenge = query.route.body.challenge;
        let target = Link::Address {
            item,
            schema: schema.into(),
        };
        let current = call(&reader, Request::Public(Box::new(query)))?;
        let policy = Reliance::Fresh {
            now: types::now()?,
            challenge,
        };
        current.verify(admin.credential(), &target, policy)?;
        assert!(
            original
                .verify(admin.credential(), &target, policy)
                .is_err()
        );
        Ok(current)
    };
    let current = observe()?;
    assert_eq!(current.observation.body.sequence, 2);
    assert!(current.accepted.is_none());
    assert_eq!(revisions()?, count);
    decide(&replacement, 2, release)?;
    assert_eq!(decide(&replacement, 1, None)?, suspended);
    let current = observe()?;
    assert_eq!(current.observation.body.sequence, 3);
    assert_eq!(current.accepted, original.accepted);
    assert_eq!(revisions()?, count + 1);
    std::fs::remove_dir_all(path)?;
    Ok(())
}

#[test]
fn python_and_sdk_agree_on_the_attachment_and_its_scope() -> Result<()> {
    use client::{
        direct::{Published, ReaderAccess},
        invitation::Invitation,
    };
    #[derive(Serialize, Deserialize)]
    struct Example {
        invitation: Invitation,
        fingerprint: Address,
        access: Signed<ReaderAccess>,
    }
    let bytes = include_bytes!("../../interop/attachment.json");
    let python = std::process::Command::new("python3")
        .arg("../interop/attachment.py")
        .output()?;
    assert!(python.status.success());
    assert_eq!(python.stdout, bytes);
    let example: Example = serde_json::from_slice(bytes)?;
    assert_eq!(
        serde_json::to_vec(&example)?,
        bytes.strip_suffix(b"\n").unwrap()
    );
    let link = example.invitation.link()?;
    let invite = Invitation::parse(&link)?;
    assert_eq!(invite.fingerprint()?, example.fingerprint);
    assert!(Invitation::parse(&link.replacen("join:2", "join:1", 1)).is_err());
    let contact = invite.contact.as_ref().unwrap();
    Published::check(contact, invite.issuer, 110)?;
    assert!(Published::check(contact, invite.issuer, 200).is_err());
    let grant = &example.access;
    assert_eq!(grant.body.contact, contact.reference()?);
    let storage = contact.body.storage.binding.issuer;
    let peer = Address::of(b"reader certificate");
    let check = |network, ids, key, now| ReaderAccess::check(grant, network, ids, key, now);
    check(invite.issuer, storage, peer, 110)?;
    assert!(check(invite.issuer, storage, peer, 109).is_err());
    assert!(check(invite.issuer, storage, peer, 200).is_err());
    assert!(check(invite.issuer, storage, Address::of(b"other"), 110).is_err());
    assert!(check(invite.issuer, invite.issuer, peer, 110).is_err());
    assert!(check(storage, storage, peer, 110).is_err());
    Ok(())
}

#[test]
fn python_and_rust_verify_the_same_grant_installation_and_bill() -> Result<()> {
    use transit::{
        FinalUsage,
        budget::Delegation,
        carrier::{Allocation, Installation},
    };
    #[derive(Serialize, Deserialize)]
    struct Records {
        delegation: Signed<Delegation>,
        grant: Signed<Allocation>,
        installed: Signed<Installation>,
        reading: Signed<FinalUsage>,
    }
    let bytes = include_bytes!("../../interop/transit.json");
    let python = std::process::Command::new("python3")
        .arg("../interop/transit.py")
        .output()?;
    assert!(python.status.success());
    assert_eq!(python.stdout, bytes);
    let records: Records = serde_json::from_slice(bytes)?;
    assert_eq!(
        serde_json::to_vec(&records)?,
        bytes.strip_suffix(b"\n").unwrap()
    );
    let Records {
        delegation,
        grant,
        installed,
        reading,
    } = records;
    let provider = delegation.body.providers[0];
    delegation.verify(delegation.issuer)?;
    grant.verify(provider)?;
    let commitment = &grant.body.commitment;
    commitment.verify(delegation.issuer)?;
    let order = &commitment.body.order;
    order.offer.verify(provider)?;
    order.purchase.verify(delegation.body.buyers[0])?;
    assert_eq!(order.purchase.body.offer, order.offer.reference()?);
    assert_eq!(order.purchase.body.delegation, delegation.reference()?);
    assert_eq!(
        order.offer.body.charge(order.purchase.body.bytes)?,
        delegation.body.max_nanocents
    );
    installed.verify(provider)?;
    installed.body.instruction.verify(grant.body.manager)?;
    assert_eq!(
        installed.body.instruction.body.allocation,
        grant.reference()?
    );
    reading.verify(provider)?;
    assert_eq!(reading.body.acceptance, order.purchase.reference()?);
    assert_eq!(order.offer.body.charge(reading.body.bytes)?, 15_000_000_000);
    let mut changed = reading;
    changed.body.bytes += 1;
    assert!(changed.verify(provider).is_err());
    Ok(())
}
