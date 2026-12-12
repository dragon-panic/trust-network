use super::{
    Provider,
    custody::{Agreement, Custody, UploadReceipt},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::Path,
    process::{ChildStdin, ChildStdout},
};
use {
    circuit::Pattern,
    crypto::{Address, Signed, Wallet},
    runtime::Network,
    store::load,
    transport::with_channel,
    transport::{self, Channel},
    types::now,
};

#[derive(Serialize, Deserialize)]
pub enum Request {
    HavePublished(Address),
    Introduce(Box<Signed<Provider>>),
    Record(Box<Signed<super::tracker::Lease>>),
    RecordBatch(Vec<Signed<super::tracker::Lease>>),
    Find(super::tracker::Key),
    Status(Address),
    Quotes {
        root: Address,
        addresses: Vec<Address>,
    },
    Renew(Box<super::delivery::Renewal>),
    RevokeDelegation(Box<super::membership::Withdrawal>),
    Acknowledge(Signed<super::delivery::Ack>),
    Fetch(Box<super::delivery::FundedOrder>),
    Audit(super::retention::SignedChallenge),
    Accept(Signed<Agreement>),
    AcceptFunded(Box<(Signed<Agreement>, super::settlement::Prepayment)>),
    Put {
        agreement: Address,
        address: Address,
        block: Vec<u8>,
    },
    Finish(Address),
    End(Address),
    Have {
        root: Address,
        addresses: Vec<Address>,
    },
}
pub fn serve(lab: &Network, dir: &Path, input: impl Read, output: impl Write) -> Result<()> {
    let profile = super::offer(&dir.join("offer.json"))?;
    runtime::endpoint::serve_endpoint(
        lab,
        input,
        output,
        |target| {
            ensure!(target == profile.issuer, "wrong participant endpoint");
            Ok(("swarm".into(), load::<Wallet>(&dir.join("wallet.json"))?))
        },
        |_, host, caller, request| {
            let service = Custody::at(dir, host, &profile)?;
            let now = now()?;
            let tracker = super::tracker::Tracker::at(dir, host.credential());
            if matches!(
                request,
                Request::Quotes { .. } | Request::Find(_) | Request::Acknowledge(_)
            ) {
                cost::reply(0)?;
            }
            match request {
                Request::Quotes { root, addresses } => Ok(serde_json::to_value(
                    service.quotes(caller, root, &addresses, now)?,
                )?),
                Request::RevokeDelegation(withdrawal) => Ok(serde_json::to_value(
                    service.revoke_delegation(caller, *withdrawal)?,
                )?),
                Request::Renew(renewal) => Ok(serde_json::to_value(
                    service.renew(lab, caller, *renewal, now)?,
                )?),
                Request::Acknowledge(ack) => {
                    service.acknowledge(caller, ack)?;
                    Ok(Value::Null)
                }
                Request::Fetch(order) => {
                    let parcel = service.dispatch(lab, caller, &order, now)?;
                    cost::reply(parcel.bytes.len() as u64)?;
                    Ok(serde_json::to_value(parcel)?)
                }
                Request::Status(r) => Ok(serde_json::to_value(service.status(caller, r)?)?),
                Request::Audit(c) => Ok(serde_json::to_value(service.audit(
                    caller,
                    lab.attachment.role("observer")?,
                    &c,
                    now,
                )?)?),
                Request::HavePublished(address) => {
                    caller.for_service(host.credential(), Pattern::Query)?;
                    let published = tracker
                        .latest(super::tracker::Key::Block(address), host.id())?
                        .is_some_and(|l| !l.body.withdrawn && l.body.until > now);
                    Ok(Value::Bool(
                        published && service.available(None, &[address], now)?[0],
                    ))
                }
                Request::Introduce(peer) => {
                    tracker.introduce(lab, caller, *peer)?;
                    Ok(Value::Null)
                }
                Request::Find(key) => Ok(serde_json::to_value(tracker.find(caller, key, now)?)?),
                Request::RecordBatch(leases) => {
                    caller.for_service(host.credential(), Pattern::Command)?;
                    ensure!(
                        !leases.is_empty() && leases.len() <= 64,
                        "invalid lease batch size"
                    );
                    Ok(serde_json::to_value(
                        leases
                            .into_iter()
                            .map(|lease| tracker.record(lab, caller, lease, now).is_ok())
                            .collect::<Vec<_>>(),
                    )?)
                }
                Request::Record(lease) => {
                    tracker.record(lab, caller, *lease, now)?;
                    Ok(Value::Null)
                }
                Request::AcceptFunded(terms) => {
                    let (agreement, funds) = *terms;
                    funds.verify(lab, &profile, &agreement)?;
                    ensure!(
                        funds.installments.iter().all(|f| now <= f.body.through),
                        "installment funding expired"
                    );
                    Ok(serde_json::to_value(service.accept(
                        caller,
                        agreement,
                        Some(funds.reference()?),
                        now,
                    )?)?)
                }
                Request::Accept(a) => {
                    Ok(serde_json::to_value(service.accept(caller, a, None, now)?)?)
                }
                Request::Put {
                    agreement,
                    address,
                    block,
                } => {
                    service.put(caller, agreement, address, &block, now)?;
                    Ok(Value::Null)
                }
                Request::Finish(r) => Ok(serde_json::to_value(service.finish(caller, r, now)?)?),
                Request::End(r) => {
                    service.end(caller, r)?;
                    Ok(Value::Null)
                }
                Request::Have { root, addresses } => Ok(serde_json::to_value(
                    service.have(caller, root, &addresses, now)?,
                )?),
            }
        },
    )
}

