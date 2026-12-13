//! Reserve a credential and signed application before touching the IRS.
//! Only the same approved transaction can finish an interrupted enrollment.
use super::*;
use client::invitation::{Offer, Status};
use crypto::Signed;
use std::time::{SystemTime, UNIX_EPOCH};
use store::{Aggregate, Stream};

#[derive(Default)]
struct State(Option<Signed<Offer>>);
impl Aggregate for State {
    type Event = Signed<Offer>;
    fn apply(&mut self, event: &Self::Event) {
        self.0 = Some(event.clone())
    }
}
fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
fn transition(
    stream: &Stream<State>,
    admin: &Wallet,
    action: impl FnOnce(Option<&Offer>) -> Result<Offer>,
) -> Result<serde_json::Value> {
    stream.decide(|state, _| {
        if let Some(current) = &state.0 {
            current.verify(admin.credential())?;
        }
        let previous = state.0.as_ref().map(|s| &s.body);
        let next = action(previous)?;
        let proof = admin.sign(next.clone())?;
        let value = serde_json::to_value(&proof)?;
        Ok(((previous != Some(&next)).then_some(proof), value))
    })
}

pub(super) fn decide(
    console: &mut File,
    pins: &Pins,
    lab: &Network,
    admin: &Wallet,
    request: Request,
) -> Result<serde_json::Value> {
    let stream = |id: crypto::Id| {
        Stream::<State>::new(
            lab.providers
                .join(admin.id().to_string())
                .join("offers")
                .join(id.to_string()),
        )
    };
    match request {
        Request::Offer(reference) => transition(&stream(reference.id), admin, |existing| {
            if let Some(previous) = existing {
                ensure!(previous.reference == reference, "different offer terms");
                return Ok(previous.clone());
            }
            ensure!(
                (1..=86400).contains(&reference.expires.saturating_sub(now()?)),
                "invalid offer expiry"
            );
            eprintln!(
                "Publish enrollment offer {} for network {} until {}? A separate approval selects one credential.",
                reference.id,
                admin.id(),
                reference.expires
            );
            approve(console)?;
            ensure!(now()? < reference.expires, "expired offer");
            Ok(Offer {
                reference,
                status: Status::Available,
            })
        }),
        Request::WithdrawOffer(id) => transition(&stream(id), admin, |previous| {
            let offer = previous.context("unknown offer")?;
            if offer.status == Status::Withdrawn {
                return Ok(offer.clone());
            }
            ensure!(offer.status == Status::Available, "offer already claimed");
            eprintln!("Withdraw unused enrollment offer {id} on {}?", admin.id());
            approve(console)?;
            Ok(Offer {
                reference: offer.reference.clone(),
                status: Status::Withdrawn,
            })
        }),
        Request::Redeem(claim) => {
            let actor = claim.issuer;
            claim.verify(actor)?;
            claim.body.check(actor, admin.credential())?;
            let id = claim.body.offer;
            let digest = claim.reference()?;
            let stream = stream(id);
            let reserved = transition(&stream, admin, |previous| {
                let offer = previous.context("unknown offer")?;
                match offer.status {
                    Status::Available => {
                        ensure!(now()? < offer.reference.expires, "expired offer");
                        eprintln!(
                            "Approve enrollment only for {} key {} with recovery {} for offer {id}, claim {digest}? No circuit permissions.",
                            actor.id,
                            Address::of(&actor.key),
                            admin.id()
                        );
                        approve(console)?;
                        ensure!(now()? < offer.reference.expires, "expired offer");
                        Ok(Offer {
                            reference: offer.reference.clone(),
                            status: Status::Reserved(digest),
                        })
                    }
                    Status::Withdrawn => anyhow::bail!("withdrawn offer"),
                    Status::Reserved(d) | Status::Enrolled(d) => {
                        ensure!(d == digest, "offer already claimed");
                        Ok(offer.clone())
                    }
                }
            })?;
            if serde_json::from_value::<Signed<Offer>>(reserved.clone())?
                .body
                .status
                == Status::Enrolled(digest)
            {
                return Ok(reserved);
            }
            let dir = lab.directory()?;
            let proof = claim.body.application;
            if !dir.registered(&proof)? {
                dir.register(admin, proof, pins.locator()?)?;
            }
            transition(&stream, admin, |previous| {
                let offer = previous.context("unknown offer")?;
                ensure!(
                    offer.status == Status::Reserved(digest),
                    "different reservation"
                );
                Ok(Offer {
                    reference: offer.reference.clone(),
                    status: Status::Enrolled(digest),
                })
            })
        }
        _ => anyhow::bail!("expected offer operation"),
    }
}
