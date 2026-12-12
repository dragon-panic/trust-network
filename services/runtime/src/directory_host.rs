use super::*;
use client::{Answer, Decision, Question, Rotation};
use crypto::{Address, Signed};
use directory::{Binding, Locator};
use identity::Descriptor;
use serde::Deserialize;
use store::load;
fn locate(directory: &Directory, id: Id) -> Result<Record> {
    let locator = directory.resolve(id)?;
    let identity = Authority {
        issuer: locator.ids,
        endpoint: locator.access_point.into(),
    };
    let mut result = identity.resolve(id)?;
    result.identity = identity;
    Ok(result)
}

fn decide(lab: &Network, role: &str, owner: &Wallet, decision: Decision) -> Result<Record> {
    if role == "network" {
        let dir = lab.directory()?;
        return match decision {
            Decision::Locate(id) => locate(&dir, id),
            Decision::Admit(opening) => {
                ensure!(
                    opening.body.network == owner.id() && opening.body.profile == circuit::PROFILE,
                    "wrong introduction"
                );
                let service = opening.body.service;
                let actor = locate(&dir, opening.issuer.id)?;
                opening.verify(actor.credential)?;
                ensure!(
                    locate(&dir, service.id)?.credential == service,
                    "unknown service credential"
                );
                Ncs::at(&lab.providers, owner.credential())
                    .check(actor.credential.id, service.id)?;
                Ok(actor)
            }
            _ => anyhow::bail!("network cannot change an identity"),
        };
    }
    let ids = IdentityData::at(&lab.providers, owner.credential());
    let subject = match decision {
        Decision::Locate(id) => id,
        Decision::Rotate { from, to } => {
            let change = &from.body;
            ensure!(
                change == &to.body
                    && change.provider == owner.credential()
                    && change.previous.id == change.next.id
                    && change.previous != change.next,
                "unrelated rotation"
            );
            from.verify(change.previous)?;
            to.verify(change.next)?;
            if ids.credential(change.previous.id)? != change.next {
                ids.associate(owner, Some(change.previous), change.next)?;
            }
            change.next.id
        }
        Decision::Advertise(route) => {
            let id = route.issuer.id;
            ensure!(
                route.body.profile == "kerux/endpoint/1"
                    && Path::new(&route.body.description).is_absolute(),
                "invalid service route"
            );
            ids.publish(route)?;
            id
        }
        _ => anyhow::bail!("only a network can admit a circuit"),
    };
    let credential = ids.credential(subject)?;
    let endpoint = ids
        .descriptor(subject)
        .ok()
        .filter(|r| r.issuer == credential && r.body.profile == "kerux/endpoint/1")
        .map(|r| PathBuf::from(r.body.description));
    Ok(Record {
        credential,
        endpoint,
        identity: Authority {
            issuer: owner.credential(),
            endpoint: PathBuf::new(),
        },
    })
}
pub fn serve(lab: &Network, role: &str, owner: &Wallet, mut stream: Pipe) -> Result<()> {
    let bytes = transport::packet(&mut stream)?.context("missing question")?;
    let q: Question = serde_json::from_slice(&bytes)?;
    let result = decide(lab, role, owner, q.decision)
        .and_then(|record| {
            owner.sign(Answer {
                question: Address::of(&bytes),
                record,
            })
        })
        .map_err(|e| format!("{e:#}"));
    transport::send(&mut stream, &serde_json::to_vec(&result)?)
}

/// Initial operator decisions, applied locally before serving requests.
#[derive(Deserialize)]
pub struct Enrollment {
    pub participants: Vec<Credential>,
    pub identity: Authority,
    pub permissions: Vec<(Id, Id)>,
}
pub fn enroll(path: &Path, role: &str, setup: Enrollment) -> Result<Vec<Signed<Binding>>> {
    let lab = Network::open(path)?;
    let owner: Wallet = load(&path.join("wallet.json"))?;
    ensure!(
        lab.attachment.role(role)? == owner.credential(),
        "wrong operator"
    );
    if role == "ids" {
        let ids = IdentityData::at(&lab.providers, owner.credential());
        for actor in setup.participants {
            ids.associate(&owner, None, actor)?;
        }
        return Ok(vec![]);
    }
    ensure!(role == "network", "expected a network or identity operator");
    let dir = lab.directory()?;
    let ncs = Ncs::at(&lab.providers, owner.credential());
    let mut records = vec![];
    for actor in setup.participants {
        records.push(
            dir.assign(
                &owner,
                actor.id,
                None,
                Locator {
                    ids: setup.identity.issuer,
                    access_point: setup
                        .identity
                        .endpoint
                        .to_str()
                        .context("expected UTF-8 path")?
                        .into(),
                },
            )?,
        );
    }
    for (actor, service) in setup.permissions {
        ncs.permit(&owner, actor, service, true)?;
    }
    Ok(records)
}

pub fn rotate(lab: &Network, old: &Wallet, next: &Wallet) -> Result<Record> {
    ensure!(old.id() == next.id(), "rotation must preserve identity");
    let identity = lab.resolve(old.id())?.identity;
    let change = Rotation {
        provider: identity.issuer,
        previous: old.credential(),
        next: next.credential(),
    };
    let record = identity.ask(Decision::Rotate {
        from: old.sign(change.clone())?,
        to: Box::new(next.sign(change)?),
    })?;
    ensure!(
        record.credential == next.credential(),
        "wrong replacement credential"
    );
    lab.resolve(old.id())
}
pub fn advertise(lab: &Network, operator: &Wallet, endpoint: &Path) -> Result<Record> {
    let service = lab.resolve(operator.id())?;
    let route = operator.sign(Descriptor {
        profile: "kerux/endpoint/1".into(),
        description: endpoint.to_str().context("expected UTF-8 path")?.into(),
    })?;
    service.identity.ask(Decision::Advertise(route))?;
    lab.resolve(operator.id())
}
