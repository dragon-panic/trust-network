use super::*;
use crate::desktop::{Context, sandbox, work::Work};
use std::path::PathBuf;
use trust_network::Id;

fn key() -> Result<Key> {
    let notes = sandbox::verify(include_bytes!(
        "../../../../../applications/fixtures/notes.tnapp"
    ))?;
    Ok(Key {
        principal: Context::default().principal(),
        network: Some(Id::new()?),
        release: Pin::new(&notes, [1; 32]),
        profile: profiles::IDS.to_owned(),
        operation: Step::Read,
        provider: Some(Credential {
            id: Id::new()?,
            key: [4; 32],
        }),
        scope: Scope::Item(Address::of(b"Friday")),
        notes_item: None,
    })
}

#[test]
fn requires_the_reviewed_identity_release_operation_and_destination() -> Result<()> {
    let mut rules = Rules::default();
    let k = key()?;
    rules.choose(k.clone(), Answer::Session)?;
    let ticket = rules.evaluate(k.clone())?.unwrap();
    assert_eq!(ticket.automatic_basis(), Basis::SessionAllow);
    let mut persona = k.clone();
    persona.principal.subject[0] ^= 1;
    let mut issuer = k.clone();
    issuer.principal.network[0] ^= 1;
    let mut network = k.clone();
    network.network = Some(Id::new()?);
    let mut provider = k.clone();
    provider.provider.as_mut().unwrap().id = Id::new()?;
    let mut rekeyed = k.clone();
    rekeyed.provider.as_mut().unwrap().key[0] ^= 1;
    let mut release = k.clone();
    let notes = sandbox::verify(include_bytes!(
        "../../../../../applications/fixtures/notes.tnapp"
    ))?;
    release.release = Pin::new(&notes, [2; 32]);
    let mut replacement = k.clone();
    replacement.release.app = "Quill".into();
    let mut profile = k.clone();
    profile.profile.push_str("/changed");
    let mut operation = k.clone();
    operation.operation = Step::Submit;
    let mut item = k.clone();
    item.scope = Scope::Item(Address::of(b"Sunday"));
    assert!(ticket.check(rekeyed.provider).is_err());
    assert!(ticket.check(provider.provider).is_err());
    for other in [
        persona,
        issuer,
        network,
        provider,
        rekeyed,
        release,
        replacement,
        profile,
        operation,
        item,
    ] {
        assert!(rules.evaluate(other.clone())?.is_none());
        assert!(ticket.validate(&other).is_err());
    }
    rules.reset();
    assert!(rules.evaluate(k.clone())?.is_none());
    assert!(ticket.check(k.provider).is_err());
    Ok(())
}

#[test]
fn expiry_and_missing_terms_require_a_fresh_answer() -> Result<()> {
    let k = key()?;
    let rule = Rule {
        key: k.clone(),
        pattern: Match::Exact,
        decision: Decision::Allow,
        through: Some(100),
        max_price: Some(0),
    };
    assert_eq!(rule.vote(&k, 100, Some(0)), Some(Decision::Allow));
    assert_eq!(rule.vote(&k, 101, Some(0)), Some(Decision::Ask));
    assert_eq!(rule.vote(&k, 100, Some(1)), Some(Decision::Ask));
    assert_eq!(rule.vote(&k, 100, None), Some(Decision::Ask));
    Ok(())
}

