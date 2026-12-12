//! Portable evidence. A calculation explains earnings. Its separate instruction
//! discloses only what the selected custodian needs to post the obligation.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use {
    circuit::{Caller, Pattern},
    crypto::{Address, Signed, Statement, Wallet},
    funding::{Funding, Instruction, Posting, Unit},
    orders::{
        Completion, HistoricalAuthority, Inspection, OrderId, OrderRecord, Price,
        historical_authority,
    },
    store::{Aggregate, Stream},
};

use crypto::Credential;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parties {
    pub owner: Credential,
    pub runner: Credential,
    pub clearer: Credential,
    pub custodian: Credential,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pickup {
    pub order: OrderId,
    pub terms: Address,
    pub completion: Address,
    pub observed: Inspection,
}
impl Statement for Pickup {
    const SCHEMA: &'static str = "file-share/pickup/1";
}
impl Pickup {
    pub fn after_reading(
        reader: &Wallet,
        result: &Signed<Completion>,
        bytes: &[u8],
    ) -> Result<Signed<Self>> {
        let observed = Inspection {
            bytes: bytes.len() as u64,
            digest: Address::of(bytes),
        };
        ensure!(
            observed == result.body.output,
            "received bytes differ from inspected output"
        );
        reader.sign(Pickup {
            order: result.body.order,
            terms: result.body.terms,
            completion: result.reference()?,
            observed,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub order: OrderRecord,
    pub reservation: Signed<Funding>,
    pub completion: Signed<Completion>,
    pub pickup: Signed<Pickup>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calculation {
    pub order: OrderId,
    pub offer: Address,
    pub recorded: Address,
    pub completion: Address,
    pub pickup: Address,
    pub price: Price,
    pub eligible_kib: u64,
    pub earned: u64,
}
impl Statement for Calculation {
    const SCHEMA: &'static str = "clearing/calculation/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    pub calculation: Signed<Calculation>,
    pub instruction: Signed<Instruction>,
}

impl Evidence {
    /// The caller supplies previously recognized providers independently of the bundle.
    fn calculate(&self, pins: Parties) -> Result<(Calculation, Instruction)> {
        let order = &self.order;
        let offer = &order.offer;
        let terms = &offer.body;
        ensure!(
            historical_authority(
                offer,
                &order.grant,
                &order.acceptance,
                Some(&order.recorded),
                pins.runner,
                pins.owner
            )? == HistoricalAuthority::Established,
            "historical authority undetermined"
        );
        let reference = offer.reference()?;
        self.reservation.verify(pins.custodian)?;
        let fund = &self.reservation.body;
        ensure!(
            terms.clearer == pins.clearer
                && terms.custodian == pins.custodian
                && fund.clearer == pins.clearer
                && fund.custodian == pins.custodian,
            "provider selection mismatch"
        );
        ensure!(
            fund.order == terms.order
                && fund.offer == reference
                && fund.payer == pins.owner
                && fund.payee == pins.runner
                && fund.limit == terms.cap()?
                && fund.arbiter == terms.arbiter
                && fund.unit == Unit::CooperativeCredit
                && fund.through == terms.pickup_until,
            "wrong reservation for accepted terms"
        );
        self.completion.verify(pins.runner)?;
        let result = &self.completion.body;
        ensure!(
            result.order == terms.order && result.terms == reference && result.input == terms.input,
            "completion describes a different job"
        );
        ensure!(
            result.eligible_kib == result.output.bytes.div_ceil(1024)
                && result.eligible_kib <= terms.max_kib,
            "ineligible usage"
        );
        self.pickup.verify(terms.collector)?;
        let ack = &self.pickup.body;
        let completion = self.completion.reference()?;
        ensure!(
            ack.order == terms.order
                && ack.terms == reference
                && ack.completion == completion
                && ack.observed == result.output,
            "pickup and completion disagree"
        );
        let earned = terms.price.amount(result.eligible_kib)?;
        let calculation = Calculation {
            order: terms.order,
            offer: reference,
            recorded: order.recorded.reference()?,
            completion,
            pickup: self.pickup.reference()?,
            price: terms.price,
            eligible_kib: result.eligible_kib,
            earned,
        };
        let instruction = Instruction {
            order: terms.order,
            reservation: self.reservation.reference()?,
            payee: pins.runner.id,
            unit: fund.unit,
            amount: earned,
        };
        Ok((calculation, instruction))
    }
}

#[derive(Serialize, Deserialize)]
enum ClearingEvent {
    FeeEarned(Settlement),
}
#[derive(Default)]
struct Earnings(BTreeMap<OrderId, Settlement>);
impl Aggregate for Earnings {
    type Event = ClearingEvent;
    fn apply(&mut self, event: &ClearingEvent) {
        let ClearingEvent::FeeEarned(settlement) = event;
        self.0
            .insert(settlement.instruction.body.order, settlement.clone());
    }
}
pub struct Clearinghouse<'a> {
    signer: &'a Wallet,
    stream: Stream<Earnings>,
    pins: Parties,
}
impl<'a> Clearinghouse<'a> {
    pub fn at(root: &Path, signer: &'a Wallet, pins: Parties) -> Self {
        Self {
            signer,
            stream: Stream::new(root.join(signer.id().to_string()).join("clearing")),
            pins,
        }
    }
    pub fn assess(&self, caller: &Caller, evidence: Evidence) -> Result<Settlement> {
        caller.for_service(self.signer.credential(), Pattern::Command)?;
        ensure!(
            self.pins.clearer == self.signer.credential(),
            "wrong clearinghouse for this agreement"
        );
        let (calculation, instruction) = evidence.calculate(self.pins)?;
        self.stream.decide(|s, _| {
            if let Some(old) = s.0.get(&instruction.order) {
                ensure!(
                    old.calculation.body == calculation && old.instruction.body == instruction,
                    "conflicting settlement evidence"
                );
                return Ok((None, old.clone()));
            }
            let settlement = Settlement {
                calculation: self.signer.sign(calculation)?,
                instruction: self.signer.sign(instruction)?,
            };
            Ok((
                Some(ClearingEvent::FeeEarned(settlement.clone())),
                settlement,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptBundle {
    pub evidence: Evidence,
    pub settlement: Settlement,
    pub execution: Signed<Posting>,
}
impl ReceiptBundle {
    pub fn verify(&self, pins: Parties) -> Result<()> {
        let (calculation, instruction) = self.evidence.calculate(pins)?;
        self.settlement.calculation.verify(pins.clearer)?;
        self.settlement.instruction.verify(pins.clearer)?;
        ensure!(
            self.settlement.calculation.body == calculation
                && self.settlement.instruction.body == instruction,
            "calculation or instruction mismatch"
        );
        self.execution.verify(pins.custodian)?;
        let expected = Posting {
            instruction: self.settlement.instruction.reference()?,
            order: instruction.order,
            payee: instruction.payee,
            unit: instruction.unit,
            paid: instruction.amount,
            released: self.evidence.reservation.body.limit - instruction.amount,
        };
        ensure!(
            self.execution.body == expected,
            "posting disagrees with instruction"
        );
        Ok(())
    }
}
