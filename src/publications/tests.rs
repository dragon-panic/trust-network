use super::*;
use crate::Wallet;
use serde_json::json;

#[test]
fn independent_home_and_signed_editions() -> Result<()> {
    #[derive(Deserialize)]
    struct Vector {
        network: Id,
        home: String,
        inline: Signed<Record>,
        stream: Signed<Record>,
        digest: Address,
        document: Document,
    }
    let v: Vector = serde_json::from_str(include_str!("../../interop/publications.json"))?;
    let owner = v.inline.issuer;
    let address = home(v.network, owner.id);
    assert_eq!(address.to_string(), v.home);
    assert_ne!(address.link.item().collection.collection, owner.id);
    assert!(select(Id::new()?, &v.home).is_err());
    let draft = v.document.prepare(v.network, address.link.item(), 0)?;
    assert_eq!(draft.record, v.inline.body);
    let mut reader = Follow::new(v.network, &v.home)?;
    assert_eq!(
        reader
            .refresh(v.network, owner, &v.inline, |_| panic!())?
            .unwrap()
            .pin
            .digest,
        v.digest
    );
    let saved = reader.clone();
    assert!(
        reader
            .refresh(v.network, owner, &v.stream, |_| Ok(vec![]))
            .is_err()
    );
    assert_eq!(saved, reader);
    assert!(
        reader
            .refresh(v.network, owner, &v.stream, |_| Ok(serde_json::to_vec(
                &v.document
            )?))?
            .unwrap()
            .new_entries
            .is_empty()
    );
    assert!(
        reader
            .refresh(v.network, owner, &v.stream, |_| panic!())?
            .is_none()
    );
    assert!(
        reader
            .refresh(v.network, owner, &v.inline, |_| panic!())
            .is_err()
    );
    Ok(())
}

fn journal(
    form: Form,
    address: &ResourceAddress,
    ids: impl IntoIterator<Item = usize>,
) -> Document {
    let mut entries = vec![];
    for n in ids {
        entries.push(json!({"id":format!("story-{n}"),"references":[{"name":"watch","address":address.to_string()}]}));
    }
    serde_json::from_value(json!({"title":"Field notes","form":form,"entries":entries})).unwrap()
}

fn refresh(
    reader: &mut Follow,
    owner: &Wallet,
    doc: &Document,
    revision: u64,
) -> Result<Selection> {
    let draft = doc.prepare(reader.network, reader.source, revision - 1)?;
    reader
        .refresh(
            reader.network,
            owner.credential(),
            &owner.sign(draft.record)?,
            |_| Ok(draft.stream.unwrap()),
        )?
        .context("missing changed selection")
}

#[test]
fn catch_up_skips_edits_and_counts_only_retained_announcements() -> Result<()> {
    let network = Id::new()?;
    let owner = Wallet::new()?;
    let uri = home(network, owner.id());
    for (form, changes, retained) in [
        (Form::Single, 12, 1),
        (Form::OrderedList, 5, 10),
        (Form::Set, 5, 10),
        (Form::Feed, 30, 30),
        (Form::Feed, 30, 20),
    ] {
        let mut reader = Follow::new(network, &uri.to_string())?;
        let mut doc = journal(form, &uri, [0]);
        refresh(&mut reader, &owner, &doc, 1)?;
        for n in 1..=changes {
            doc = journal(form, &uri, (1..=retained.min(n + 10)).rev());
            if form == Form::Feed {
                doc = journal(form, &uri, (1..=n).rev().take(retained));
            }
            if form == Form::OrderedList {
                doc.entries.rotate_left(n % 10);
            }
            doc.title = format!("Edition {n}");
            let draft = doc.prepare(network, reader.source, n as u64)?;
            owner.sign(draft.record)?;
        }
        let current = refresh(&mut reader, &owner, &doc, changes as u64 + 1)?;
        assert_eq!(current.document.entries.len(), retained);
        assert_eq!(
            current.new_entries.len(),
            if form == Form::Feed { retained } else { 0 }
        );
        if form == Form::Set {
            assert_eq!(current.document.entries[0].id, "story-1");
        }
        if form == Form::OrderedList {
            assert_eq!(current.document, doc);
        }
        let mut resumed: Follow = serde_json::from_slice(&serde_json::to_vec(&reader)?)?;
        doc.entries.reverse();
        doc.entries[0].title = Some("Correction".into());
        assert!(
            refresh(&mut resumed, &owner, &doc, 40)?
                .new_entries
                .is_empty()
        );
        if form == Form::Feed {
            let mut late = doc.entries[0].clone();
            late.date = Some("1990-01-01".into());
            late.id = "backdated".into();
            doc.entries.push(late.clone());
            assert_eq!(
                refresh(&mut resumed, &owner, &doc, 41)?.new_entries,
                ["backdated"]
            );
            doc.entries.push(late);
            assert!(doc.prepare(network, reader.source, 41).is_err());
        }
    }
    Ok(())
}

