//! Fresh club queries. The caller chooses a desk on one pinned network.
//! Keep keys and roster decisions out of public documents.
use crate::{
    Authority, Credential, Id, Signed, Signer, profiles,
    resources::{Link, Record, Stored},
};
use anyhow::{Result, ensure};
pub use protocol::community::*;

pub struct Client<'a, S> {
    pub network: &'a Authority,
    pub signer: &'a S,
    pub desk: Credential,
}

impl<'a, S: Signer> Client<'a, S> {
    pub fn locate(network: &'a Authority, signer: &'a S, desk: Id) -> Result<Self> {
        let desk = network.locate(desk, profiles::COMMUNITY)?.credential;
        Ok(Self {
            network,
            signer,
            desk,
        })
    }

    fn call(&self, request: Request) -> Result<Reply> {
        self.network
            .channel(self.signer, self.desk, profiles::COMMUNITY)?
            .call(request.pattern(), &request)
    }

    fn check(&self, club: Club) -> Result<()> {
        ensure!(
            club.network == self.network.issuer
                && club.desk == self.desk
                && self.network.resolve(club.authority.id)?.credential == club.authority,
            "unrecognized club"
        );
        Ok(())
    }

    pub fn status(&self, person: Option<Id>) -> Result<Status> {
        let Reply::Status(reply) = self.call(Request::Status(person))? else {
            anyhow::bail!("missing club status")
        };
        self.check(reply.club)?;
        if let Some(signed) = &reply.seat {
            let seat = Seat::verify(signed, reply.club)?;
            ensure!(
                seat.person.id == person.unwrap_or(self.signer.id()),
                "wrong seat"
            );
        }
        Ok(*reply)
    }

    pub fn set(&self, change: Signed<Record>) -> Result<()> {
        let Reply::Status(reply) = self.call(Request::Set(Box::new(change.clone())))? else {
            anyhow::bail!("missing roster receipt")
        };
        self.check(reply.club)?;
        Seat::verify(&change, reply.club)?;
        ensure!(reply.seat == Some(change), "wrong roster decision");
        Ok(())
    }

    pub fn publish(&self, issue: &Issue, key: Key) -> Result<()> {
        self.check(issue.policy.club)?;
        let Reply::Published(pin) = self.call(Request::Publish(Box::new(issue.clone()), key))?
        else {
            anyhow::bail!("missing publication confirmation")
        };
        ensure!(pin == issue.pin, "wrong club publication");
        Ok(())
    }

    pub fn inspect(&self, target: &Link) -> Result<Issue> {
        let Reply::Issue(issue) = self.call(Request::Inspect(target.clone()))? else {
            anyhow::bail!("missing issue")
        };
        self.check(issue.policy.club)?;
        ensure!(
            target.matches(&issue.pin) && issue.pin.schema == SCHEMA,
            "wrong program"
        );
        Ok(*issue)
    }

    pub fn open(&self, issue: &Issue) -> Result<(Stored, Key)> {
        self.check(issue.policy.club)?;
        let Reply::Access(stored, key) = self.call(Request::Open(Box::new(issue.clone())))? else {
            anyhow::bail!("access unavailable")
        };
        issue.verify(&stored, &key)?;
        Ok((*stored, key))
    }
}
