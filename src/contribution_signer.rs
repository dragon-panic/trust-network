//! A trusted owner process approves one private contribution stream. Keep
//! the signer and the independently generated stream key in that process.
//! A disconnected producer can queue its signed observation and values.
//! Only the owner's sealed batch goes to the IDS.

use crate::{
    Address, Credential, Id, Result, Signed, Signer, Statement,
    contributions::{Batch, Change, MAX_BATCH_BYTES, MAX_MEMBERS, PinnedRoute, Policy, Route},
    resources::{private, versioned},
};
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

/// The producer commits to the ordered plaintext before the owner encrypts it.
/// This evidence stays inside the first sealed member.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    route: Route,
    grant: Address,
    stream: Id,
    sequence: u64,
    schema: String,
    members: Vec<Address>,
}

impl Statement for Observation {
    const SCHEMA: &'static str = "ids-contributions/observation/1";
}

fn commitments(values: &[Vec<u8>]) -> Result<Vec<Address>> {
    ensure!(
        (1..=MAX_MEMBERS).contains(&values.len()),
        "invalid member count"
    );
    let mut remaining = MAX_BATCH_BYTES;
    values
        .iter()
        .map(|value| {
            ensure!(!value.is_empty(), "empty observation");
            remaining = remaining
                .checked_sub(value.len())
                .context("observations too large")?;
            Ok(Address::of(value))
        })
        .collect()
}

impl Observation {
    pub(crate) fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn prepare(
        producer: &impl Signer,
        route: Route,
        grant: Address,
        stream: Id,
        sequence: u64,
        schema: &str,
        values: &[Vec<u8>],
    ) -> Result<Signed<Self>> {
        ensure!(sequence > 0 && versioned(schema), "invalid observation");
        producer.sign(Self {
            route,
            grant,
            stream,
            sequence,
            schema: schema.into(),
            members: commitments(values)?,
        })
    }
}

/// Public inputs pinned independently of the observation. Readers and the
/// signer check the same authority and producer commitments.
#[derive(Clone, Eq, PartialEq, Serialize)]
pub(crate) struct Approval {
    pub network: Credential,
    pub credential: Credential,
    pub policy: Policy,
    pub producer: Credential,
    pub route: Route,
    pub grant: Address,
    pub stream: Id,
    pub through: u64,
    bytes: u64,
    pub schema: String,
}

impl Approval {
    pub(crate) fn new(
        credential: Credential,
        pin: PinnedRoute,
        policy: &Policy,
        approval: &Signed<Change>,
        producer: Credential,
        schema: &str,
    ) -> Result<Self> {
        let route = pin.route;
        ensure!(
            route.assignment > 0
                && route.collection.subject == credential.id
                && approval.body.route == route,
            "wrong owner or assignment"
        );
        approval.verify(credential)?;
        let (grant, terms) = approval.body.validate_grant(credential, pin.network)?;
        ensure!(grant.body.subject == producer.id.into(), "wrong producer");
        policy.validate()?;
        ensure!(
            policy.schema == private::SCHEMA && versioned(schema),
            "invalid private schema"
        );
        Ok(Self {
            network: pin.network,
            credential,
            policy: policy.clone(),
            producer,
            route,
            grant: grant.reference()?,
            stream: terms.stream,
            through: grant.body.through,
            bytes: terms.bytes,
            schema: schema.into(),
        })
    }

    pub(crate) fn verify(
        &self,
        observation: &Signed<Observation>,
        values: &[Vec<u8>],
    ) -> Result<Address> {
        let body = &observation.body;
        ensure!(
            body.route == self.route
                && body.grant == self.grant
                && body.stream == self.stream
                && body.sequence > 0
                && body.schema == self.schema
                && body.members == commitments(values)?,
            "observation outside approved stream or content changed"
        );
        observation.verify(self.producer)?;
        observation.reference()
    }

    pub(crate) fn recover(
        &self,
        key: &[u8; 32],
        batch: &Signed<Batch>,
    ) -> Result<(Address, u64, Vec<Vec<u8>>)> {
        let body = &batch.body;
        ensure!(
            body.route == self.route && body.grant == self.grant && body.stream == self.stream,
            "wrong stream"
        );
        batch.verify(self.credential)?;
        let bytes = body.validate(self.credential, &self.policy)?;
        let (first, rest) = body.records.split_first().context("missing observation")?;
        let mut first = private::decrypt(key, &first.body, Observation::SCHEMA)?;
        let end = first
            .iter()
            .position(|b| *b == b'\n')
            .context("missing producer evidence")?;
        let observation: Signed<Observation> = serde_json::from_slice(&first[..end])?;
        ensure!(
            observation.body.sequence == body.sequence,
            "wrong observation sequence"
        );
        first.drain(..=end);
        let mut values = vec![first];
        for record in rest {
            values.push(private::decrypt(key, &record.body, &self.schema)?);
        }
        Ok((self.verify(&observation, &values)?, bytes, values))
    }
}