#[test]
fn blocks_then_questions_then_allows_regardless_of_insertion_order() -> Result<()> {
    let k = key()?;
    let mut rules = Rules::default();
    rules.choose(k.clone(), Answer::Session)?;
    let mut ask = rules.session[0].clone();
    ask.decision = Decision::Ask;
    rules.session.push(ask);
    for _ in 0..2 {
        assert!(rules.evaluate(k.clone())?.is_none());
        rules.session.reverse();
    }
    rules.choose(k.clone(), Answer::Provider)?;
    for _ in 0..2 {
        assert!(rules.evaluate(k.clone()).is_err());
        rules.session.reverse();
    }
    let mut list = k.clone();
    list.operation = Step::List;
    list.scope = Scope::Session;
    list.provider = None;
    assert!(rules.choose(list.clone(), Answer::Session).is_err());
    assert!(rules.choose(list.clone(), Answer::Provider).is_err());
    assert!(rules.evaluate(list.clone())?.is_none());
    let ticket = rules.ticket(list.clone())?;
    assert!(ticket.check(k.provider).is_err());
    ticket.check(Some(Credential {
        id: Id::new()?,
        key: [5; 32],
    }))?;
    rules.choose(k.clone(), Answer::Application)?;
    assert!(rules.ticket(list.clone()).is_err());
    list.release.app = "Quill".into();
    rules.ticket(list)?;
    Ok(())
}

#[test]
fn automatic_permission_does_not_survive_a_reset_before_dispatch() -> Result<()> {
    let mut library = Library::default();
    let context = Context::default();
    let op = Operation {
        instance: 3,
        package: key()?.release,
        resource: library
            .notes(context, &Default::default())
            .unwrap()
            .remove(0),
        context,
        verb: "read",
    };
    let key = library.key(&op)?;
    library.rules.choose(key.clone(), Answer::Session)?;
    let permit = op.clone().automatic(library.rules.evaluate(key)?.unwrap());
    library.rules.reset();
    assert!(library.read(permit, &op, &Default::default()).is_none());
    assert_eq!(library.reads, 0);
    Ok(())
}

struct Profile(PathBuf);

