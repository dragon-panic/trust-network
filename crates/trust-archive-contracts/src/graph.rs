//! A bounded stock order. A supplier and buyer derive the same inventory
//! independently. Applications never tell the supplier which hashes to trust.
use crate::{
    market::Block,
    merkle::Node,
    paid::{Accounts, Settlement},
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use funding::{Funding, Instruction, Unit};
use orders::OrderId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_NODES: usize = 256;
pub const MAX_DATA: u32 = 8192;
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Selection {
    Range { first: u32, count: u8 },
    Whole,
    Seed { through: u64 },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub operation: Id,
    pub buyer: Credential,
    pub root: Address,
    pub selection: Selection,
    pub ceiling: u64,
    pub deadline: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    pub commitment: Address,
    pub positions: u32,
    pub nodes: u32,
    pub leaves: u32,
    pub bytes: u64,
}

pub struct Verified {
    pub blocks: BTreeMap<Address, u32>,
    pub inventory: Inventory,
}

struct Walk<'a> {
    blocks: BTreeMap<Address, u32>,
    bytes: u64,
    leaves: u32,
    nodes: usize,
    get: &'a mut dyn FnMut(Address) -> Result<Vec<u8>>,
    first: u32,
    end: u32,
}

impl Walk<'_> {
    fn add(&mut self, block: Block) -> Result<()> {
        if let Some(n) = self.blocks.insert(block.hash, block.bytes) {
            ensure!(n == block.bytes, "conflicting size");
        } else {
            self.bytes += u64::from(block.bytes);
            ensure!(self.bytes <= MAX_BYTES, "graph order byte limit");
        }
        Ok(())
    }

    fn visit(&mut self, node: Node, mut start: u32) -> Result<()> {
        for (i, edge) in node.children().iter().enumerate() {
            if start >= self.end {
                break;
            }
            let next = start + edge.positions;
            if next > self.first {
                let hash = edge.hash;
                if node.height() > 0 {
                    self.nodes += 1;
                    ensure!(self.nodes <= MAX_NODES, "graph order node limit");
                    let bytes = (self.get)(hash).with_context(|| format!("missing node {hash}"))?;
                    let child = node.branch(i, &bytes)?;
                    self.add(Block::of(&bytes)?)?;
                    self.visit(child, start)?;
                } else if !self.blocks.contains_key(&hash) {
                    let size = node.mode().size();
                    ensure!(
                        self.bytes + size as u64 <= MAX_BYTES,
                        "graph order byte limit"
                    );
                    let bytes = (self.get)(hash).with_context(|| format!("missing leaf {hash}"))?;
                    ensure!(
                        bytes.len() == size && Address::of(&bytes) == hash,
                        "wrong leaf {hash}"
                    );
                    self.add(Block {
                        hash,
                        bytes: size as u32,
                    })?;
                    self.leaves += 1;
                } else {
                    ensure!(
                        self.blocks[&hash] as usize == node.mode().size(),
                        "wrong leaf size"
                    );
                }
            }
            start = next;
        }
        Ok(())
    }
}

