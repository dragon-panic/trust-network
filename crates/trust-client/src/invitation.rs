//! Public attachment data with an independently compared fingerprint.
use super::{Authority, ConnectionMethod};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "tn/invitation/1";
const PREFIX: &str = "tn:join:1:";
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub id: Id,
    pub expires: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invitation {
    pub format: String,
    pub issuer: Credential,
    pub bootstrap: ConnectionMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enrollment: Option<Reference>,
}
impl Invitation {
    pub fn new(authority: &Authority) -> Result<Self> {
        Ok(Self {
            format: FORMAT.into(),
            issuer: authority.issuer,
            bootstrap: authority.connection_method()?,
            enrollment: None,
        })
    }
    pub fn fingerprint(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }
    pub fn link(&self) -> Result<String> {
        use std::fmt::Write;
        let mut output = String::from(PREFIX);
        for byte in serde_json::to_vec(self)? {
            write!(output, "{byte:02x}")?;
        }
        Ok(output)
    }
    pub fn parse(input: &str) -> Result<Self> {
        ensure!(input.len() <= 16384, "oversize invitation");
        let text = input.trim();
        let value: Self = if let Some(hex) = text.strip_prefix(PREFIX) {
            ensure!(
                hex.len() % 2 == 0 && hex.bytes().all(|c| c.is_ascii_hexdigit()),
                "invalid invitation link"
            );
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()?;
            serde_json::from_slice(&bytes)?
        } else {
            serde_json::from_str(text)?
        };
        ensure!(value.format == FORMAT, "unsupported invitation format");
        Ok(value)
    }
    /// Call only after the participant compares the expected digest independently.
    pub fn verify(&self, expected: Address) -> Result<Authority> {
        ensure!(
            self.format == FORMAT && self.fingerprint()? == expected,
            "invitation fingerprint mismatch"
        );
        let authority = Authority::bootstrap(self.issuer, &self.bootstrap)?;
        ensure!(
            authority.resolve(self.issuer.id)?.credential == self.issuer,
            "unconfirmed network pin"
        );
        Ok(authority)
    }
}

use crate::local_operator::{self, Request};
use crypto::{Signed, Signer, Statement};
use protocol::resolution::Registration;

/// Public state signed by the network. The reference alone is never authority.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub reference: Reference,
    pub status: Status,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Status {
    Available,
    Reserved(Address),
    Enrolled(Address),
    Withdrawn,
}
impl Statement for Offer {
    const SCHEMA: &'static str = "tn/enrollment-offer/1";
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub network: Credential,
    pub offer: Id,
    pub application: Signed<Registration>,
}
impl Statement for Claim {
    const SCHEMA: &'static str = "tn/enrollment-claim/1";
}
impl Claim {
    pub fn check(&self, actor: Credential, network: Credential) -> Result<()> {
        self.application.verify(actor)?;
        ensure!(
            self.network == network
                && self.application.body.network == network.id
                && self.application.body.recovery == network,
            "wrong enrollment terms"
        );
        Ok(())
    }
}
fn decision(
    network: &Authority,
    request: Request,
    id: Id,
    status: Status,
) -> Result<Signed<Offer>> {
    let receipt: Signed<Offer> = local_operator::request(network, request)?;
    receipt.verify(network.issuer)?;
    ensure!(
        receipt.body.reference.id == id && receipt.body.status == status,
        "unrelated invitation decision"
    );
    Ok(receipt)
}
pub fn offer(network: &Authority, reference: Reference) -> Result<Signed<Offer>> {
    let receipt = decision(
        network,
        Request::Offer(reference.clone()),
        reference.id,
        Status::Available,
    )?;
    ensure!(receipt.body.reference == reference, "changed offer terms");
    Ok(receipt)
}
pub fn withdraw(network: &Authority, id: Id) -> Result<Signed<Offer>> {
    decision(network, Request::WithdrawOffer(id), id, Status::Withdrawn)
}
pub fn redeem(network: &Authority, actor: &impl Signer, id: Id) -> Result<Signed<Offer>> {
    let application = actor.sign(Registration {
        network: network.issuer.id,
        recovery: network.issuer,
    })?;
    let claim = actor.sign(Claim {
        network: network.issuer,
        offer: id,
        application,
    })?;
    let status = Status::Enrolled(claim.reference()?);
    let receipt = decision(network, Request::Redeem(Box::new(claim)), id, status)?;
    ensure!(
        network.resolve(actor.id())?.credential == actor.credential(),
        "credential no longer recognized"
    );
    Ok(receipt)
}