impl Profile {
    fn new() -> Result<Self> {
        Ok(Self(
            std::env::temp_dir().join(format!("tn-rules-{}", Id::new()?)),
        ))
    }
    fn open(&self) -> Result<Rules> {
        Ok(Rules::open(Some(&Work {
            usage: Default::default(),
            home: self.0.clone(),
            store: crate::storage::Installation::open(&self.0.join("work"))?,
            place: String::new(),
            subject: String::new(),
            notes: None,
            files: None,
        })))
    }
    fn change(&self, verb: &str, saved: &Saved, extra: &[&str]) -> Result<()> {
        let mut args = vec![
            self.0.clone().into_os_string(),
            verb.into(),
            saved.id(&saved.rules[0])?.into(),
        ];
        args.extend(extra.iter().map(std::ffi::OsString::from));
        manage(&args)
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn notes_keys() -> Result<[Key; 4]> {
    let mut read = key()?;
    let id = read.notes_id();
    read.notes_item = Some(id);
    let list = Key {
        operation: Step::List,
        scope: Scope::Collection(id),
        notes_item: None,
        ..read.clone()
    };
    let create = Key {
        operation: Step::CreateText,
        ..list.clone()
    };
    let edit = Key {
        operation: Step::Submit,
        ..read.clone()
    };
    Ok([list, read, create, edit])
}

#[test]
fn notes_choices_survive_restart_and_revoke_independently() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let [list, read, create, edit] = notes_keys()?;
    assert!(rules.choose(list.clone(), Answer::NotesWrite).is_err());
    assert!(rules.choose(create.clone(), Answer::NotesRead).is_err());
    assert!(rules.choose(create.clone(), Answer::Remember).is_err());
    rules.choose(read.clone(), Answer::NotesRead)?;
    let mut other = read.clone();
    other.scope = Scope::Item(Address::of(b"Sunday"));
    for k in [&read, &list, &other] {
        let ticket = rules.evaluate(k.clone())?.unwrap();
        assert_eq!(ticket.automatic_basis(), Basis::RememberedAllow);
        assert!(
            ticket
                .check(Some(Credential {
                    id: Id::new()?,
                    key: [13; 32]
                }))
                .is_err()
        );
    }
    assert!(rules.evaluate(create.clone())?.is_none());
    assert!(rules.evaluate(edit.clone())?.is_none());
    rules.choose(create.clone(), Answer::NotesWrite)?;
    let reopened = profile.open()?;
    let ticket = reopened.evaluate(edit.clone())?.unwrap();
    let saved = reopened.load()?;
    assert_eq!(saved.rules.len(), 2);
    assert!(saved.rules[0].label().contains("list and read all notes"));
    assert!(
        saved.rules[1]
            .label()
            .contains("create and revise all notes")
    );
    rules.remove(saved.rules[0].clone())?;
    assert!(ticket.validate(&edit).is_err());
    assert!(reopened.evaluate(read.clone())?.is_none());
    assert!(reopened.evaluate(create.clone())?.is_some());
    rules.choose(edit.clone(), Answer::NotesBoth)?;
    assert_eq!(reopened.load()?.revision, saved.revision + 2);
    assert_eq!(reopened.load()?.rules.len(), 2);
    for k in [list, read, create, edit] {
        assert!(reopened.evaluate(k)?.is_some());
    }
    Ok(())
}

#[test]
fn collection_access_is_exclusive_to_assigned_notes_on_the_chosen_release() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let [list, mut read, _, _] = notes_keys()?;
    let lineage = Id::new()?;
    read.release = release(lineage, 1)?;
    assert!(
        Rules::default()
            .choose(read.clone(), Answer::NotesBoth)
            .is_err()
    );
    rules.choose(read.clone(), Answer::NotesBoth)?;
    let original = rules.load()?;
    let mut foreign = read.clone();
    foreign.principal.subject[0] ^= 1;
    let mut rekeyed = read.clone();
    rekeyed.provider.as_mut().unwrap().key[0] ^= 1;
    for k in [
        foreign,
        rekeyed,
        Key {
            network: Some(Id::new()?),
            ..read.clone()
        },
        Key {
            release: release(lineage, 2)?,
            ..read.clone()
        },
        Key {
            release: read.release.clone().run_once(),
            ..read.clone()
        },
    ] {
        assert!(rules.evaluate(k)?.is_none());
    }
    for k in [
        Key {
            notes_item: None,
            ..read.clone()
        },
        Key {
            notes_item: Some(Id::new()?),
            ..read.clone()
        },
        Key {
            scope: Scope::Collection(Id::new()?),
            release: read.release.clone(),
            ..list
        },
        Key {
            profile: profiles::DIRECTORY.into(),
            ..read.clone()
        },
        Key {
            network: None,
            ..read.clone()
        },
        Key {
            provider: None,
            ..read.clone()
        },
        Key {
            operation: Step::SubmitAny,
            ..read.clone()
        },
    ] {
        assert!(!k.notes_collection());
        assert!(rules.evaluate(k.clone())?.is_none());
        assert!(rules.choose(k, Answer::NotesBoth).is_err());
    }
    let mut invalid = original;
    invalid.rules[0].key.scope = Scope::Collection(Id::new()?);
    invalid.save(rules.store.as_ref().unwrap())?;
    assert!(rules.evaluate(read).is_err());
    Ok(())
}

#[test]
fn a_notes_allow_cannot_override_a_question_or_block() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let [list, read, create, edit] = notes_keys()?;
    rules.choose(read.clone(), Answer::Remember)?;
    profile.change("ask", &rules.load()?, &[])?;
    rules.choose(edit.clone(), Answer::Block)?;
    rules.choose(list.clone(), Answer::NotesBoth)?;
    assert!(rules.evaluate(read.clone())?.is_none());
    assert!(rules.evaluate(edit.clone()).is_err());
    assert!(rules.evaluate(create.clone())?.is_some());
    let unbound = Key {
        provider: None,
        ..list.clone()
    };
    assert!(unbound.notes_scope());
    assert!(!unbound.notes_collection());
    rules.choose(unbound.clone(), Answer::NotesBlock)?;
    let reassigned = Key {
        provider: Some(Credential {
            id: Id::new()?,
            key: [14; 32],
        }),
        ..list.clone()
    };
    let other_collection = Key {
        scope: Scope::Collection(Id::new()?),
        ..create.clone()
    };
    let rules = profile.open()?;
    assert!(rules.evaluate(other_collection)?.is_none());
    for k in [list, read, create, edit, unbound, reassigned] {
        assert_eq!(
            refusal(&rules.ticket(k).err().unwrap()),
            Basis::BlockOperation
        );
    }
    Ok(())
}