/// Local signing authority for one grant. Pin the current assignment, policy,
/// producer credential and application schema independently of producer input.
/// Keep one instance per stream and persist every issued batch before release.
/// On restart replay those batches through [Self::restore] before signing.
pub struct ContributionSigner<'a, S> {
    owner: &'a S,
    pub(crate) approval: Approval,
    remaining: u64,
    key: &'a [u8; 32],
    issued: Vec<(Address, Signed<Batch>)>,
}

impl<'a, S: Signer> ContributionSigner<'a, S> {
    pub fn new(
        owner: &'a S,
        pin: PinnedRoute,
        policy: &Policy,
        approval: &Signed<Change>,
        producer: Credential,
        schema: &str,
        key: &'a [u8; 32],
    ) -> Result<Self> {
        let approval = Approval::new(owner.credential(), pin, policy, approval, producer, schema)?;
        Ok(Self {
            owner,
            remaining: approval.bytes,
            approval,
            key,
            issued: Vec::new(),
        })
    }

    fn check_next(&self, sequence: u64, bytes: u64) -> Result<()> {
        ensure!(
            sequence.checked_sub(1) == Some(self.issued.len() as u64),
            "sequence gap"
        );
        ensure!(
            sequence <= self.approval.policy.capacity
                && bytes <= self.remaining
                && bytes <= MAX_BATCH_BYTES as u64,
            "signing budget exceeded"
        );
        Ok(())
    }

    /// Use the owner's clock. A retry returns the original ciphertext and
    /// signatures. Only the IDS can check withdrawal, rate and available space
    /// at admission. The application is responsible for interpreting its bytes.
    pub fn seal(
        &mut self,
        now: u64,
        observation: &Signed<Observation>,
        values: &[Vec<u8>],
    ) -> Result<Signed<Batch>> {
        ensure!(
            now <= self.approval.through && self.owner.credential() == self.approval.credential,
            "expired or changed signing authority"
        );
        let reference = self.approval.verify(observation, values)?;
        let sequence = observation.body.sequence;
        if let Some((previous, batch)) = self.issued.get(usize::try_from(sequence - 1)?) {
            ensure!(*previous == reference, "conflicting observation");
            return Ok(batch.clone());
        }

        // Compact JSON never contains a literal line break. Everything after
        // the separator is the first binary member. Later members are raw.
        let mut first = serde_json::to_vec(observation)?;
        first.push(b'\n');
        first.extend_from_slice(&values[0]);
        let members = std::iter::once((Observation::SCHEMA, &first)).chain(
            values[1..]
                .iter()
                .map(|value| (self.approval.schema.as_str(), value)),
        );
        let bytes = members
            .clone()
            .map(|(schema, v)| private::OVERHEAD + schema.len() + v.len())
            .sum::<usize>() as u64;
        self.check_next(sequence, bytes)?;

        let mut records = Vec::with_capacity(values.len());
        for (position, (schema, member)) in members.enumerate() {
            let item = Batch::item(
                self.approval.route,
                self.approval.stream,
                sequence,
                position as u16,
            )?;
            let record = private::encrypt(self.key, 1, item, 0, schema, member)?;
            let signed = self.owner.sign(record.clone())?;
            ensure!(signed.body == record, "signer changed record");
            records.push(signed);
        }
        let batch = Batch {
            route: self.approval.route,
            grant: self.approval.grant,
            stream: self.approval.stream,
            sequence,
            records,
        };
        ensure!(
            batch.validate(self.approval.credential, &self.approval.policy)? == bytes,
            "wrong sealed size"
        );
        let signed = self.owner.sign(batch.clone())?;
        ensure!(signed.body == batch, "signer changed batch");
        signed.verify(self.approval.credential)?;
        self.remaining -= bytes;
        self.issued.push((reference, signed.clone()));
        Ok(signed)
    }

    /// Verify both signatures and return the original members in producer
    /// order. Check service acceptance separately before relying on history.
    pub fn open(&self, batch: &Signed<Batch>) -> Result<Vec<Vec<u8>>> {
        Ok(self.approval.recover(self.key, batch)?.2)
    }

