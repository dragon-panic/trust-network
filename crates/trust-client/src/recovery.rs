//! Verify the network delegation before connecting. The public service
//! introduction exposes no agreement, evidence or snapshot.
use crate::{ConnectionMethod, RoutedChannel};
use anyhow::{Result, ensure};
use crypto::{Credential, Id, Signed, Signer, Statement, Wallet};
pub use protocol::recovery::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub service: Credential,
    pub connection: ConnectionMethod,
}
impl Statement for Endpoint {
    const SCHEMA: &'static str = "recovery/endpoint/1";
}
/// Pin the complete signed attachment through a trusted channel.
pub type Route = Signed<Endpoint>;

pub struct Client {
    channel: RoutedChannel,
    provider: Credential,
    actor: Credential,
}
impl Client {
    pub fn exchange(&mut self, request: &Signed<Request>) -> Result<Signed<Reply>> {
        ensure!(request.body.provider == self.provider, "wrong provider");
        request.body.scope()?;
        request.verify(self.actor)?;
        let reply: Signed<Reply> = self
            .channel
            .call(request.body.action.permission().pattern(), request)?;
        reply.verify(self.provider)?;
        reply.body.check(request)?;
        Ok(reply)
    }
}
pub trait Provider {
    fn connect(&self, who: &impl Signer) -> Result<Client>;
    fn sign(
        &self,
        who: &impl Signer,
        agreement: Option<Id>,
        action: Action,
    ) -> Result<Signed<Request>>;
    fn call(&self, who: &impl Signer, agreement: Option<Id>, action: Action) -> Result<Outcome> {
        let request = self.sign(who, agreement, action)?;
        Ok(self.connect(who)?.exchange(&request)?.body.outcome)
    }
    fn describe(&self) -> Result<Terms> {
        let Outcome::Offer(offer) = self.call(&Wallet::new()?, None, Action::DescribeRecovery)?
        else {
            anyhow::bail!("recovery terms unavailable")
        };
        Ok(offer)
    }
}
impl Provider for Route {
    fn connect(&self, who: &impl Signer) -> Result<Client> {
        self.verify(self.issuer)?;
        let stream = self.body.connection.connect()?;
        let channel = RoutedChannel::connect(
            stream.try_clone()?,
            stream,
            self.issuer.id,
            who,
            self.body.service,
            "recovery/1",
        )?;
        Ok(Client {
            channel,
            provider: self.body.service,
            actor: who.credential(),
        })
    }
    fn sign(
        &self,
        who: &impl Signer,
        agreement: Option<Id>,
        action: Action,
    ) -> Result<Signed<Request>> {
        let body = Request {
            id: Id::new()?,
            provider: self.body.service,
            agreement,
            action,
        };
        body.scope()?;
        who.sign(body)
    }
}