#[test]
fn a_second_terminal_can_stop_delivery_but_never_widen_authority() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let k = key()?;
    rules.choose(k.clone(), Answer::Remember)?;
    let other = profile.open()?;
    let reviewed = rules.load()?;
    let ticket = other.evaluate(k.clone())?.unwrap();
    assert_eq!(ticket.automatic_basis(), Basis::RememberedAllow);
    ticket.check(k.provider)?;
    profile.change("block-provider", &reviewed, &[])?;
    assert!(ticket.check(k.provider).is_err());
    assert_eq!(
        refusal(&other.ticket(k.clone()).err().unwrap()),
        Basis::BlockProvider
    );
    assert!(profile.change("ask", &reviewed, &[]).is_err());
    let blocked = rules.load()?.rules.remove(0);
    rules.remove(blocked)?;
    assert!(other.evaluate(k.clone())?.is_none());
    assert!(ticket.check(k.provider).is_err());

    rules.choose(k.clone(), Answer::Application)?;
    assert!(
        profile
            .change("block-provider", &rules.load()?, &[])
            .is_err()
    );
    assert!(
        other
            .ticket(Key {
                provider: None,
                ..k
            })
            .is_err()
    );
    Ok(())
}

#[test]
fn stale_menu_and_command_cannot_change_a_shortened_permission() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let k = key()?;
    rules.choose(k.clone(), Answer::Remember)?;
    let reviewed = rules.load()?;
    let menu = rules.list(&k.principal)?.remove(0);
    let ticket = rules.evaluate(k.clone())?.unwrap();
    profile.change("until", &reviewed, &["0"])?;
    assert!(ticket.validate(&k).is_err());
    assert!(rules.remove(menu).is_err());
    assert!(profile.change("ask", &reviewed, &[]).is_err());
    let expired = rules.load()?;
    assert!(profile.change("until", &expired, &["1"]).is_err());
    assert!(rules.evaluate(k.clone())?.is_none());
    profile.change("ask", &expired, &[])?;
    assert_eq!(rules.load()?.rules[0].decision, Decision::Ask);
    rules.choose(k.clone(), Answer::Session)?;
    let session = rules.list(&k.principal)?.pop().unwrap();
    rules.remove(session)?;
    assert_eq!(rules.load()?.rules[0].decision, Decision::Ask);
    Ok(())
}

fn release(lineage: Id, sequence: u64) -> Result<Pin> {
    let mut notes = sandbox::verify(include_bytes!(
        "../../../../../applications/fixtures/notes.tnapp"
    ))?;
    notes.sequence = sequence;
    notes.publisher[0] = sequence as u8;
    Ok(Pin::new(&notes, [sequence as u8; 32]).participant(lineage))
}