#[test]
fn a_review_stays_with_the_cut_that_was_watched() -> Result<()> {
    let network = Id::new()?;
    let grower = Wallet::new()?;
    let maria = Wallet::new()?;
    let item = Collection::named(grower.id(), "videos").item(Address::of(b"ditch"));
    let schema = "garden/video/1";
    let address = ResourceAddress {
        network: Some(network),
        link: Link::Address {
            item,
            schema: schema.into(),
        },
    };
    let cut = |revision| {
        grower.sign(Record {
            item,
            schema: schema.into(),
            revision,
            content: Content::Value(vec![revision as u8]),
        })
    };
    let first = cut(1)?;
    let pin = Record::verify(&first, grower.credential(), item, schema)?;
    let reviewed = Review {
        network,
        edition: pin.clone(),
        text: "The ditch at 2:35".into(),
    }
    .sign(&maria)?;
    let mut field = Follow::new(network, &home(network, grower.id()).to_string())?;
    let mut garden = Follow::new(network, &home(network, maria.id()).to_string())?;
    let mut doc = journal(Form::Feed, &address, [1]);
    let direct = refresh(&mut field, &grower, &doc, 1)?;
    let mut recommendations = journal(Form::Feed, &address, [1, 2]);
    for entry in &mut recommendations.entries {
        entry.references[0].review = Some(reviewed.clone());
    }
    let via = refresh(&mut garden, &maria, &recommendations, 1)?;
    let mut reading = Reading::default();
    reading.read.insert(Introduction {
        network,
        source: field.source,
        entry: "story-1".into(),
    });
    let feed = |revision| {
        group(
            network,
            [&direct, &via],
            &reading,
            |link| {
                Ok((
                    grower.credential(),
                    match link {
                        Link::Revision(_) => first.clone(),
                        _ => cut(revision)?,
                    },
                ))
            },
            |_| Ok(maria.credential()),
        )
    };
    let combined = feed(1)?;
    assert_eq!(combined.len(), 1);
    assert_eq!(combined[0].introductions.len(), 3);
    assert_eq!(combined[0].introductions.iter().filter(|e| e.2).count(), 2);
    assert_eq!(combined[0].reviews.len(), 1);
    let changed = feed(2)?;
    assert_eq!(changed.len(), 2);
    assert!(
        changed
            .iter()
            .all(|g| g.reviews.len() == usize::from(g.edition == pin))
    );
    assert_eq!(field.latest(), Some(&direct.pin));
    doc.entries
        .extend(journal(Form::Feed, &address, [2]).entries);
    assert_eq!(
        refresh(&mut field, &grower, &doc, 2)?.new_entries,
        ["story-2"]
    );
    Ok(())
}

#[test]
fn disclosure_limits_and_portable_reading_state() -> Result<()> {
    let network = Id::new()?;
    let owner = Wallet::new()?;
    let root = home(network, owner.id());
    let denied = home(network, Id::new()?);
    let absent = home(network, Id::new()?);
    let mut doc = journal(Form::Feed, &root, [1, 2, 3]);
    doc.entries[1].references[0].address = denied.to_string();
    doc.entries[2].references[0].address = absent.to_string();
    doc.entries[1].tags.push("gardening".into());
    let signed = owner.sign(doc.prepare(network, root.link.item(), 0)?.record)?;
    let visit = |depth, visits, bytes| {
        traverse(
            network,
            root.link.clone(),
            Limits {
                depth,
                visits,
                bytes,
            },
            |link| link != &denied.link,
            |link, _| {
                assert_ne!(link, &denied.link);
                ensure!(link == &root.link, "offline branch");
                Ok((owner.credential(), signed.clone(), vec![]))
            },
        )
    };
    assert_eq!(visit(0, 3, 100000).len(), 1);
    assert_eq!(visit(3, 1, 100000).len(), 1);
    assert!(visit(3, 3, 4)[0].1.is_err());
    let visited = visit(3, 3, 100000);
    assert_eq!(visited.len(), 2);
    assert!(visited[1].1.is_err());
    let mut follow = Follow::new(network, &root.to_string())?;
    let selection = refresh(&mut follow, &owner, &doc, 1)?;
    let pin = selection.pin.clone();
    let mut state = Reading::default();
    state.notes.push((pin.clone(), "private note".into()));
    state.pins.push(pin.clone());
    state.progress.push((pin.clone(), 155));
    let query = View {
        network,
        sources: BTreeSet::from([root.link.item()]),
        tag: Some("gardening".into()),
        unread_only: true,
    };
    let bytes = serde_json::to_vec(&(query, state, follow))?;
    let (view, mut reading, restored): (View, Reading, Follow) = serde_json::from_slice(&bytes)?;
    assert_eq!(restored.latest(), Some(&pin));
    let sources = [selection];
    assert_eq!(view.select(&sources, &reading)[0].document.entries.len(), 1);
    reading.read.insert(Introduction {
        network,
        source: root.link.item(),
        entry: "story-2".into(),
    });
    assert!(
        view.select(&sources, &reading)[0]
            .document
            .entries
            .is_empty()
    );
    let edited = view.curate(
        "Selected".into(),
        vec![(
            "new".into(),
            "Caption".into(),
            Play {
                network,
                edition: pin,
            },
        )],
    )?;
    let public = serde_json::to_string(&edited)?;
    assert!(
        public.contains("Caption")
            && !public.contains("gardening")
            && !public.contains("private note")
    );
    Ok(())
}

