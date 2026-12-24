use super::*;
use client::{Answer, Decision, Question, Reply};
use crypto::{Address, Signed};
use directory::{Locator, Recognition, Registration};
use identity::IdentityData;
use protocol::authorization::Permission;
use protocol::resolution::{PrivateAnswer, PrivateQuery};
use protocol::resources::Request;
use serde::Deserialize;

fn decide(lab: &Network, role: &str, owner: &Wallet, decision: Decision) -> Result<Reply> {
    if role == "network" {
        let dir = lab.directory()?;
        return match decision {
            Decision::Observe(request) => {
                cost::count("directory_calls", "observation", 1);
                let Some(_permit) = public::Permit::acquire(&public::IRS) else {
                    return Ok(Reply::PublicBusy(public::busy(owner, owner.id())?));
                };
                Ok(Reply::Observed(Box::new(dir.observe(owner, &request)?)))
            }
            Decision::Resolve(request) => {
                cost::count("directory_calls", "public", 1);
                ensure!(
                    request.collection.is_none_or(|id| id == request.subject),
                    "private assignment"
                );
                Ok(Reply::Resolution(Box::new(dir.answer(owner, &request)?)))
            }
            Decision::Admit(opening) => {
                cost::count("directory_calls", "admit", 1);
                ensure!(
                    opening.body.network == owner.credential() && opening.body.supported(),
                    "wrong introduction"
                );
                let service = opening.body.service;
                let actor = dir.admission_credential(opening.issuer.id)?;
                opening.verify(actor)?;
                ensure!(
                    dir.admission_credential(service.id)? == service,
                    "unknown service credential"
                );
                Ncs::at(&lab.providers, owner.credential()).check(actor.id, service.id)?;
                if opening.body.service_profile == protocol::profiles::DIRECTORY {
                    Ok(Reply::DirectoryReadLease(60))
                } else {
                    Ok(Reply::Admitted)
                }
            }
            Decision::Change(proof) => {
                let next = proof.possession.body.next;
                dir.change(owner, *proof)?;
                Ok(Reply::Changed(next))
            }
            Decision::RegisterService(record) if !record.body.methods.is_empty() => {
                Ok(Reply::Registered(dir.register_service(owner, *record)?))
            }
            Decision::WithdrawService(record) if record.body.methods.is_empty() => {
                Ok(Reply::Registered(dir.register_service(owner, *record)?))
            }
            _ => anyhow::bail!("invalid IRS operation"),
        };
    }
    ensure!(role == "ids", "expected an identity operator");
    let ids = IdentityData::at(
        &lab.providers,
        owner.credential(),
        lab.attachment.role("network")?,
    );
    match decision {
        Decision::Descriptor { subject, profile } => {
            ensure!(
                protocol::resources::versioned(&profile),
                "invalid descriptor profile"
            );
            Ok(Reply::Descriptor(
                ids.find(subject, &profile)?.map(Box::new),
            ))
        }
        _ => anyhow::bail!("only a network can recognize a key or admit a circuit"),
    }
}

use cost::Traffic;

pub fn serve(
    lab: &Network,
    role: &str,
    owner: &Wallet,
    stream: transport::endpoint::Stream,
) -> Result<()> {
    serve_with_limit(
        lab,
        role,
        owner,
        stream,
        protocol::resources::transfer::MAX_REVISIONS,
        None,
    )
}

pub fn serve_with_limit(
    lab: &Network,
    role: &str,
    owner: &Wallet,
    stream: transport::endpoint::Stream,
    limit: usize,
    placement: Option<&identity::collections::Placement<'_>>,
) -> Result<()> {
    serve_operator(
        lab,
        role,
        owner,
        stream,
        limit,
        placement,
        Exposure::Local(None),
    )
}

/// One authenticated IDS request. The observer sees neither the record
/// nor the credential, accepted capabilities or error details.
pub struct IdsDispatch {
    pub caller: Id,
    pub limited: bool,
    pub operation: &'static str,
    pub collection: Id,
    pub ok: bool,
}