#[test]
fn remembered_permissions_follow_verified_successors_without_widening() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let lineage = Id::new()?;
    let mut first = key()?;
    first.release = release(lineage, 2)?;
    let mut next = first.clone();
    next.release = release(lineage, 3)?;
    next.release.app = "Letters".into();

    rules.choose(first.clone(), Answer::Session)?;
    assert!(
        rules
            .for_release(&next.principal, &next.release)?
            .is_empty()
    );
    assert!(rules.evaluate(next.clone())?.is_none());
    rules.choose(first.clone(), Answer::Remember)?;
    let rules = profile.open()?;
    let issued = rules.for_release(&next.principal, &next.release)?;
    assert_eq!(issued.len(), 1);
    assert_eq!(issued[0].key.release, first.release);
    let ticket = rules.evaluate(next.clone())?.unwrap();
    assert_eq!(ticket.automatic_basis(), Basis::RememberedAllow);
    ticket.validate(&next)?;
    assert!(ticket.validate(&first).is_err());

    let mut changed = next.clone();
    changed.release = release(Id::new()?, 3)?;
    let mut foreign = next.clone();
    foreign.release.network = Id::new()?;
    let mut other_app = next.clone();
    other_app.release.subject = Id::new()?;
    let mut conflict = next.clone();
    conflict.release.sequence = 2;
    let mut rollback = next.clone();
    rollback.release = release(lineage, 1)?;
    let mut other_persona = next.clone();
    other_persona.principal.subject[0] ^= 1;
    let mut other_network = next.clone();
    other_network.network = Some(Id::new()?);
    let mut edit = next.clone();
    edit.operation = Step::Submit;
    let mut collection = next.clone();
    collection.scope = Scope::Session;
    let mut recipient = next.clone();
    recipient.provider.as_mut().unwrap().key[0] ^= 1;
    for request in [
        changed,
        foreign,
        other_app,
        conflict,
        rollback,
        other_persona,
        other_network,
        edit,
        collection,
        recipient,
    ] {
        assert!(rules.evaluate(request)?.is_none());
    }

    profile.change("until", &rules.load()?, &["0"])?;
    assert!(ticket.validate(&next).is_err());
    assert!(rules.evaluate(next)?.is_none());
    Ok(())
}

#[test]
fn temporary_runs_require_new_consent_and_still_respect_blocks() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let lineage = Id::new()?;
    let mut installed = key()?;
    installed.release = release(lineage, 1)?;
    let mut once = installed.clone();
    once.release = once.release.run_once();
    rules.choose(installed.clone(), Answer::Remember)?;
    rules.choose(installed.clone(), Answer::Session)?;
    assert!(rules.evaluate(once.clone())?.is_none());
    assert!(
        rules
            .for_release(&once.principal, &once.release)?
            .is_empty()
    );
    for answer in [
        Answer::Session,
        Answer::Remember,
        Answer::Block,
        Answer::Provider,
        Answer::Application,
    ] {
        assert!(rules.choose(once.clone(), answer).is_err());
    }
    assert!(rules.evaluate(installed.clone())?.is_some());
    let mut next = installed.clone();
    next.release = release(lineage, 2)?;
    rules.choose(installed, Answer::Provider)?;
    assert!(rules.evaluate(once.clone()).is_err());
    assert!(rules.evaluate(next.clone()).is_err());
    once.release = next.release.run_once();
    let ticket = rules.ticket(Key {
        provider: None,
        ..once.clone()
    })?;
    assert!(ticket.check(once.provider).is_err());
    Ok(())
}

#[test]
fn deleting_a_participant_installation_removes_only_its_own_rules() -> Result<()> {
    let profile = Profile::new()?;
    let mut rules = profile.open()?;
    let operator = key()?;
    let mut first = operator.clone();
    first.release = release(Id::new()?, 1)?;
    let mut second = first.clone();
    second.principal.subject[0] ^= 1;
    let mut other = first.clone();
    other.release.subject = Id::new()?;
    rules.choose(operator.clone(), Answer::Remember)?;
    rules.choose(first.clone(), Answer::Remember)?;
    rules.choose(second.clone(), Answer::Application)?;
    rules.choose(second.clone(), Answer::Session)?;
    rules.choose(other.clone(), Answer::Block)?;
    let ticket = rules.evaluate(first.clone())?.unwrap();
    assert_eq!(
        rules.for_release(&first.principal, &first.release)?.len(),
        1
    );
    assert!(rules.forget_application(&operator.release).is_err());
    rules.forget_application(&first.release)?;
    assert!(ticket.validate(&first).is_err());
    assert!(rules.list(&second.principal)?.is_empty());
    let reopened = profile.open()?;
    assert!(reopened.evaluate(first)?.is_none());
    assert!(reopened.evaluate(second)?.is_none());
    assert!(reopened.evaluate(operator)?.is_some());
    assert!(reopened.evaluate(other).is_err());
    Ok(())
}
