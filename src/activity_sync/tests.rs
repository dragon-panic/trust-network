use super::*;
use crate::{
    Wallet,
    activity::{Capture, Category, Direction, offline::ReviewCopy},
    authorization::{Grant, Permission, Rights},
    contribution_signer::ContributionSigner,
    contributions::{Action, Terms},
    profiles,
    resources::{Collection, Exact, private},
};
use serde::Deserialize;

fn policy() -> Policy {
    Policy {
        schema: private::SCHEMA.into(),
        capacity: 10,
        retry_seconds: 60,
    }
}

#[test]
fn independent_activity_value() -> Result<()> {
    #[derive(Deserialize)]
    struct Vector {
        network: Credential,
        owner: Credential,
        producer: Credential,
        key: [u8; 32],
        route: Route,
        approval: Signed<Change>,
        batch: Signed<Batch>,
        receipt: Signed<Receipt>,
        snapshot: serde_json::Value,
    }
    let v: Vector = serde_json::from_slice(include_bytes!("../../interop/activity.json"))?;
    let other = Wallet::for_id(v.network.id)?.credential();
    assert!(
        Stream::new(
            v.route.pin(other)?,
            v.owner,
            v.producer,
            &policy(),
            &v.approval
        )
        .is_err()
    );
    let stream = Stream::new(
        v.route.pin(v.network)?,
        v.owner,
        v.producer,
        &policy(),
        &v.approval,
    )?;
    let mut foreign = Cache::new(v.route.pin(other)?, v.owner)?;
    assert!(
        foreign
            .import(&stream, &v.key, &v.batch, &v.receipt, |_| true)
            .is_err()
    );
    let mut snapshot = stream.open(&v.key, &v.batch, &v.receipt)?;
    let expected = Snapshot::decode(&serde_json::to_vec(&v.snapshot)?)?;
    for event in &mut snapshot.events {
        assert_ne!(event.session, expected.events[0].session);
        event.session = expected.events[0].session;
    }
    assert_eq!(expected, snapshot);
    Ok(())
}

struct Lab {
    owner: Wallet,
    ids: Wallet,
    network: Credential,
    route: Route,
    policy: Policy,
}

impl Lab {
    fn new() -> Result<Self> {
        let owner = Wallet::new()?;
        let ids = Wallet::new()?;
        let network = Wallet::new()?.credential();
        let route = Route {
            network: network.id,
            collection: Collection {
                subject: owner.id(),
                collection: Id::new()?,
            },
            provider: ids.credential(),
            assignment: 1,
        };
        Ok(Self {
            owner,
            ids,
            network,
            route,
            policy: policy(),
        })
    }

    fn writer<'a>(
        &'a self,
        device: &Wallet,
        key: &'a [u8; 32],
    ) -> Result<(Stream, ContributionSigner<'a, Wallet>)> {
        let grant = self.owner.sign(Grant {
            issuance: Id::new()?,
            network: self.network,
            subject: device.id().into(),
            service: self.ids.id(),
            profile: profiles::CONTRIBUTIONS.into(),
            scope: self.route.collection.scope()?,
            rights: Rights::Direct(vec![Permission::Command("Append".into())]),
            through: 100,
        })?;
        let approval = self.owner.sign(Change {
            route: self.route,
            id: Id::new()?,
            action: Action::Grant {
                grant: Box::new(grant),
                terms: Terms {
                    stream: Id::new()?,
                    bytes: 32768,
                    per_minute: 10,
                },
            },
        })?;
        let stream = Stream::new(
            self.route.pin(self.network)?,
            self.owner.credential(),
            device.credential(),
            &self.policy,
            &approval,
        )?;
        let signer = ContributionSigner::new(
            &self.owner,
            self.route.pin(self.network)?,
            &self.policy,
            &approval,
            device.credential(),
            SCHEMA,
            key,
        )?;
        Ok((stream, signer))
    }

    fn save(&self) -> Result<Snapshot> {
        let capture = Capture::new(Source::Desktop, 32);
        let trace = capture.action(
            Some(Guest::Notes),
            Operation::Save,
            Some(self.route.network),
            Some(self.owner.id()),
        );
        let item = Collection {
            subject: self.owner.id(),
            collection: Id::new()?,
        }
        .item(Address::of(b"letter"));
        let exact = Exact {
            item,
            schema: "never copy plaintext".into(),
            revision: 1,
            digest: Address::of(b"verified revision"),
        };
        let a = trace.attempt(
            Operation::Submit,
            Recipient::Ids(self.ids.id()),
            Scope::item(item),
        );
        a.sent(Direction::Out, Category::Record);
        a.accepted(&exact);
        Ok(capture.snapshot())
    }
}