fn operation(request: &Request) -> &'static str {
    match request {
        Request::Release(_) => "Release",
        Request::Public(_) => "Public",
        Request::Checkpoint(..) => "Checkpoint",
        Request::History(..) => "History",
        Request::Define(_) => "Define",
        Request::Describe(_) => "Describe",
        Request::Stage(..) => "Stage",
        Request::Submit(_) => "Submit",
        Request::Part(..) => "Part",
        Request::ExportData(..) => "ExportData",
        Request::Read(_) => "Read",
        Request::Schema(_) => "Schema",
        Request::List(_) => "List",
        Request::Grant(..) => "Grant",
        Request::Withdraw(..) => "Withdraw",
        Request::Snapshot(_) => "Snapshot",
        Request::Continue(..) => "Continue",
        Request::Poll(..) => "Poll",
    }
}

/// Serve the local IDS and report each decision before sending the reply.
/// Introduction and admission failures precede dispatch.
pub fn serve_observed_ids(
    lab: &Network,
    owner: &Wallet,
    stream: transport::endpoint::Stream,
    observe: impl Fn(IdsDispatch),
) -> Result<()> {
    serve_operator(
        lab,
        "ids",
        owner,
        stream,
        protocol::resources::transfer::MAX_REVISIONS,
        None,
        Exposure::Local(Some(&observe)),
    )
}

#[derive(Clone, Copy)]
enum Exposure<'a> {
    Local(Option<&'a dyn Fn(IdsDispatch)>),
    Reader,
}

/// Export only the read operations needed for a participant. The local
/// command channel and all provider-to-directory callbacks remain private.
pub fn serve_reader(
    lab: &Network,
    role: &str,
    owner: &Wallet,
    stream: transport::endpoint::Stream,
    limit: usize,
) -> Result<()> {
    ensure!(matches!(role, "network" | "ids"), "unknown reader service");
    serve_operator(lab, role, owner, stream, limit, None, Exposure::Reader)
}