pub enum Link<'a> {
    Local(&'a mut Channel<ChildStdout, ChildStdin>),
    Routed(Channel<transport::pipe::Pipe, transport::pipe::Pipe>),
}
impl Link<'_> {
    pub fn call<I: Serialize, O: serde::de::DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        msg: &I,
    ) -> Result<O> {
        match self {
            Self::Local(c) => c.call(pattern, msg),
            Self::Routed(c) => c.call(pattern, msg),
        }
    }
}
pub fn with_provider<T>(
    lab: &Network,
    actor: &Wallet,
    profile: &Signed<Provider>,
    operation: impl FnOnce(&mut Link<'_>) -> Result<T>,
) -> Result<T> {
    profile.verify(profile.issuer)?;
    if lab.access.is_some() {
        return operation(&mut Link::Routed(lab.channel(actor, profile.issuer)?));
    }
    let peer = [
        std::env::current_exe()?
            .with_file_name("trust-share")
            .into_os_string(),
        OsString::from("swarm"),
        OsString::from("serve"),
        lab.path.clone().into_os_string(),
        profile.body.endpoint.clone().into_os_string(),
    ];
    with_channel(
        &peer,
        lab.attachment.role("network")?.id,
        actor,
        profile.issuer,
        |channel| operation(&mut Link::Local(channel)),
    )
}
pub fn place(
    lab: &Network,
    actor: &Wallet,
    profile: &Signed<Provider>,
    agreement: &Signed<Agreement>,
    store: &cas::Blocks,
) -> Result<Signed<UploadReceipt>> {
    agreement.verify(actor.credential())?;
    let r = agreement.reference()?;
    super::custody::inventory(&agreement.body.inventory)?;
    ensure!(
        agreement.body.offer == profile.reference()?,
        "agreement references another offer"
    );
    with_provider(lab, actor, profile, |channel| {
        let status: Option<super::custody::CustodyStatus> =
            channel.call(Pattern::Query, &Request::Status(r))?;
        let (expected_funding, prior) = if let Some(state) = status {
            state
        } else {
            ensure!(now()? < agreement.body.end, "custody term expired");
            let (request, reference) = if profile.body.installment > 0 {
                let funds = super::settlement::prepay(lab, actor, profile, agreement)?;
                let reference = funds.reference()?;
                (
                    Request::AcceptFunded(Box::new((agreement.clone(), funds))),
                    Some(reference),
                )
            } else {
                (Request::Accept(agreement.clone()), None)
            };
            let accepted: Address = channel.call(Pattern::Command, &request)?;
            ensure!(accepted == r, "wrong agreement accepted");
            (reference, None)
        };
        let receipt = if let Some(receipt) = prior {
            receipt
        } else {
            for item in &agreement.body.inventory {
                let block = store.get(item.address)?;
                channel.call::<_, ()>(
                    Pattern::Command,
                    &Request::Put {
                        agreement: r,
                        address: item.address,
                        block,
                    },
                )?;
            }
            channel.call::<_, Signed<UploadReceipt>>(Pattern::Command, &Request::Finish(r))?
        };
        receipt.verify(profile.issuer)?;
        let (digest, bytes) = super::custody::inventory(&agreement.body.inventory)?;
        ensure!(
            receipt.body.prepayment == expected_funding
                && receipt.body.agreement == r
                && receipt.body.inventory == digest
                && receipt.body.stored_bytes == bytes
                && receipt.body.block_count == agreement.body.inventory.len() as u64,
            "wrong retained inventory"
        );
        Ok(receipt)
    })
}