#[test]
fn independently_signed_public_evidence_is_bound_to_scope_time_and_challenge() -> Result<()> {
    use crate::public::{Proof, Reliance, credential_key, edition_key};
    #[derive(Deserialize)]
    struct Vector {
        authority: Credential,
        proof: Proof,
        home: String,
        credential_key: Address,
        edition_key: Address,
    }
    let v: Vector = serde_json::from_str(include_str!("../../interop/publications.json"))?;
    let address: ResourceAddress = v.home.parse()?;
    let item = address.link.item();
    assert_eq!(
        credential_key(v.authority.id, item.collection.subject)?,
        v.credential_key
    );
    assert_eq!(edition_key(v.authority.id, item, SCHEMA)?, v.edition_key);
    let check = |policy| v.proof.verify(v.authority, &address.link, policy);
    let pin = check(Reliance::Cached {
        now: 1050,
        max_age: 50,
    })?
    .unwrap();
    assert!(
        check(Reliance::Cached {
            now: 1051,
            max_age: 50
        })
        .is_err()
    );
    assert!(
        check(Reliance::Cached {
            now: 1300,
            max_age: 3000
        })
        .is_err()
    );
    assert!(
        check(Reliance::Fresh {
            now: 1001,
            challenge: Id::new()?
        })
        .is_err()
    );
    check(Reliance::Fresh {
        now: 1001,
        challenge: v.proof.route.body.challenge,
    })?;
    let exact = Link::Revision(pin);
    v.proof.verify(v.authority, &exact, Reliance::Historical)?;
    let counterfeit = Wallet::for_id(v.authority.id)?;
    assert!(
        v.proof
            .verify(counterfeit.credential(), &exact, Reliance::Historical)
            .is_err()
    );
    let mut swapped = v.proof.clone();
    swapped.accepted.as_mut().unwrap().lookup.nonce = Id::new()?;
    assert!(
        swapped
            .verify(v.authority, &exact, Reliance::Historical)
            .is_err()
    );
    Ok(())
}