fn serve_operator(
    lab: &Network,
    role: &str,
    owner: &Wallet,
    stream: transport::endpoint::Stream,
    limit: usize,
    placement: Option<&identity::collections::Placement<'_>>,
    exposure: Exposure<'_>,
) -> Result<()> {
    let local = matches!(exposure, Exposure::Local(_));
    let (input, output) = stream.split();
    let mut input = Traffic(role, input);
    let mut stream = Traffic(role, output);
    let bytes = transport::packet(&mut input)?.context("missing question")?;
    let Ok(q) = serde_json::from_slice::<Question>(&bytes) else {
        let request: Signed<circuit::Connect> = serde_json::from_slice(&bytes)?;
        let profile = request.body.service_profile.as_str();
        if !matches!(
            (role, profile, local),
            ("network", protocol::profiles::IRS, _)
                | ("ids", protocol::profiles::IDS, _)
                | (
                    "ids",
                    protocol::profiles::CONTRIBUTIONS
                        | protocol::profiles::GROUP
                        | protocol::profiles::CHANNEL,
                    true
                )
        ) {
            return transport::send(
                &mut stream,
                &serde_json::to_vec(&std::result::Result::<(), _>::Err("wrong service profile"))?,
            );
        }
        if role == "network" {
            let dir = lab.directory()?;
            let ncs = Ncs::at(&lab.providers, owner.credential());
            return endpoint::serve_session(
                input,
                stream,
                ncs.accept(&dir, owner, &request)
                    .map(|(c, w)| (owner, c, w)),
                |owner, caller, lookup: PrivateQuery| {
                    ensure!(
                        local || matches!(lookup, PrivateQuery::One(_) | PrivateQuery::List(_)),
                        "private operation unavailable on the reader link"
                    );
                    cost::count("directory_calls", "private", 1);
                    let pattern = if matches!(lookup, PrivateQuery::Disclose(_)) {
                        Pattern::Command
                    } else {
                        Pattern::Query
                    };
                    let reader = if let PrivateQuery::One(q) = &lookup
                        && let Some(collection) = q.collection
                    {
                        let selected = protocol::resources::Collection {
                            subject: q.subject,
                            collection,
                        };
                        caller.for_capability(
                            owner.credential(),
                            protocol::profiles::IRS,
                            &Permission::Query("ResolveCollection".into()),
                            &selected.scope()?,
                        )?
                    } else {
                        caller.for_service(owner.credential(), pattern)?
                    };
                    match lookup {
                        PrivateQuery::KeyHistory(q) => dir
                            .key_history(owner, reader, &q)
                            .map(Box::new)
                            .map(PrivateAnswer::KeyHistory),
                        PrivateQuery::Disclose(q) => {
                            dir.disclose(owner, reader, q).map(PrivateAnswer::Disclosed)
                        }
                        PrivateQuery::One(q) => {
                            dir.answer_for(owner, reader, &q).map(PrivateAnswer::One)
                        }
                        PrivateQuery::List(q) => {
                            dir.assignments(owner, reader, &q).map(PrivateAnswer::List)
                        }
                    }
                },
            );
        }
        ensure!(role == "ids", "expected an identity operator");
        let authority = lab.authority()?;
        let session =
            Circuit::accept_remote(authority, owner, &request).map(|(c, w)| (owner, c, w));
        if profile == protocol::profiles::CHANNEL {
            return endpoint::serve_session(input, stream, session, |owner, caller, request| {
                endpoint::channel(lab, owner, caller, request, limit)
            });
        }
        if profile == protocol::profiles::GROUP {
            let groups =
                identity::group::Groups::new(&lab.providers, authority.issuer, owner.credential());
            return endpoint::serve_session(
                input,
                stream,
                session,
                |owner, caller, request: protocol::group::Request| {
                    ensure!(caller.network() == authority.issuer, "wrong group network");
                    let actor = endpoint::group_actor(owner.credential(), caller, &request)?;
                    groups.handle(actor, request, |lookup| {
                        authority.private_lookup(*owner, lookup)
                    })
                },
            );
        }
        if profile == protocol::profiles::CONTRIBUTIONS {
            return endpoint::serve_session(
                input,
                stream,
                session,
                |owner, caller, request: protocol::contributions::Request| {
                    ensure!(
                        caller.network() == authority.issuer,
                        "wrong contribution network"
                    );
                    let (actor, ceiling) =
                        caller.for_contributions(owner.credential(), request.pattern())?;
                    let operation = request.operation();
                    let collection = request.collection().collection;
                    let result = identity::collections::Collections::new(
                        &lab.providers,
                        owner,
                        authority.issuer,
                    )
                    .with_revision_limit(limit)
                    .with_limit(ceiling)
                    .handle_contribution(actor, request, |lookup| {
                        authority.private_lookup(*owner, lookup)
                    });
                    if let Exposure::Local(Some(observe)) = exposure {
                        observe(IdsDispatch {
                            caller: actor.id,
                            limited: true,
                            operation,
                            collection,
                            ok: result.is_ok(),
                        });
                    }
                    result
                },
            );
        }
        return endpoint::serve_session(input, stream, session, |owner, caller, request| {
            ensure!(
                local
                    || matches!(
                        request,
                        Request::Read(_)
                            | Request::Part(..)
                            | Request::Schema(_)
                            | Request::Describe(_)
                            | Request::Public(_)
                    ),
                "storage operation unavailable on the reader link"
            );
            let report = if let Exposure::Local(Some(observe)) = exposure {
                let (actor, bound) = caller.for_ids(owner.credential(), request.pattern())?;
                let limited = bound.is_some();
                let operation = operation(&request);
                let collection = request.collection().collection;
                Some(move |ok| {
                    observe(IdsDispatch {
                        caller: actor.id,
                        limited,
                        operation,
                        collection,
                        ok,
                    })
                })
            } else {
                None
            };
            let result = endpoint::limited_resources(lab, owner, caller, request, limit, placement);
            if let Some(report) = report {
                report(result.is_ok());
            }
            result
        });
    };
    if !local
        && !matches!(
            (role, &q.decision),
            ("network", Decision::Resolve(_) | Decision::Observe(_))
                | ("ids", Decision::Descriptor { .. })
        )
    {
        return transport::send(
            &mut stream,
            &serde_json::to_vec(&Result::<(), _>::Err(
                "operation unavailable on the reader link",
            ))?,
        );
    }
    answer(lab, role, owner, &bytes, q, stream)
}

