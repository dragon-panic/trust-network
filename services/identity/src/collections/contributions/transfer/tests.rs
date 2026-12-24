use super::*;
use protocol::{
    authorization::Rights,
    contributions::limit,
    resolution::Locator,
    resources::{Content, Record},
};

#[test]
fn one_frozen_view_survives_staging_interruption_and_lost_import_reply() -> Result<()> {
    exercise_move(History::Original)
}

#[test]
fn retiring_every_batch_preserves_the_cutoff_and_the_original_receipt() -> Result<()> {
    exercise_move(History::Gap)
}

#[test]
fn a_substituted_summary_cannot_follow_the_saved_checkpoint() -> Result<()> {
    exercise_move(History::Summary)
}

#[derive(PartialEq, Eq)]
enum History {
    Original,
    Gap,
    Summary,
}

fn exercise_move(history: History) -> Result<()> {
    let retire = history != History::Original;
    let root = std::env::temp_dir().join(format!("handoff-{}", Id::new()?));
    let network = Wallet::new()?;
    let owner = Wallet::new()?;
    let phone = Wallet::new()?;
    let old = Wallet::new()?;
    let next = Wallet::new()?;
    let collection = Collection::named(owner.id(), "weather");
    let locator = |ids: &Wallet| Locator {
        ids: ids.credential(),
        access_point: "local".into(),
    };
    let initial = Assignment {
        collection: collection.collection,
        locator: locator(&old),
        revision: 1,
    };
    let final_assignment = Assignment {
        locator: locator(&next),
        revision: 2,
        ..initial.clone()
    };
    let answer = |lookup: &Lookup, current: &Assignment| {
        network.sign(Resolution {
            request: lookup.reference()?,
            credential: owner.credential(),
            credential_revision: 1,
            assignment: Some(current.clone()),
            service_revision: 0,
            services: vec![],
        })
    };
    let before = |lookup: &Lookup| answer(lookup, &initial);
    let after = |lookup: &Lookup| answer(lookup, &final_assignment);
    let source = route(network.id(), collection, &initial);
    let destination = route(network.id(), collection, &final_assignment);
    let rights = limit(
        collection,
        &[
            "DefineLog",
            "GrantStream",
            "Append",
            "FreezeLog",
            "ChangePolicy",
            "SetRetention",
            "RetireBatches",
            "PrepareSummary",
            "ShareLog",
            "ReadBatches",
        ],
    )?;
    let ids = Collections::new(&root, &old, network.credential()).with_limit(&rights);
    let reopen = || Collections::new(&root, &next, network.credential()).with_limit(&rights);
    let change = |route, action| -> Result<_> {
        Ok(Request::Change(Box::new(owner.sign(Change {
            route,
            action,
            id: Id::new()?,
        })?)))
    };
    let policy = Policy {
        schema: "weather/rain/1".into(),
        capacity: 2,
        retry_seconds: 600,
    };
    let apply =
        |action| ids.handle_contribution(owner.credential(), change(source, action)?, before);
    apply(Action::Define(policy.clone()))?;
    assert!(ids.export_contributions(collection, before).is_err());
    let read = |route| Request::Read {
        route,
        stream: None,
        after: None,
        through: None,
        limit: 1,
    };
    apply(Action::Share {
        grant: Box::new(owner.sign(Grant {
            issuance: Id::new()?,
            network: network.credential(),
            subject: phone.id().into(),
            service: old.id(),
            profile: profiles::CONTRIBUTIONS.into(),
            scope: collection.scope()?,
            rights: Rights::Direct(vec![read(source).permission()]),
            through: types::now()? + 600,
        })?),
        stream: None,
    })?;
    ids.handle_contribution(phone.credential(), read(source), before)?;
    let authorize = |value| -> Result<_> {
        let stream = Id::new()?;
        let grant = owner.sign(Grant {
            issuance: Id::new()?,
            network: network.credential(),
            subject: phone.id().into(),
            service: old.id(),
            profile: profiles::CONTRIBUTIONS.into(),
            scope: collection.scope()?,
            rights: Rights::Direct(vec![Permission::Command("Append".into())]),
            through: types::now()? + 600,
        })?;
        let reference = grant.reference()?;
        apply(Action::Grant {
            grant: Box::new(grant),
            terms: Terms {
                stream,
                bytes: 40,
                per_minute: 3,
            },
        })?;
        owner.sign(Batch {
            route: source,
            grant: reference,
            stream,
            sequence: 1,
            records: vec![owner.sign(Record {
                item: Batch::item(source, stream, 1, 0)?,
                revision: 1,
                schema: policy.schema.clone(),
                content: Content::Value(vec![value]),
            })?],
        })
    };
    let batch = authorize(7)?;
    let reference = batch.body.grant;
    let append = || {
        ids.handle_contribution(
            phone.credential(),
            Request::Append(Box::new(batch.clone())),
            before,
        )
    };
    let Reply::Appended(receipt) = append()? else {
        unreachable!()
    };
    if retire {
        apply(Action::Retention {
            expected: 1,
            terms: Retention {
                bytes: 40,
                minimum_batches: 0,
                minimum_seconds: 0,
                expire_seconds: None,
                require_summary: history == History::Summary,
            },
        })?;
        let log = ids.stream(collection).state()?.log.unwrap();
        let range = log.preview(types::now()?)?.unwrap().range.unwrap();
        let replacement = if history == History::Summary {
            let total = authorize(14)?;
            let digest = total.reference()?;
            apply(Action::Prepare {
                grant: total.body.grant,
                batch: digest,
                summary: Summary {
                    range,
                    method: "rain/total/1".into(),
                },
            })?;
            let receipt = ids.handle_contribution(
                phone.credential(),
                Request::Append(Box::new(total.clone())),
                before,
            )?;
            receipt.verify(&Request::Append(Box::new(total)))?;
            Some(digest)
        } else {
            None
        };
        apply(Action::Retire { range, replacement })?;
    }
    let freeze_index = match history {
        History::Original => 5,
        History::Gap => 7,
        History::Summary => 10,
    };
    apply(Action::Freeze {
        expected: freeze_index - 1,
        destination: Some(locator(&next)),
    })?;
    assert!(append().is_err());
    let package = ids.export_contributions(collection, before)?;
    let saved = package.checkpoint.clone();
    assert_eq!(saved.body.index, freeze_index);
    assert_eq!(ids.export_contributions(collection, before)?, package);
    let install = |package| reopen().import_contributions(package, before);
    if history == History::Gap {
        assert!(package.batches.is_empty());
        let mut extra = package.clone();
        extra.batches.push(batch.clone());
        assert!(install(extra).is_err());
    } else {
        let mut missing = package.clone();
        missing.batches.clear();
        assert!(install(missing).is_err());
        let mut changed = package.clone();
        if history == History::Summary {
            // The old batch still verifies, but the checkpoint now commits to the summary.
            changed.batches[0] = batch.clone();
        } else {
            changed.batches[0].body.sequence += 1;
        }
        assert!(install(changed).is_err());
    }
    let mut noncanonical = package.clone();
    noncanonical.snapshot.push(b' ');
    noncanonical.checkpoint.body.state = Address::of(&noncanonical.snapshot);
    noncanonical.checkpoint = old.sign(noncanonical.checkpoint.body)?;
    assert!(install(noncanonical).is_err());
    // Even a newly signed snapshot must account for the entire live suffix.
    let mut skipped = package.clone();
    let mut log: Log = serde_json::from_slice(&skipped.snapshot)?;
    log.writers.get_mut(&reference).unwrap().cutoff += 1;
    skipped.snapshot = serde_json::to_vec(&log)?;
    skipped.checkpoint.body.state = Address::of(&skipped.snapshot);
    skipped.checkpoint = old.sign(skipped.checkpoint.body)?;
    assert!(install(skipped).is_err());
    assert!(reopen().stream(collection).state()?.log.is_none());
    // Interruption after staging and before the event leaves an orphan.
    let path = reopen().batch_path(collection, batch.reference()?);
    if !retire {
        fs::create_dir_all(path.parent().unwrap())?;
        store::save(&path, &batch)?;
    }
    assert!(
        reopen()
            .import_contributions(package.clone(), after)
            .is_err()
    );
    let evidence = install(package.clone())?;
    assert_eq!(evidence.checkpoint, saved);
    assert!(reopen().maintain_contributions(collection).is_err());
    if !retire {
        fs::remove_file(&path)?;
        assert!(install(package.clone()).is_err());
        store::save(&path, &batch)?;
    }
    assert_eq!(install(package.clone())?, evidence);
    let log = reopen().stream(collection).state()?.log.unwrap();
    assert_eq!(log.head, freeze_index);
    assert_eq!(log.omitted, history == History::Gap);
    assert_eq!(
        log.summaries.len(),
        usize::from(history == History::Summary)
    );
    assert_eq!(log.writers[&reference].retired, u64::from(retire));
    assert!(log.writers[&reference].closed);
    assert_eq!(log.writers[&reference].cutoff, 1);
    assert!(log.readers.is_empty());
    assert!(
        reopen()
            .handle_contribution(phone.credential(), read(destination), after)
            .is_err()
    );
    let redirected = owner.sign(Batch {
        route: destination,
        ..batch.body.clone()
    })?;
    let error = reopen()
        .handle_contribution(
            phone.credential(),
            Request::Append(Box::new(redirected)),
            after,
        )
        .unwrap_err();
    assert!(error.to_string().contains("writer not authorized"));
    let change = change(
        destination,
        Action::Policy {
            expected: log.revision,
            policy: Policy {
                capacity: 3,
                ..policy
            },
        },
    )?;
    assert!(
        reopen()
            .handle_contribution(owner.credential(), change.clone(), before)
            .is_err()
    );
    let Reply::Changed(decision) =
        reopen().handle_contribution(owner.credential(), change, after)?
    else {
        unreachable!()
    };
    assert_eq!(decision.body.index, freeze_index + 1);
    assert_eq!(reopen().recover_contribution(&batch, after)?, receipt);
    assert_eq!(reopen().import_contributions(package, after)?, evidence);
    assert_eq!(
        reopen().stream(collection).state()?.log.unwrap().head,
        freeze_index + 1
    );
    assert_eq!(path.exists(), !retire);
    if retire {
        reopen().maintain_at(collection, types::now()? + 601)?;
        assert!(
            reopen()
                .recover_contribution(&batch, after)
                .unwrap_err()
                .to_string()
                .contains("unresolved")
        );
        let restored = reopen().stream(collection).state()?.log.unwrap();
        assert!(restored.retired.is_empty());
        assert_eq!(restored.writers[&reference].cutoff, 1);
        assert_eq!(restored.head, freeze_index + 1);
    }
    fs::remove_dir_all(root)?;
    Ok(())
}
