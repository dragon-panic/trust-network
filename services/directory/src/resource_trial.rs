//! Exercise the actual IRS command handlers with an alternative store. The
//! network signs one resource per subject revision, including the digest of
//! the complete event. The event and its envelope share a single append.
use super::*;
use protocol::resources::{Collection, Content, Record};
use std::{sync::Arc, time::Instant};

impl Statement for Event {
    const SCHEMA: &'static str = "trial/irs-decision/1";
}

fn resource(issuer: Credential, subject: Id, revision: u64, event: &Event) -> Result<Record> {
    let collection = Collection::named(issuer.id, "trial-irs");
    Ok(Record {
        item: collection.item(Address::of(subject.to_string().as_bytes())),
        revision,
        schema: Event::SCHEMA.into(),
        content: Content::Digest(Address::of(&crypto::signing_bytes(issuer, event)?)),
    })
}

#[derive(Default)]
struct Resources {
    state: State,
    revision: u64,
    issuer: Option<(Credential, Id)>,
    invalid: bool,
}

#[derive(Serialize, Deserialize)]
struct DecisionRecord {
    envelope: Signed<Record>,
    subject: Id,
    event: Event,
}

impl Aggregate for Resources {
    type Event = DecisionRecord;
    fn apply(&mut self, r: &DecisionRecord) {
        let issuer = r.envelope.issuer;
        self.revision += 1;
        let identity = (issuer, r.subject);
        if self.issuer.is_some_and(|prior| prior != identity)
            || r.envelope.verify(issuer).is_err()
            || resource(issuer, r.subject, self.revision, &r.event)
                .ok()
                .as_ref()
                != Some(&r.envelope.body)
        {
            self.invalid = true;
            return;
        }
        self.issuer = Some(identity);
        self.state.apply(&r.event);
    }
}

pub(super) struct Subject<'a>(pub &'a Directory, pub Id);
impl Subject<'_> {
    fn path(&self) -> PathBuf {
        self.0.root.join(self.1.to_string())
    }
    fn check(&self, r: &Resources) -> Result<()> {
        ensure!(
            !r.invalid
                && r.issuer
                    .is_none_or(|pair| pair == (self.0.authority, self.1)),
            "untrusted resource stream"
        );
        Ok(())
    }
    pub(super) fn state(&self) -> Result<State> {
        if self.0.resources.is_none() {
            return Stream::new(self.path()).state();
        }
        let snapshot = Stream::<Resources>::new(self.path()).state()?;
        self.check(&snapshot)?;
        Ok(snapshot.state)
    }
    pub(super) fn decide<R>(
        &self,
        command: impl FnOnce(&State, u64) -> Result<(Option<Event>, R)>,
    ) -> Result<R> {
        let Some(network) = self.0.resources.as_ref() else {
            return Stream::new(self.path()).decide(command);
        };
        self.0.authorize(network)?;
        Stream::<Resources>::new(self.path()).decide(|resources, revision| {
            self.check(resources)?;
            let (decision, reply) = command(&resources.state, revision)?;
            let entry = decision
                .map(|event| -> Result<_> {
                    let envelope = network.sign(resource(
                        network.credential(),
                        self.1,
                        revision + 1,
                        &event,
                    )?)?;
                    Ok(DecisionRecord {
                        envelope,
                        subject: self.1,
                        event,
                    })
                })
                .transpose()?;
            Ok((entry, reply))
        })
    }
}