#[test]
fn verify_before_signing_and_recover_without_an_owner_key() -> Result<()> {
    let lab = Lab::new()?;
    let device = Wallet::new()?;
    let key = crypto::random()?;
    let (stream, mut signer) = lab.writer(&device, &key)?;
    let mut out = Outbox::new(&stream, 1)?;
    assert_eq!(out.status(), Status::Empty);
    let save = lab.save()?;
    assert!(Outbox::new(&stream, 0)?.enqueue(&device, &save).is_err());
    assert!(out.enqueue(&lab.owner, &save).is_err());
    out.enqueue(&device, &save)?;
    assert!(out.enqueue(&device, &save).is_err());
    let stored = out.encode()?;
    assert!(Outbox::decode(&stream, &stored[..stored.len() - 1]).is_err());
    let (another, _) = lab.writer(&device, &key)?;
    assert!(Outbox::decode(&another, &stored).is_err());
    let mut out = Outbox::decode(&stream, &stored)?;
    assert_eq!(out.status(), Status::AwaitingSignature);
    out.block(Block::UnavailableKey)?;
    assert!(out.signing_request().is_err());
    out.resume()?;
    let request = out.signing_request()?;
    assert!(!String::from_utf8_lossy(&request).contains("never copy plaintext"));
    let sealed = sign(30, &mut signer, &request)?;
    assert!(out.signed(device.sign(sealed.body.clone())?).is_err());
    out.signed(sealed.clone())?;
    drop(signer);
    let mut out = Outbox::decode(&stream, &out.encode()?)?;
    assert_eq!(out.status(), Status::AwaitingDelivery);
    assert_eq!(out.attempt(31)?, sealed);
    let mut out = Outbox::decode(&stream, &out.encode()?)?;
    assert_eq!(out.status(), Status::Unknown);
    out.block(Block::Quota)?;
    assert!(out.attempt(32).is_err());
    out.resume()?;
    assert_eq!(out.attempt(33)?, sealed);
    assert_eq!(out.attempts(), 2);
    out.block(Block::UnavailableReceipt)?;
    assert_eq!(
        Outbox::decode(&stream, &out.encode()?)?.status(),
        Status::Blocked(Block::UnavailableReceipt)
    );
    out.resume()?;
    assert!(out.attempt(101).is_err());
    assert_eq!(out.status(), Status::Expired);
    assert!(out.resume().is_err());
    let receipt = lab.ids.sign(Receipt {
        batch: sealed.reference()?,
    })?;
    assert!(out.confirm(&device.sign(receipt.body.clone())?).is_err());
    assert!(
        out.confirm(&lab.ids.sign(Receipt {
            batch: Address::of(b"unrelated")
        })?)
        .is_err()
    );
    out.confirm(&receipt)?;
    assert_eq!(
        Outbox::decode(&stream, &out.encode()?)?.status(),
        Status::Confirmed
    );
    assert!(out.attempt(50).is_err());
    Ok(())
}

#[test]
fn only_assigned_typed_activity_crosses_the_boundary() -> Result<()> {
    let lab = Lab::new()?;
    let device = Wallet::new()?;
    let key = crypto::random()?;
    let (stream, _) = lab.writer(&device, &key)?;
    let mut out = Outbox::new(&stream, 1)?;
    let save = lab.save()?;
    let other = Id::new()?;
    for n in 0..9 {
        let mut snapshot = save.clone();
        let e = &mut snapshot.events[1];
        match n {
            0 => e.subject = None,
            1 => e.network = None,
            2 => e.subject = Some(other),
            3 => e.network = Some(other),
            4 => e.source = Source::Agent,
            5 => e.recipient = Recipient::Contributions(other),
            6 => e.operation = Operation::Appended,
            7 => e.parent = None,
            _ => e.guest = Some(Guest::Observe),
        }
        assert!(out.enqueue(&device, &snapshot).is_err());
    }
    let mut untrusted = serde_json::to_value(save)?;
    untrusted["events"][1]["handle"] = serde_json::json!("local secret");
    assert!(stream.decode(&serde_json::to_vec(&untrusted)?).is_err());
    assert_eq!(out.status(), Status::Empty);
    Ok(())
}

