//! Small optional application profiles used to exercise independent policies.
use crate::{
    circuit::{Caller, Pattern},
    clearing::Pickup,
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    identity::Descriptor,
    store::{Aggregate, Stream},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
struct Listings(BTreeMap<Id, Signed<Descriptor>>);
impl Aggregate for Listings {
    type Event = Signed<Descriptor>;
    fn apply(&mut self, listed: &Self::Event) {
        self.0.insert(listed.issuer.id, listed.clone());
    }
}
pub struct Discovery {
    service: Credential,
    stream: Stream<Listings>,
}
impl Discovery {
    pub fn at(root: &Path, service: Credential) -> Self {
        Self {
            service,
            stream: Stream::new(root.join(service.id.to_string()).join("discovery")),
        }
    }
    pub fn publish(&self, caller: &Caller, descriptor: Signed<Descriptor>) -> Result<()> {
        descriptor.verify(caller.for_service(self.service, Pattern::Command)?)?;
        self.stream.decide(|s, _| {
            let event = (s.0.get(&descriptor.issuer.id) != Some(&descriptor)).then_some(descriptor);
            Ok((event, ()))
        })
    }
    pub fn find(&self, caller: &Caller, profile: &str) -> Result<Vec<Signed<Descriptor>>> {
        caller.for_service(self.service, Pattern::Query)?;
        Ok(self
            .stream
            .state()?
            .0
            .into_values()
            .filter(|d| d.body.profile == profile)
            .collect())
    }
}

/// This consumer credits observations only from its selected witnesses. The
/// original portable acknowledgment remains available for inspection.
pub fn reputation_reference(
    pickup: &Signed<Pickup>,
    witnesses: &[Credential],
) -> Result<Option<Signed<Pickup>>> {
    let Some(witness) = witnesses.iter().find(|c| **c == pickup.issuer) else {
        return Ok(None);
    };
    pickup.verify(*witness)?;
    Ok(Some(pickup.clone()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy {
    pub reservation: Address,
    pub assessor: Credential,
    pub beneficiary: Id,
    pub cap: u64,
}
impl Statement for Policy {
    const SCHEMA: &'static str = "insurance/coverage/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loss {
    pub reservation: Address,
    pub credits: u64,
}
impl Statement for Loss {
    const SCHEMA: &'static str = "insurance/assessed-loss/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Indemnity {
    pub policy: Address,
    pub assessment: Address,
    pub beneficiary: Id,
    pub credits: u64,
}
impl Statement for Indemnity {
    const SCHEMA: &'static str = "insurance/indemnity/1";
}

pub fn assess_loss(
    insurer: &Wallet,
    policy: &Signed<Policy>,
    loss: &Signed<Loss>,
) -> Result<Signed<Indemnity>> {
    policy.verify(insurer.credential())?;
    loss.verify(policy.body.assessor)?;
    ensure!(
        loss.body.reservation == policy.body.reservation,
        "loss outside coverage"
    );
    insurer.sign(Indemnity {
        policy: policy.reference()?,
        assessment: loss.reference()?,
        beneficiary: policy.body.beneficiary,
        credits: loss.body.credits.min(policy.body.cap),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admission {
    pub route: Id,
    pub message: Id,
    pub digest: Address,
    pub size: u64,
}
impl Statement for Admission {
    const SCHEMA: &'static str = "relay/admission/1";
}
#[derive(Serialize, Deserialize)]
enum RelayEvent {
    Admitted {
        receipt: Signed<Admission>,
        frame: Vec<u8>,
    },
    Acknowledged(Id),
}
#[derive(Default)]
struct Queue {
    waiting: BTreeMap<Id, Vec<u8>>,
    receipts: BTreeMap<Id, Signed<Admission>>,
}
impl Aggregate for Queue {
    type Event = RelayEvent;
    fn apply(&mut self, event: &RelayEvent) {
        match event {
            RelayEvent::Admitted { receipt, frame } => {
                self.waiting.insert(receipt.body.message, frame.clone());
                self.receipts.insert(receipt.body.message, receipt.clone());
            }
            RelayEvent::Acknowledged(id) => {
                self.waiting.remove(id);
            }
        }
    }
}
/// A negotiated one-message store-and-forward route. A recipient confirms
/// removal only after delivery. An interrupted pull can retrieve the same frame.
pub struct Relay<'a> {
    signer: &'a Wallet,
    route: Id,
    sender: Credential,
    receiver: Credential,
    limit: usize,
    stream: Stream<Queue>,
}
impl<'a> Relay<'a> {
    pub fn at(
        root: &Path,
        signer: &'a Wallet,
        route: Id,
        sender: Credential,
        receiver: Credential,
        limit: usize,
    ) -> Self {
        Self {
            signer,
            route,
            sender,
            receiver,
            limit,
            stream: Stream::new(
                root.join(signer.id().to_string())
                    .join("relays")
                    .join(route.to_string()),
            ),
        }
    }
    pub fn enqueue(&self, caller: &Caller, id: Id, frame: Vec<u8>) -> Result<Signed<Admission>> {
        ensure!(
            caller.for_service(self.signer.credential(), Pattern::Command)? == self.sender,
            "wrong route sender"
        );
        ensure!(frame.len() <= self.limit, "relay byte cap exceeded");
        self.stream.decide(|s, _| {
            let digest = Address::of(&frame);
            if let Some(prior) = s.receipts.get(&id) {
                ensure!(prior.body.digest == digest, "relay message conflict");
                return Ok((None, prior.clone()));
            }
            ensure!(s.waiting.is_empty(), "relay queue full");
            let receipt = self.signer.sign(Admission {
                route: self.route,
                message: id,
                digest,
                size: frame.len() as u64,
            })?;
            Ok((
                Some(RelayEvent::Admitted {
                    receipt: receipt.clone(),
                    frame,
                }),
                receipt,
            ))
        })
    }
    pub fn pull(&self, caller: &Caller, id: Id) -> Result<Vec<u8>> {
        ensure!(
            caller.for_service(self.signer.credential(), Pattern::Query)? == self.receiver,
            "wrong route recipient"
        );
        self.stream
            .state()?
            .waiting
            .remove(&id)
            .context("no queued message")
    }
    pub fn acknowledge(&self, caller: &Caller, id: Id) -> Result<()> {
        ensure!(
            caller.for_service(self.signer.credential(), Pattern::Command)? == self.receiver,
            "wrong route recipient"
        );
        self.stream.decide(|s, _| {
            ensure!(s.receipts.contains_key(&id), "unknown relay message");
            Ok((
                s.waiting
                    .contains_key(&id)
                    .then_some(RelayEvent::Acknowledged(id)),
                (),
            ))
        })
    }
}