#[test]
fn a_quiet_publication_can_be_reobserved_after_a_day_without_an_alert() -> Result<()> {
    use crate::public::{Evidence, History, Proof, Scope, WINDOW};
    let vector: serde_json::Value =
        serde_json::from_str(include_str!("../../interop/publications.json"))?;
    let proof: Proof = serde_json::from_value(vector["proof"].clone())?;
    let wallet = |owner: Credential, seed: u8| {
        Wallet::from_json(&serde_json::to_vec(
            &json!({"id":owner.id, "seed":vec![seed;32]}),
        )?)
    };
    let irs = wallet(proof.route.issuer, 5)?;
    let ids = wallet(proof.observation.issuer, 6)?;
    let initial = Evidence::Edition(Box::new(proof.clone()));
    let scope = initial.scope();
    let mut history = History::default();
    let mut follow = Follow::new(irs.id(), vector["home"].as_str().unwrap())?;
    let check = |reader: &mut Follow, evidence: &Proof| {
        reader.refresh_public(
            irs.credential(),
            evidence,
            evidence.observation.body.observed,
            WINDOW,
            |_| unreachable!(),
        )
    };
    history.accept(irs.credential(), &scope, &initial, 1000, WINDOW)?;
    assert_eq!(
        check(&mut follow, &proof)?.unwrap().new_entries,
        ["opening"]
    );
    let day = 1000 + 86401;
    assert!(
        history
            .accept(irs.credential(), &scope, &initial, day, WINDOW)
            .is_err()
    );
    let mut renewed = proof.clone();
    let challenge = Id::new()?;
    let mut route = renewed.route.body;
    route.observed = day;
    route.expires = day + WINDOW;
    route.challenge = challenge;
    renewed.route = irs.sign(route)?;
    let mut observation = renewed.observation.body;
    observation.challenge = challenge;
    observation.observed = day;
    observation.expires = day + WINDOW;
    renewed.observation = ids.sign(observation.clone())?;
    let fresh = Evidence::Edition(Box::new(renewed.clone()));
    assert_ne!(initial.digest()?, fresh.digest()?);
    history.accept(irs.credential(), &scope, &fresh, day, WINDOW)?;
    let before = follow.clone();
    assert!(check(&mut follow, &renewed)?.is_none());
    assert_eq!(before, follow);
    let mut other = observation.item;
    other.collection.subject = Id::new()?;
    for wrong in [
        Scope::Edition(other, SCHEMA.into()),
        Scope::Edition(observation.item, "other/1".into()),
        Scope::Credential(other.collection.subject),
    ] {
        assert!(
            history
                .accept(irs.credential(), &wrong, &fresh, day, WINDOW)
                .is_err()
        );
    }
    // Even a correctly signed decision cannot equivocate at this sequence.
    observation.release = None;
    renewed.accepted = None;
    renewed.observation = ids.sign(observation.clone())?;
    let conflict = Evidence::Edition(Box::new(renewed.clone()));
    conflict.verify(irs.credential(), &scope, day, WINDOW)?;
    assert!(
        history
            .accept(irs.credential(), &scope, &conflict, day, WINDOW)
            .is_err()
    );
    observation.sequence += 1;
    renewed.observation = ids.sign(observation)?;
    assert!(check(&mut follow, &renewed)?.is_none());
    let mut portable: Follow = serde_json::from_slice(&serde_json::to_vec(&follow)?)?;
    let Evidence::Edition(stale) = &fresh else {
        unreachable!()
    };
    assert!(check(&mut portable, stale).is_err());
    history.accept(
        irs.credential(),
        &scope,
        &Evidence::Edition(Box::new(renewed)),
        day,
        WINDOW,
    )?;
    let mut restored: History = serde_json::from_slice(&serde_json::to_vec(&history)?)?;
    assert!(
        restored
            .accept(irs.credential(), &scope, &fresh, day, WINDOW)
            .is_err()
    );
    Ok(())
}

#[test]
fn a_missing_merkle_revision_needs_its_own_acceptance() -> Result<()> {
    use crate::{
        cas,
        public::{Evidence, History, Proof, Release, WINDOW},
        resources::Acceptance,
    };
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../interop/publications.json"))?;
    let base: Proof = serde_json::from_value(fixture["proof"].clone())?;
    let network = base.route.issuer;
    let publisher = Wallet::from_json(&serde_json::to_vec(&json!({
        "id":base.route.body.credential.id,"seed":(0..32).collect::<Vec<_>>()
    }))?)?;
    let host = Wallet::from_json(&serde_json::to_vec(&json!({
        "id":base.observation.issuer.id,"seed":vec![6;32]
    }))?)?;
    let sign = |revision, previous| -> Result<_> {
        let mut proof = base.clone();
        let stored = proof.accepted.as_mut().unwrap();
        let payload = serde_json::to_vec(&fixture["document"])?;
        let (share, _) = cas::merkle::pack(
            payload.as_slice(),
            payload.len() as u64,
            cas::Mode::Small,
            |_, _| Ok(()),
        )?;
        stored.record = publisher.sign(Record {
            revision,
            content: Content::MerkleV1 {
                root: share.root,
                payload: Payload::of(&payload),
                previous,
            },
            ..stored.record.body.clone()
        })?;
        let pin = Record::verify(
            &stored.record,
            publisher.credential(),
            stored.record.body.item,
            SCHEMA,
        )?;
        stored.receipt = host.sign(Acceptance {
            record: pin.digest,
            resolution: stored.resolution.reference()?,
        })?;
        let mut choice = proof.observation.body;
        choice.sequence = revision;
        choice.release = Some(Release {
            pin: pin.clone(),
            material: Some(share),
        });
        proof.observation = host.sign(choice)?;
        Ok((pin, proof))
    };
    let (first, p1) = sign(1, None)?;
    let (second, p2) = sign(2, Some(first.digest))?;
    let (_, p3) = sign(3, Some(second.digest))?;
    let (_, fork) = sign(3, Some(first.digest))?;
    let mut marks = History::default();
    marks.remember_edition(network, &first, &p1)?;
    let accept = |marks: &mut History, proof: Proof| {
        let evidence = Evidence::Edition(Box::new(proof));
        marks.accept(network, &evidence.scope(), &evidence, 1000, WINDOW)
    };
    let gap = accept(&mut marks, p3.clone()).unwrap_err();
    assert!(gap.to_string().contains("history gap"));
    marks.remember_edition(network, &second, &p2)?;
    assert!(accept(&mut marks, fork).is_err());
    accept(&mut marks, p3)?;
    Ok(())
}
