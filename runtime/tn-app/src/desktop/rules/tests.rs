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