impl Request {
    pub fn live(&self, now: u64) -> Result<()> {
        ensure!(
            self.ceiling > 0
                && self.deadline > now
                && self.deadline - now <= crate::market::QUOTE_SECONDS,
            "invalid order deadline or ceiling"
        );
        if let Selection::Seed { through } = self.selection {
            ensure!(
                through > self.deadline,
                "term must outlast acceptance window"
            );
        }
        Ok(())
    }
    pub fn verify(&self, mut get: impl FnMut(Address) -> Result<Vec<u8>>) -> Result<Verified> {
        let data = get(self.root).with_context(|| format!("missing root {}", self.root))?;
        let root = Node::root(self.root, &data)?;
        let (first, end) = match self.selection {
            Selection::Range { first, count } => {
                let end = crate::merkle::PositionRange {
                    root: self.root,
                    first,
                    count,
                }
                .end()?;
                ensure!(end <= root.positions(), "range exceeds graph");
                (first, end)
            }
            _ => (0, root.positions()),
        };
        ensure!(end - first <= MAX_DATA, "graph order position limit");
        let mut walk = Walk {
            blocks: BTreeMap::new(),
            bytes: 0,
            leaves: 0,
            nodes: 1,
            first,
            end,
            get: &mut get,
        };
        walk.add(Block::of(&data)?)?;
        walk.visit(root, 0)?;
        let mut encoded = b"archive/inventory/graph/1".to_vec();
        for (hash, size) in &walk.blocks {
            encoded.extend(hash.as_bytes());
            encoded.extend(size.to_be_bytes());
        }
        let inventory = Inventory {
            commitment: Address::of(&encoded),
            positions: end - first,
            nodes: walk.blocks.len() as u32 - walk.leaves,
            leaves: walk.leaves,
            bytes: walk.bytes,
        };
        Ok(Verified {
            blocks: walk.blocks,
            inventory,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub request: Request,
    pub inventory: Inventory,
    pub price: u64,
}
impl Statement for Quote {
    const SCHEMA: &'static str = "archive/graph-quote/1";
}
impl Quote {
    pub fn check(&self) -> Result<()> {
        let i = &self.inventory;
        ensure!(
            (1..=self.request.ceiling).contains(&self.price)
                && (1..=MAX_NODES as u32).contains(&i.nodes)
                && i.leaves <= i.positions
                && i.positions <= MAX_DATA
                && i.bytes <= MAX_BYTES,
            "invalid graph quote"
        );
        match self.request.selection {
            Selection::Range { count, first } => {
                crate::merkle::PositionRange {
                    root: self.request.root,
                    first,
                    count,
                }
                .end()?;
                ensure!(i.positions == u32::from(count), "wrong range length");
            }
            Selection::Seed { through } => ensure!(through > self.request.deadline, "expired term"),
            Selection::Whole => {}
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Approval(pub Signed<Quote>);
impl Statement for Approval {
    const SCHEMA: &'static str = "archive/graph-order/1";
}

pub fn terms(pins: Accounts, approval: &Signed<Approval>) -> Result<Funding> {
    let quote = &approval.body.0;
    let r = &quote.body.request;
    quote.verify(quote.issuer)?;
    approval.verify(r.buyer)?;
    quote.body.check()?;
    ensure!(
        quote.issuer.id != r.buyer.id && pins.clearer.id != pins.custodian.id,
        "invalid graph parties"
    );
    Ok(Funding {
        order: OrderId {
            production: r.buyer.id,
            reference: Id::for_obligation(Address::of(
                &[
                    b"archive/graph-order/1".as_slice(),
                    r.operation.to_string().as_bytes(),
                ]
                .concat(),
            )),
        },
        offer: approval.reference()?,
        payer: r.buyer,
        payee: quote.issuer,
        clearer: pins.clearer,
        arbiter: pins.clearer,
        custodian: pins.custodian,
        unit: Unit::CooperativeCredit,
        limit: quote.body.price,
        through: r
            .deadline
            .checked_add(300)
            .context("claim window overflow")?,
    })
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Funded {
    pub approval: Signed<Approval>,
    pub funds: Signed<Funding>,
}

impl Funded {
    pub fn check(&self, pins: Accounts, buyer: Credential, seller: Credential) -> Result<&Quote> {
        self.funds.verify(pins.custodian)?;
        ensure!(
            self.funds.body == terms(pins, &self.approval)?
                && self.funds.body.payer == buyer
                && self.funds.body.payee == seller,
            "wrong graph reservation"
        );
        Ok(&self.approval.body.0.body)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub reservation: Address,
    pub accepted: u64,
}
impl Statement for Receipt {
    const SCHEMA: &'static str = "archive/graph-accepted/1";
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Ack(pub Address);
impl Statement for Ack {
    const SCHEMA: &'static str = "archive/graph-verified/1";
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub funded: Funded,
    pub receipt: Signed<Receipt>,
    pub ack: Signed<Ack>,
}

impl Claim {
    pub fn instruction(&self, pins: Accounts) -> Result<Instruction> {
        let quote = self
            .funded
            .check(pins, self.ack.issuer, self.receipt.issuer)?;
        self.receipt.verify(self.receipt.issuer)?;
        self.ack.verify(self.ack.issuer)?;
        let funds = &self.funded.funds;
        ensure!(
            self.receipt.body.accepted < quote.request.deadline
                && self.receipt.body.reservation == funds.reference()?
                && self.ack.body.0 == self.receipt.reference()?,
            "unmatched graph evidence"
        );
        Ok(Instruction {
            order: funds.body.order,
            reservation: funds.reference()?,
            payee: funds.body.payee.id,
            unit: funds.body.unit,
            amount: funds.body.limit,
        })
    }
    pub fn check(&self, pins: Accounts, settlement: &Settlement) -> Result<()> {
        settlement.check_instruction(pins, self.instruction(pins)?)
    }
}
