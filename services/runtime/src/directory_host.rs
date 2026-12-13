use super::*;
use client::{Answer, Decision, Question, Reply};
use crypto::{Address, Signed};
use directory::{Locator, Recognition, Registration};
use identity::{Descriptor, IdentityData};
use protocol::resolution::{PrivateAnswer, PrivateQuery};
use serde::Deserialize;

fn decide(lab: &Network, role: &str, owner: &Wallet, decision: Decision) -> Result<Reply> {
    if role == "network" {
        let dir = lab.directory()?;
        return match decision {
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
                    opening.body.network == owner.id() && opening.body.profile == circuit::PROFILE,
                    "wrong introduction"
                );
                let service = opening.body.service;
                let actor = dir.credential(opening.issuer.id)?;
                opening.verify(actor)?;
                ensure!(
                    dir.credential(service.id)? == service,
                    "unknown service credential"
                );
                Ncs::at(&lab.providers, owner.credential()).check(actor.id, service.id)?;
                Ok(Reply::Admitted)
            }
            Decision::Change(proof) => {
                let next = proof.possession.body.next;
                dir.change(owner, *proof)?;
                Ok(Reply::Changed(next))
            }
            _ => anyhow::bail!("routes belong to the IDS"),
        };
    }
    ensure!(role == "ids", "expected an identity operator");
    let ids = IdentityData::at(&lab.providers, owner.credential());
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
        Decision::Route(id) => Ok(Reply::Route(
            ids.find(id, Descriptor::ROUTE)?.map(|s| Box::new(s.record)),
        )),
        Decision::Advertise {
            network,
            submission,
        } => {
            let descriptor = Descriptor::open(
                &submission.record,
                submission.record.issuer,
                Descriptor::ROUTE,
            )?;
            ensure!(
                descriptor.body.profile == Descriptor::ROUTE,
                "invalid service route"
            );
            client::ConnectionMethod::decode(&descriptor.body.description)?;
            let authority = lab
                .access
                .as_ref()
                .context("missing directory attachment")?
                .authority(network)?;
            let record = submission.record.clone();
            ids.publish(owner, authority.issuer, *submission, |q| {
                authority.lookup(q)
            })?;
            Ok(Reply::Route(Some(Box::new(record))))
        }
        _ => anyhow::bail!("only a network can recognize a key or admit a circuit"),
    }
}

// Count framed traffic at the server end only, after the FIFO rendezvous.
struct Traffic<'a>(&'a str, transport::endpoint::Stream);

impl std::io::Read for Traffic<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.1.read(buf)?;
        if n > 0 {
            cost::count("operator_bytes", self.0, n as u64);
        }
        Ok(n)
    }
}

impl std::io::Write for Traffic<'_> {
    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        // Record the reply before the client can receive it and finish a
        // measurement. A failed send aborts the trial.
        cost::count("operator_bytes", self.0, buf.len() as u64);
        self.1.write_all(buf)
    }

    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.1.write(buf)?;
        cost::count("operator_bytes", self.0, n as u64);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.1.flush()
    }
}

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
    )
}

pub fn serve_with_limit(
    lab: &Network,
    role: &str,
    owner: &Wallet,
    stream: transport::endpoint::Stream,
    limit: usize,
) -> Result<()> {
    let mut stream = Traffic(role, stream);
    let bytes = transport::packet(&mut stream)?.context("missing question")?;
    let Ok(q) = serde_json::from_slice::<Question>(&bytes) else {
        let request: Signed<circuit::Connect> = serde_json::from_slice(&bytes)?;
        let input = Traffic(role, stream.1.try_clone()?);
        if role == "network" {
            let dir = lab.directory()?;
            let ncs = Ncs::at(&lab.providers, owner.credential());
            return endpoint::serve_session(
                input,
                stream,
                ncs.accept(&dir, owner, &request)
                    .map(|(c, w)| (owner, c, w)),
                |owner, caller, lookup: PrivateQuery| {
                    cost::count("directory_calls", "private", 1);
                    let reader = caller.for_service(owner.credential(), Pattern::Query)?;
                    match lookup {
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
        let session = Circuit::accept_remote(lab.authority()?, owner, &request);
        return endpoint::serve_session(
            input,
            stream,
            session.map(|(c, w)| (owner, c, w)),
            |owner, caller, request| {
                endpoint::limited_resources(lab, owner, caller, request, limit)
            },
        );
    };
    let result = decide(lab, role, owner, q.decision)
        .and_then(|reply| {
            owner.sign(Answer {
                question: Address::of(&bytes),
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
    pub identity: Authority,
    pub permissions: Vec<(Id, Id)>,
}
pub fn enroll(path: &Path, setup: Enrollment) -> Result<Vec<Signed<Recognition>>> {
    let lab = Network::open(path)?;
    let owner = lab.wallet("network")?;
    let dir = lab.directory()?;
    let ncs = Ncs::at(&lab.providers, owner.credential());
    let locator = Locator {
        ids: setup.identity.issuer,
        access_point: setup
            .identity
            .endpoint
            .to_str()
            .context("expected UTF-8 path")?
            .into(),
    };
    let mut records = vec![];
    for proof in setup.participants {
        records.extend(dir.register(&owner, proof, locator.clone())?);
    }
    for (actor, service) in setup.permissions {
        ncs.permit(&owner, actor, service, true)?;
    }
    Ok(records)
}

pub fn rotate(lab: &Network, old: &Wallet, next: &Wallet) -> Result<Credential> {
    lab.authority()?.rotate(old, next)
}

pub fn advertise(lab: &Network, operator: &Wallet, endpoint: &Path) -> Result<Record> {
    let authority = lab.authority()?;
    let (credential, provider, revision) = authority.public_provider(operator.id())?;
    ensure!(credential == operator.credential(), "unrecognized operator");
    let Reply::Route(previous) = provider.ask(Decision::Route(operator.id()))? else {
        anyhow::bail!("expected current route")
    };
    let expected = previous.map_or(0, |r| r.body.revision);
    let submission = Descriptor {
        profile: Descriptor::ROUTE.into(),
        description: endpoint.to_str().context("expected UTF-8 path")?.into(),
    }
    .submission(operator, provider.issuer.id, revision, expected)?;
    let digest = submission.record.reference()?;
    let reply = provider.ask(Decision::Advertise {
        network: authority.issuer.id,
        submission: Box::new(submission),
    })?;
    ensure!(
        matches!(reply, Reply::Route(Some(route)) if route.reference()? == digest),
        "wrong route published"
    );
    authority.locate(operator.id())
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