/// The direct trial exposes one public lookup per protected stream.
/// Provider admission, service publication and administration stay local.
pub fn serve_resolution(
    lab: &Network,
    owner: &Wallet,
    mut stream: transport::endpoint::Stream,
) -> Result<()> {
    let bytes = transport::packet(&mut stream)?.context("missing directory question")?;
    let q: Question = serde_json::from_slice(&bytes)?;
    ensure!(
        matches!(q.decision, Decision::Resolve(_)),
        "not a public resolution"
    );
    answer(lab, "network", owner, &bytes, q, stream)
}

fn answer(
    lab: &Network,
    role: &str,
    owner: &Wallet,
    bytes: &[u8],
    q: Question,
    mut stream: impl std::io::Write,
) -> Result<()> {
    let result = decide(lab, role, owner, q.decision)
        .and_then(|reply| {
            owner.sign(Answer {
                question: Address::of(bytes),
                reply,
            })
        })
        .map_err(|e| format!("{e:#}"));
    transport::send(&mut stream, &serde_json::to_vec(&result)?)
}

/// The network operator selects signed applications and circuit permissions.
#[derive(Deserialize)]
pub struct Enrollment {
    pub participants: Vec<Signed<Registration>>,
    pub identity: Option<Authority>,
    pub permissions: Vec<(Id, Id)>,
}
pub fn enroll(path: &Path, setup: Enrollment) -> Result<Vec<Signed<Recognition>>> {
    let lab = Network::open(path)?;
    let owner = lab.wallet("network")?;
    let dir = lab.directory()?;
    let ncs = Ncs::at(&lab.providers, owner.credential());
    let locator = setup
        .identity
        .map(|host| -> Result<_> {
            Ok(Locator {
                ids: host.issuer,
                access_point: host.endpoint.locator()?,
            })
        })
        .transpose()?;
    let mut records = vec![];
    for proof in setup.participants {
        records.extend(dir.register(&owner, proof, locator.clone())?);
    }
    for (actor, service) in setup.permissions {
        ncs.bootstrap(&owner, actor, service)?;
    }
    Ok(records)
}

pub fn rotate(lab: &Network, old: &Wallet, next: &Wallet) -> Result<Credential> {
    lab.authority()?.rotate(old, next)
}

pub fn advertise(
    authority: &Authority,
    operator: &Wallet,
    profile: &str,
    endpoint: &Path,
) -> Result<Record> {
    let method = client::ConnectionMethod::from_path(endpoint)?;
    let change = authority.service_change(operator, profile, vec![method.clone()])?;
    authority.register_service(&change)?;
    let result = authority.locate(operator.id(), profile)?;
    ensure!(
        result.credential == operator.credential() && result.endpoint == method,
        "service changed during publication"
    );
    Ok(result)
}

/// Intake is local to the selected IDS. It verifies a fresh source assignment
/// over the network circuit before installing the package.
pub fn import(
    lab: &Network,
    package: protocol::resources::transfer::Package,
) -> Result<protocol::resources::transfer::Handoff> {
    let provider = lab.wallet("ids")?;
    let authority = lab.authority()?;
    identity::collections::Collections::new(&lab.providers, &provider, authority.issuer)
        .import(package, |lookup| {
            authority.private_lookup(&provider, lookup)
        })
}

/// Recover a committed handoff using only the replacement's current access.
pub fn recover_import(
    lab: &Network,
    package: protocol::resources::transfer::Package,
) -> Result<protocol::resources::transfer::Handoff> {
    let provider = lab.wallet("ids")?;
    let authority = lab.authority()?;
    identity::collections::Collections::new(&lab.providers, &provider, authority.issuer)
        .recover_import(package, |lookup| {
            authority.private_lookup(&provider, lookup)
        })
}