#[test]
fn scope_sessions_to_writers_and_acceptance_to_evidence() -> Result<()> {
    let lab = Lab::new()?;
    let save = lab.save()?;
    let mut cache = Cache::new(lab.route.pin(lab.network)?, lab.owner.credential())?;
    for _ in 0..2 {
        let device = Wallet::new()?;
        let key = crypto::random()?;
        let (stream, mut signer) = lab.writer(&device, &key)?;
        let mut out = Outbox::new(&stream, 1)?;
        out.enqueue(&device, &save)?;
        out.seal(1, &mut signer)?;
        let batch = out.attempt(2)?;
        let receipt = lab.ids.sign(Receipt {
            batch: batch.reference()?,
        })?;
        assert!(stream.open(&crypto::random()?, &batch, &receipt).is_err());
        for _ in 0..2 {
            cache.import(&stream, &key, &batch, &receipt, |e| {
                e.detail != Detail::Attempted
            })?;
        }
    }
    let copy = cache.review(Address::of(b"opaque cursor"), vec![Id::new()?]);
    assert_eq!(copy.devices.len(), 2);
    assert_eq!(ReviewCopy::decode(&serde_json::to_vec(&copy)?)?, copy);
    let mut review = Review::default();
    review.import(&copy.snapshot)?;
    let totals = review.totals(|_| true);
    assert_eq!(
        (
            totals.actions,
            totals.attempts,
            totals.sent,
            totals.accepted
        ),
        (2, 0, 2, 1)
    );
    Ok(())
}

#[test]
fn owner_rejects_even_a_producer_signed_invalid_value() -> Result<()> {
    use crate::contribution_signer::Observation;
    let lab = Lab::new()?;
    let device = Wallet::new()?;
    let key = crypto::random()?;
    let (stream, mut signer) = lab.writer(&device, &key)?;
    let mut forged = lab.save()?;
    forged.events[1].recipient = Recipient::Contributions(lab.ids.id());
    let values = [forged.encode()?];
    let observation = Observation::prepare(
        &device,
        lab.route,
        stream.0.grant,
        stream.0.stream,
        1,
        SCHEMA,
        &values,
    )?;
    let request = serde_json::to_vec(&serde_json::json!({
        "observation": observation,
        "value": std::str::from_utf8(&values[0])?,
    }))?;
    assert!(sign(10, &mut signer, &request).is_err());

    // A generic owner signer can accept arbitrary application bytes.
    // The reader must independently enforce the activity policy.
    let batch = signer.seal(10, &observation, &values)?;
    let receipt = lab.ids.sign(Receipt {
        batch: batch.reference()?,
    })?;
    assert!(stream.open(&key, &batch, &receipt).is_err());
    Ok(())
}

#[test]
fn replay_fragments_out_of_order_and_reject_conflicting_observations() -> Result<()> {
    let lab = Lab::new()?;
    let device = Wallet::new()?;
    let key = crypto::random()?;
    let (stream, mut signer) = lab.writer(&device, &key)?;
    let mut out = Outbox::new(&stream, 3)?;
    let mut start = lab.save()?;
    let end = Snapshot {
        events: start.events.split_off(2),
        ..Snapshot::default()
    };
    out.enqueue(&device, &start)?;
    out.enqueue(&device, &end)?;
    start.events[0].time += 1;
    out.enqueue(&device, &start)?;
    let mut deliveries = Vec::new();
    for i in 1..=3 {
        out.seal(1, &mut signer)?;
        let mut restored = Outbox::decode(&stream, &out.encode()?)?;
        let batch = restored.attempt(1)?;
        assert_eq!(batch.body.sequence, i);
        let receipt = lab.ids.sign(Receipt {
            batch: batch.reference()?,
        })?;
        restored.confirm(&receipt)?;
        deliveries.push((batch, receipt));
        out = restored;
    }
    let mut cache = Cache::new(lab.route.pin(lab.network)?, lab.owner.credential())?;
    for (batch, receipt) in deliveries[..2].iter().rev() {
        cache.import(&stream, &key, batch, receipt, |_| true)?;
    }
    let saved = cache.snapshot();
    assert_eq!(saved.events.len(), 4);
    let (bad, receipt) = &deliveries[2];
    assert!(cache.import(&stream, &key, bad, receipt, |_| true).is_err());
    assert_eq!(cache.snapshot(), saved);
    Ok(())
}
