use super::*;
use crate::collections::State;
use protocol::{
    authorization::{Membership, Rights, Subject},
    resources::{Content, Record},
};
use store::Aggregate;

fn policy() -> Policy {
    Policy {
        schema: "weather/rain/1".into(),
        capacity: 8,
        retry_seconds: 120,
    }
}

fn route(owner: &Wallet, provider: &Wallet, network: Credential) -> Result<Route> {
    Ok(Route {
        network: network.id,
        collection: Collection::named(owner.id(), "weather"),
        provider: provider.credential(),
        assignment: 1,
    })
}

#[test]
fn writer_and_reader_grants_require_the_pinned_authority_and_an_individual() -> Result<()> {
    let owner = Wallet::new()?;
    let provider = Wallet::new()?;
    let network = Wallet::new()?.credential();
    let other = Wallet::for_id(network.id)?.credential();
    let route = route(&owner, &provider, network)?;
    let root = std::env::temp_dir();
    let ids = Collections::new(&root, &provider, network);
    let log = Log {
        route: Some(route),
        policy: Some(policy()),
        ..Log::default()
    };
    let actor = Id::new()?;
    let identity = Subject::Identity(actor);
    let members = Subject::MembersOf(actor, Membership::Direct);
    for writer in [true, false] {
        let submit = |pin, subject| {
            let right = if writer {
                Permission::Command("Append".into())
            } else {
                Permission::Query("ReadBatches".into())
            };
            let grant = Box::new(owner.sign(Grant {
                issuance: Id::new()?,
                network: pin,
                subject,
                service: provider.id(),
                profile: profiles::CONTRIBUTIONS.into(),
                scope: route.collection.scope()?,
                rights: Rights::Direct(vec![right]),
                through: 100,
            })?);
            let action = if writer {
                Action::Grant {
                    grant,
                    terms: Terms {
                        stream: Id::new()?,
                        bytes: 64,
                        per_minute: 1,
                    },
                }
            } else {
                Action::Share {
                    grant,
                    stream: None,
                }
            };
            let proposal = owner.sign(Change {
                route,
                id: Id::new()?,
                action,
            })?;
            log.change(&ids, owner.credential(), Box::new(proposal), 100)
        };
        assert!(submit(other, identity).is_err());
        assert!(submit(network, members).is_err());
        assert!(submit(network, identity)?.0.is_some());
    }
    Ok(())
}

#[test]
fn replay_checks_the_logical_index_even_when_the_files_are_contiguous() -> Result<()> {
    let owner = Wallet::new()?;
    let provider = Wallet::new()?;
    let network = Wallet::new()?.credential();
    let route = route(&owner, &provider, network)?;
    let path = std::env::temp_dir().join(Id::new()?.to_string());
    let stream = store::Stream::<State>::new(path.clone());
    for (n, action) in [
        Action::Define(policy()),
        Action::Policy {
            expected: 1,
            policy: policy(),
        },
        Action::Policy {
            expected: 1,
            policy: Policy {
                capacity: 10,
                ..policy()
            },
        },
    ]
    .into_iter()
    .enumerate()
    {
        let proposal = Box::new(owner.sign(Change {
            route,
            id: Id::new()?,
            action,
        })?);
        stream.decide(|s, revision| {
            assert_eq!(revision, n as u64);
            s.log.as_ref().unwrap_or(&Log::default()).change(
                &Collections::new(&path, &provider, network),
                owner.credential(),
                proposal,
                100,
            )
        })?;
    }
    assert_eq!(stream.state()?.log.unwrap().head, 2);
    // This aggregate has no disk cache. Exercise an independent fold over
    // the same events and include the successful no-op at position one.
    let rebuild = || -> Result<Vec<u64>> {
        let mut state = State::default();
        stream.project(Ok(Vec::new()), |view: &mut Result<Vec<u64>>, event| {
            if let Ok(indexes) = view {
                match state.apply_checked(event) {
                    Ok(()) => indexes.push(state.log.as_ref().unwrap().head),
                    Err(e) => *view = Err(e),
                }
            }
        })?
    };
    assert_eq!(rebuild()?, [1, 1, 2]);
    let last = path.join(format!("{:020}.json", 3));
    let Event::Contribution(mut event) = store::load(&last)? else {
        unreachable!()
    };
    for index in [0, 1, 3, u64::MAX] {
        let Commit::Control { decision, .. } = event.as_mut() else {
            unreachable!()
        };
        decision.body.index = index;
        *decision = provider.sign(decision.body.clone())?;
        fs::write(&last, serde_json::to_vec(&Event::Contribution(event))?)?;
        assert!(stream.state().is_err());
        assert!(rebuild().is_err());
        let Event::Contribution(saved) = store::load(&last)? else {
            unreachable!()
        };
        event = saved;
    }
    assert!(successor(u64::MAX).is_err());
    fs::remove_dir_all(path)?;
    Ok(())
}

