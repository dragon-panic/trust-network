use super::{SCHEMA, Stream};
use crate::{
    Address, Result, Signed, Signer, Statement,
    activity::Snapshot,
    contribution_signer::{ContributionSigner, Observation},
    contributions::{Batch, MAX_BATCH_BYTES, Receipt},
    resources::private,
};
use anyhow::{Context, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum Block {
    UnavailableKey,
    Quota,
    UnavailableReceipt,
    Withdrawn,
    Expired,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Status {
    Empty,
    AwaitingSignature,
    AwaitingDelivery,
    Unknown,
    Confirmed,
    Expired,
    Blocked(Block),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    observation: Signed<Observation>,
    value: String,
}

impl Pending {
    fn verify(&self, stream: &Stream, sequence: u64) -> Result<[Vec<u8>; 1]> {
        let values = [self.value.as_bytes().to_vec()];
        let overhead = private::OVERHEAD
            + Observation::SCHEMA.len()
            + 1
            + serde_json::to_vec(&self.observation)?.len();
        ensure!(
            overhead + self.value.len() <= MAX_BATCH_BYTES,
            "activity snapshot too large"
        );
        ensure!(
            sequence == self.observation.body.sequence(),
            "wrong activity sequence"
        );
        stream.0.verify(&self.observation, &values)?;
        stream.decode(&values[0])?;
        Ok(values)
    }
}

/// Run inside the trusted signer. Persist each issued batch there before
/// releasing it. The private request must travel over a protected channel.
pub fn sign(
    now: u64,
    signer: &mut ContributionSigner<'_, impl Signer>,
    request: &[u8],
) -> Result<Signed<Batch>> {
    ensure!(signer.approval.schema == SCHEMA, "wrong activity schema");
    let pending: Pending = serde_json::from_slice(request)?;
    let stream = Stream(signer.approval.clone());
    let values = pending.verify(&stream, pending.observation.body.sequence())?;
    signer.seal(now, &pending.observation, &values)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Work {
    Prepare(Pending),
    Deliver(Signed<Batch>),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    binding: Address,
    capacity: usize,
    confirmed: u64,
    queue: VecDeque<Work>,
    attempts: u64,
    blocked: Option<Block>,
}

/// A single writer's FIFO. Hold an exclusive storage lock. After each
/// mutation atomically save [Self::encode] in protected storage *before*
/// releasing work. On storage failure reload the last durable state.
pub struct Outbox {
    stream: Stream,
    state: State,
}

impl Outbox {
    pub fn new(stream: &Stream, capacity: usize) -> Result<Self> {
        ensure!(
            capacity <= crate::contributions::MAX_BATCHES as usize,
            "activity queue too large"
        );
        Ok(Self {
            stream: stream.clone(),
            state: State {
                binding: Address::of(&serde_json::to_vec(&stream.0)?),
                capacity,
                confirmed: 0,
                queue: VecDeque::new(),
                attempts: 0,
                blocked: None,
            },
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(&self.state)?)
    }

    /// Restore from authenticated local storage. Refuse even a valid saved
    /// queue under a different grant, signing key, policy or assignment.
    pub fn decode(stream: &Stream, bytes: &[u8]) -> Result<Self> {
        let state: State = serde_json::from_slice(bytes)?;
        let mut out = Self::new(stream, state.capacity)?;
        ensure!(
            state.binding == out.state.binding
                && state.queue.len() <= state.capacity
                && state.confirmed.saturating_add(state.queue.len() as u64)
                    <= stream.0.policy.capacity
                && (state.attempts == 0 || matches!(state.queue.front(), Some(Work::Deliver(_))))
                && (state.blocked.is_none() || !state.queue.is_empty()),
            "invalid or misplaced activity queue"
        );
        for (i, work) in state.queue.iter().enumerate() {
            let sequence = state.confirmed + i as u64 + 1;
            match work {
                Work::Prepare(pending) => {
                    pending.verify(stream, sequence)?;
                }
                Work::Deliver(batch) => {
                    ensure!(i == 0, "out-of-order signed batch");
                    out.verify(batch, sequence)?;
                }
            }
        }
        out.state = state;
        Ok(out)
    }

    pub fn status(&self) -> Status {
        match self.state.blocked {
            Some(Block::Expired) => return Status::Expired,
            Some(reason) => return Status::Blocked(reason),
            None => {}
        }
        match self.state.queue.front() {
            None if self.state.confirmed > 0 => Status::Confirmed,
            None => Status::Empty,
            Some(Work::Prepare(_)) => Status::AwaitingSignature,
            Some(Work::Deliver(_)) if self.state.attempts > 0 => Status::Unknown,
            Some(Work::Deliver(_)) => Status::AwaitingDelivery,
        }
    }

    /// Dispatch preparations for the head, including unresolved attempts
    /// even when a later refusal blocks further work.
    pub fn attempts(&self) -> u64 {
        self.state.attempts
    }

    pub fn block(&mut self, reason: Block) -> Result<()> {
        ensure!(
            !self.state.queue.is_empty() && self.state.blocked.is_none(),
            "no active work"
        );
        self.state.blocked = Some(reason);
        Ok(())
    }

    pub fn resume(&mut self) -> Result<()> {
        ensure!(
            !matches!(self.state.blocked, Some(Block::Expired | Block::Withdrawn)),
            "authority ended"
        );
        self.state.blocked = None;
        Ok(())
    }

    pub fn enqueue(&mut self, producer: &impl Signer, snapshot: &Snapshot) -> Result<()> {
        ensure!(
            self.state.queue.len() < self.state.capacity,
            "activity queue full"
        );
        ensure!(
            !matches!(self.state.blocked, Some(Block::Expired | Block::Withdrawn)),
            "authority ended"
        );
        let approved = &self.stream.0;
        let sequence = self.state.confirmed + self.state.queue.len() as u64 + 1;
        ensure!(
            sequence <= approved.policy.capacity,
            "activity capacity exhausted"
        );
        ensure!(
            producer.credential() == approved.producer,
            "wrong reporting device"
        );
        let values = [snapshot.encode()?];
        self.stream.decode(&values[0])?;
        let observation = Observation::prepare(
            producer,
            approved.route,
            approved.grant,
            approved.stream,
            sequence,
            SCHEMA,
            &values,
        )?;
        let [value] = values;
        let pending = Pending {
            observation,
            value: String::from_utf8(value)?,
        };
        pending.verify(&self.stream, sequence)?;
        self.state.queue.push_back(Work::Prepare(pending));
        Ok(())
    }

    pub fn signing_request(&self) -> Result<Vec<u8>> {
        ensure!(self.state.blocked.is_none(), "activity blocked");
        let Some(Work::Prepare(pending)) = self.state.queue.front() else {
            bail!("no unsigned activity")
        };
        Ok(serde_json::to_vec(pending)?)
    }

    fn verify(&self, batch: &Signed<Batch>, sequence: u64) -> Result<()> {
        let approved = &self.stream.0;
        let b = &batch.body;
        ensure!(
            b.route == approved.route
                && b.stream == approved.stream
                && b.grant == approved.grant
                && b.sequence == sequence
                && b.records.len() == 1,
            "unrelated signed batch"
        );
        batch.verify(approved.credential)?;
        b.validate(approved.credential, &approved.policy)?;
        Ok(())
    }

    /// The owner signer issues exactly one sealed batch for a sequence.
    /// The producer can verify its envelope without any decryption key.
    pub fn signed(&mut self, batch: Signed<Batch>) -> Result<()> {
        ensure!(
            self.status() == Status::AwaitingSignature,
            "no pending signature"
        );
        self.verify(&batch, self.state.confirmed + 1)?;
        self.state.queue[0] = Work::Deliver(batch);
        Ok(())
    }

    fn active(&mut self, now: u64) -> Result<()> {
        ensure!(self.state.blocked.is_none(), "activity blocked");
        if now > self.stream.0.through {
            self.block(Block::Expired)?;
            bail!("activity authority expired");
        }
        Ok(())
    }

    /// Convenience for a colocated owner signer.
    pub fn seal(
        &mut self,
        now: u64,
        signer: &mut ContributionSigner<'_, impl Signer>,
    ) -> Result<()> {
        self.active(now)?;
        let batch = sign(now, signer, &self.signing_request()?)?;
        self.signed(batch)
    }

    /// Mark an uncertain send before handing out the exact original batch.
    pub fn attempt(&mut self, now: u64) -> Result<Signed<Batch>> {
        self.active(now)?;
        let Some(Work::Deliver(batch)) = self.state.queue.front() else {
            bail!("no signed activity")
        };
        self.state.attempts = self
            .state
            .attempts
            .checked_add(1)
            .context("attempt overflow")?;
        Ok(batch.clone())
    }

    /// A late receipt may resolve even a blocked or expired submission.
    pub fn confirm(&mut self, receipt: &Signed<Receipt>) -> Result<()> {
        let Some(Work::Deliver(batch)) = self.state.queue.front() else {
            bail!("no signed activity")
        };
        receipt.verify(self.stream.0.route.provider)?;
        ensure!(
            receipt.body.batch == batch.reference()?,
            "unrelated activity receipt"
        );
        self.state.confirmed = batch.body.sequence;
        self.state.queue.pop_front();
        self.state.attempts = 0;
        if self.state.queue.is_empty()
            || !matches!(self.state.blocked, Some(Block::Expired | Block::Withdrawn))
        {
            self.state.blocked = None;
        }
        Ok(())
    }
}