#[test]
fn pinned_bootstrap_and_competing_updates() -> Result<()> {
    let admin = Arc::new(Wallet::new()?);
    let owner = Wallet::new()?;
    let recovery = Wallet::new()?;
    let provider = Wallet::new()?;
    let locator = Locator {
        ids: provider.credential(),
        access_point: "offline".into(),
    };
    let enrollment = owner.sign(Registration {
        network: admin.id(),
        recovery: recovery.credential(),
    })?;
    let lookup = Lookup::new(owner.id(), Some(Id::new()?))?;
    let mut answers = Vec::new();
    let next = Wallet::for_id(owner.id())?;
    let restored = Wallet::for_id(owner.id())?;
    for profile in [false, true] {
        let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
        let open = || {
            let mut d = Directory::attach(&root, admin.credential());
            d.resources = profile.then(|| admin.clone());
            d
        };
        let dir = open();
        dir.register(&admin, enrollment.clone(), None)?;
        let collection = lookup.collection.unwrap();
        std::thread::scope(|s| -> Result<()> {
            let assign = || dir.assign(&admin, owner.id(), collection, 0, locator.clone());
            let concurrent = s.spawn(assign);
            assert_eq!(assign()?, concurrent.join().unwrap()?);
            Ok(())
        })?;
        assert_eq!(dir.stream(owner.id()).decide(|_, n| Ok((None, n)))?, 2);
        let service = owner.sign(ServiceRegistration {
            network: admin.id(),
            subject: owner.id(),
            credential_revision: 1,
            profile: "trial/service/1".into(),
            methods: vec![protocol::resolution::ServiceMethod {
                method: "local-fifo/1".into(),
                endpoint: "offline".into(),
            }],
            revision: 1,
        })?;
        dir.register_service(&admin, service.clone())?;
        assert_eq!(
            open()
                .answer(&admin, &Lookup::new(owner.id(), None)?)?
                .body
                .services,
            [service]
        );
        for (old, new, approver, revision) in
            [(&owner, &next, &owner, 1), (&next, &restored, &recovery, 2)]
        {
            let proposal = KeyChange {
                network: admin.id(),
                previous: old.credential(),
                next: new.credential(),
                expected_revision: revision,
            };
            dir.change(
                &admin,
                ChangeProof {
                    approval: approver.sign(proposal.clone())?,
                    possession: new.sign(proposal)?,
                },
            )?;
        }
        let attacker = Wallet::for_id(admin.id())?;
        assert!(dir.answer(&attacker, &lookup).is_err());
        let restarted = open();
        let started = Instant::now();
        for _ in 0..10 {
            let answer = restarted.answer(&admin, &lookup)?;
            lookup.verify(&answer, admin.credential())?;
            assert_eq!(answer.body.credential, restored.credential());
            answers.push(answer);
        }
        let us = started.elapsed().as_micros();
        let bytes = std::fs::read_dir(restarted.stream(owner.id()).path())?
            .map(|entry| entry.unwrap().metadata().unwrap().len())
            .sum::<u64>();
        println!("resources={profile} events=5 reads=10 bytes={bytes} elapsed_us={us}");
        let peer = Arc::new(Wallet::new()?);
        let mut recipient = Directory::attach(&root, peer.credential());
        recipient.resources = profile.then(|| peer.clone());
        let terms = protocol::federation::Terms {
            recipient: peer.credential(),
            subject: owner.id(),
            collection: None,
            revision: 1,
            through: federation::now()? + 300,
            withdraw: false,
        };
        let export = dir.preview_offer(&admin, &terms)?.unwrap();
        let agreement = dir.offer(&admin, terms, Some(export.reference()?))?;
        recipient.consider(&peer, admin.credential(), agreement, false)?;
        assert!(recipient.credential(owner.id()).is_err());
        assert!(recipient.peer_evidence(&peer, admin.credential(), owner.id(), None)? == export);
        assert!(
            recipient
                .observe(&peer, &Lookup::new(owner.id(), None)?)
                .is_err()
        );
        if profile {
            let path = dir.stream(owner.id()).path();
            let wrong = attacker.sign(Record {
                item: Collection::named(admin.id(), "trial-irs").item(Address::of(b"fake")),
                schema: Event::SCHEMA.into(),
                revision: 7,
                content: Content::Value(vec![]),
            })?;
            // Even a record in the right journal cannot be decoded as an IRS command.
            let stream = Stream::<Resources>::new(path);
            stream.decide(|_, _| {
                Ok((
                    Some(DecisionRecord {
                        envelope: wrong,
                        subject: owner.id(),
                        event: Event::Assigned(export),
                    }),
                    (),
                ))
            })?;
            assert!(open().credential(owner.id()).is_err());
        }
        std::fs::remove_dir_all(root)?;
    }
    assert!(answers.iter().all(|a| a == &answers[0]));
    Ok(())
}