#[test]
fn cutoff_survives_expiry_and_quota_refusals_leave_the_next_sequence_free() -> Result<()> {
    let owner = Wallet::new()?;
    let provider = Wallet::new()?;
    let actor = Wallet::new()?.credential();
    let network = Wallet::new()?.credential();
    let route = route(&owner, &provider, network)?;
    let root = std::env::temp_dir().join(Id::new()?.to_string());
    let ids = Collections::new(&root, &provider, network);
    let stream = Id::new()?;
    let grant = owner.sign(Grant {
        issuance: Id::new()?,
        network,
        subject: actor.id.into(),
        service: provider.id(),
        profile: profiles::CONTRIBUTIONS.into(),
        scope: route.collection.scope()?,
        rights: Rights::Direct(vec![Permission::Command("Append".into())]),
        through: 400,
    })?;
    let reference = grant.reference()?;
    let mut state = State::default();
    let change = |action| -> Result<_> {
        Ok(Box::new(owner.sign(Change {
            route,
            id: Id::new()?,
            action,
        })?))
    };
    for action in [
        Action::Define(policy()),
        Action::Grant {
            grant: Box::new(grant),
            terms: Terms {
                stream,
                bytes: 4,
                per_minute: 1,
            },
        },
    ] {
        let (event, _) = state.log.as_ref().unwrap_or(&Log::default()).change(
            &ids,
            owner.credential(),
            change(action)?,
            100,
        )?;
        state.apply_checked(&event.unwrap())?;
    }
    let batch = |sequence, size| -> Result<_> {
        let item = Batch::item(route, stream, sequence, 0)?;
        let record = owner.sign(Record {
            item,
            revision: 1,
            schema: policy().schema,
            content: Content::Value(vec![2; size]),
        })?;
        owner.sign(Batch {
            route,
            grant: reference,
            stream,
            sequence,
            records: vec![record],
        })
    };
    let append = |state: &State, sequence, size, when| {
        state.log.as_ref().unwrap().append(
            &ids,
            actor,
            owner.credential(),
            batch(sequence, size)?,
            when,
        )
    };
    let (accepted, receipt) = append(&state, 1, 2, 100)?;
    state.apply_checked(&accepted.unwrap())?;
    assert!(append(&state, 2, 2, 159).is_err());
    assert!(append(&state, 2, 3, 160).is_err());
    let (second, _) = append(&state, 2, 2, 160)?;
    state.apply_checked(&second.unwrap())?;
    let (event, again) = append(&state, 1, 2, 220)?;
    assert!(event.is_none());
    assert_eq!(receipt, again);
    for size in [1, 2] {
        let error = append(&state, 1, size, 221).err().unwrap();
        assert!(error.to_string().contains("unresolved"));
    }
    assert!(append(&state, 3, 1, 221).is_err());
    let log = state.log.unwrap();
    assert_eq!(log.writers[&reference].cutoff, 2);
    assert_eq!(log.head, 4);
    assert!(
        log.append(&ids, actor, owner.credential(), batch(2, 2)?, 401)
            .err()
            .unwrap()
            .to_string()
            .contains("authorized")
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