    /// Rebuild the signing budget and retry evidence from saved signed batches
    /// in stream order, including batches awaiting a receipt.
    pub fn restore(&mut self, batch: &Signed<Batch>) -> Result<()> {
        let (reference, bytes, _) = self.approval.recover(self.key, batch)?;
        self.check_next(batch.body.sequence, bytes)?;
        self.remaining -= bytes;
        self.issued.push((reference, batch.clone()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Wallet,
        authorization::{Grant, Permission, Rights},
        contributions::{Action, Terms},
        profiles,
        resources::Collection,
    };
    use std::cell::Cell;

    struct Owner(Wallet, Cell<usize>);
    impl Signer for Owner {
        fn credential(&self) -> Credential {
            self.0.credential()
        }
        fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
            self.1.set(self.1.get() + 1);
            self.0.sign(body)
        }
    }

    #[test]
    fn owner_checks_before_signing_and_recovers_the_same_batch() -> Result<()> {
        let owner = Owner(Wallet::new()?, Cell::new(0));
        let producer = Wallet::new()?;
        let network = Wallet::new()?.credential();
        let route = Route {
            network: network.id,
            collection: Collection {
                subject: owner.id(),
                collection: Id::new()?,
            },
            provider: Wallet::new()?.credential(),
            assignment: 1,
        };
        let policy = Policy {
            schema: private::SCHEMA.into(),
            capacity: 5,
            retry_seconds: 60,
        };
        let grant = owner.0.sign(Grant {
            issuance: Id::new()?,
            network,
            subject: producer.id().into(),
            service: route.provider.id,
            profile: profiles::CONTRIBUTIONS.into(),
            scope: route.collection.scope()?,
            rights: Rights::Direct(vec![Permission::Command("Append".into())]),
            through: 100,
        })?;
        let reference = grant.reference()?;
        let stream = Id::new()?;
        let approval = owner.0.sign(Change {
            route,
            id: Id::new()?,
            action: Action::Grant {
                grant: Box::new(grant),
                terms: Terms {
                    stream,
                    bytes: 3600,
                    per_minute: 1,
                },
            },
        })?;
        let mut key = crypto::random::<32>()?;
        let recovery = crypto::random()?;
        let context = approval.reference()?;
        let backup = crypto::aead::seal(&recovery, context.as_bytes(), &key)?;
        let other_key = crypto::random()?;
        let schema = "weather/reading/1";
        let trusted = |route: Route, approval: &Signed<Change>| {
            ContributionSigner::new(
                &owner,
                route.pin(network)?,
                &policy,
                approval,
                producer.credential(),
                schema,
                &key,
            )
        };
        assert!(
            trusted(
                Route {
                    assignment: 2,
                    ..route
                },
                &approval
            )
            .is_err()
        );
        let mut modified = approval.clone();
        modified.body.id = Id::new()?;
        assert!(trusted(route, &modified).is_err());
        let mut signer = trusted(route, &approval)?;
        let prepare = |sequence, values: &[Vec<u8>]| {
            Observation::prepare(
                &producer, route, reference, stream, sequence, schema, values,
            )
        };
        let values = vec![[10, 255, 0].repeat(450), b"rain".to_vec()];
        let request = prepare(1, &values)?;
        assert!(prepare(1, &vec![vec![1]; MAX_MEMBERS + 1]).is_err());
        assert!(signer.seal(101, &request, &values).is_err());
        assert!(signer.seal(100, &prepare(2, &values)?, &values).is_err());
        let rotated = Wallet::for_id(producer.id())?.sign(request.body.clone())?;
        assert!(signer.seal(100, &rotated, &values).is_err());
        let mut other = request.body.clone();
        other.stream = Id::new()?;
        assert!(signer.seal(100, &producer.sign(other)?, &values).is_err());
        let mut wrong = request.body.clone();
        wrong.schema = "notes/letter/1".into();
        assert!(signer.seal(100, &producer.sign(wrong)?, &values).is_err());
        let oversized = vec![vec![1; MAX_BATCH_BYTES]];
        assert!(
            signer
                .seal(100, &prepare(1, &oversized)?, &oversized)
                .is_err()
        );
        let mut changed = values.clone();
        changed.reverse();
        assert!(signer.seal(100, &request, &changed).is_err());
        assert_eq!(owner.1.get(), 0);

        let batch = signer.seal(100, &request, &values)?;
        assert_eq!(owner.1.get(), 3);
        assert_eq!(signer.open(&batch)?, values);
        assert!(signer.seal(100, &prepare(1, &changed)?, &changed).is_err());
        assert!(private::decrypt(&other_key, &batch.body.records[1].body, schema).is_err());
        drop(signer);

        crypto::wipe(&mut key);
        let saved = crypto::aead::open(&recovery, context.as_bytes(), &backup)?;
        let recovered = saved.as_slice().try_into()?;
        let mut restored = ContributionSigner::new(
            &owner,
            route.pin(network)?,
            &policy,
            &approval,
            producer.credential(),
            schema,
            recovered,
        )?;
        restored.restore(&batch)?;
        assert_eq!(restored.seal(100, &request, &values)?, batch);
        assert!(restored.seal(100, &prepare(2, &values)?, &values).is_err());
        assert_eq!(owner.1.get(), 3);

        // Even a valid owner signature on a different second member fails
        // the producer's commitment carried by the first.
        let mut altered = batch.body;
        let item = altered.records[1].body.item;
        altered.records[1] = owner
            .0
            .sign(private::encrypt(recovered, 1, item, 0, schema, b"sun")?)?;
        assert!(restored.open(&owner.0.sign(altered)?).is_err());
        Ok(())
    }
}
