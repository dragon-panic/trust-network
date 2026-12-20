//! Private-LAN pilot. Socket and key choices belong to the installation.
//! Only signed public contacts and an explicitly approved peer cross machines.
use crate::invitation::Claim;
use crate::{
    Authority, routed,
    routes::{Contact, Routes, Target},
};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
use protocol::profiles;
use serde::{Deserialize, Serialize};
use std::net::SocketAddrV4;
use transport::link::{Binding, Identity, Link, Neighbor, Port, ServiceBinding};

pub const PROFILE: &str = "attachment/1";
pub const ATTACH: Binding = Binding {
    generation: 1,
    outgoing: 43,
    incoming: 82,
};

pub const READER: Binding = Binding {
    generation: 1,
    outgoing: 42,
    incoming: 81,
};

#[derive(Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Addresses {
    pub directory: SocketAddrV4,
    pub storage: SocketAddrV4,
}

impl Addresses {
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.directory.ip().is_private()
                && self.directory.ip() == self.storage.ip()
                && self.directory.port() != 0
                && self.storage.port() != 0
                && self.directory != self.storage,
            "expected two distinct ports on one private IPv4 address"
        );
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub addresses: Addresses,
    pub certificate: Vec<u8>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub neighbor: Vec<u8>,
    pub binding: Signed<ServiceBinding>,
}

impl Service {
    fn target(&self, profile: &str) -> Target {
        Target {
            service: self.binding.issuer,
            destination: self.binding.body.destination,
            profile: profile.into(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Published {
    pub addresses: Addresses,
    pub attachment: Signed<ServiceBinding>,
    pub directory: Service,
    pub storage: Service,
}

impl Statement for Published {
    const SCHEMA: &'static str = "tn/direct-services/1";
}

impl Published {
    /// Verify all published material before using any socket address.
    pub fn check(publication: &Signed<Self>, issuer: Credential, now: u64) -> Result<()> {
        publication.verify(issuer)?;
        let published = &publication.body;
        published.addresses.check()?;
        ensure!(
            published.directory.binding.issuer == issuer
                && published.storage.binding.issuer.id != issuer.id
                && published.directory.binding.body.destination == issuer.id
                && published.attachment.body.certificate
                    == published.directory.binding.body.certificate,
            "wrong directory credential or attachment service"
        );
        ServiceBinding::check(
            &published.attachment,
            issuer,
            &published.directory.target(PROFILE),
            now,
        )?;
        for (service, profile) in [
            (&published.directory, profiles::IRS),
            (&published.storage, profiles::IDS),
        ] {
            ensure!(
                (1..=4096).contains(&service.neighbor.len())
                    && service.neighbor != service.binding.body.certificate,
                "invalid neighbor certificate"
            );
            ServiceBinding::check(&service.binding, issuer, &service.target(profile), now)?;
        }
        Ok(())
    }
}

/// A restricted circuit permits exactly one challenge or one signed application.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Request {
    Challenge {
        nonce: Id,
        contact: Box<Signed<Published>>,
    },
    Redeem(Box<Signed<Claim>>),
}

/// This grants carriage to the two named reader services on one authenticated
/// link. Recognition, circuit permissions, discovery and item rights are separate.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderAccess {
    pub nonce: Id,
    pub session: Credential,
    pub peer: Address,
    pub contact: Address,
    pub storage: Credential,
    pub from: u64,
    pub until: u64,
}

impl Statement for ReaderAccess {
    const SCHEMA: &'static str = "tn/reader-access/1";
}

impl ReaderAccess {
    pub fn check(
        proof: &Signed<Self>,
        network: Credential,
        storage: Credential,
        peer: Address,
        now: u64,
    ) -> Result<()> {
        proof.verify(network)?;
        let scope = &proof.body;
        ensure!(
            scope.peer == peer
                && scope.storage == storage
                && scope.from <= now
                && now < scope.until,
            "unavailable reader access"
        );
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attached {
    pub contact: Signed<Published>,
    pub access: Signed<ReaderAccess>,
}

/// Keep this file private. The peer learns only the chosen socket addresses
/// and a public link certificate. The participant agent owns persona keys.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Installation {
    device: String,
    addresses: Addresses,
    identity: Identity,
}

impl Installation {
    pub fn new(device: String, addresses: Addresses) -> Result<Self> {
        addresses.check()?;
        ensure!(!device.is_empty(), "expected a local interface");
        Ok(Self {
            device,
            addresses,
            identity: Identity::generate()?,
        })
    }

    pub fn peer(&self) -> Peer {
        Peer {
            addresses: self.addresses,
            certificate: self.identity.certificate().to_vec(),
        }
    }

    pub fn matches(&self, device: &str, addresses: Addresses) -> bool {
        self.device == device && self.addresses == addresses
    }

    fn dial(&self, service: &Service, local: SocketAddrV4, peer: SocketAddrV4) -> Result<Link> {
        Port::bind(
            &self.identity,
            Neighbor {
                device: self.device.clone(),
                local,
                peer,
                certificate: service.neighbor.clone(),
            },
        )?
        .dial()
    }

    /// Contact only the attachment profile. A fresh signing key proves control
    /// of the encrypted session without using a participant's signing agent.
    pub fn attach(
        &self,
        invitation: &crate::invitation::Invitation,
        expected: Address,
    ) -> Result<Attached> {
        let pin = invitation.pin(expected)?;
        let contact = invitation
            .contact
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing public contact"))?;
        self.addresses.check()?;
        let host = &contact.body;
        let link = self.dial(
            &host.directory,
            self.addresses.directory,
            host.addresses.directory,
        )?;
        let stream = link.open(
            ATTACH,
            pin.issuer,
            &host.directory.target(PROFILE),
            &host.attachment,
        )?;
        let temporary = Wallet::new()?;
        let nonce = Id::new()?;
        let mut channel = stream.channel(pin.issuer.id, &temporary, pin.issuer, PROFILE)?;
        let access: Signed<ReaderAccess> = channel.call(
            protocol::Pattern::Query,
            &Request::Challenge {
                nonce,
                contact: Box::new(contact.clone()),
            },
        )?;
        ReaderAccess::check(
            &access,
            pin.issuer,
            host.storage.binding.issuer,
            Address::of(self.identity.certificate()),
            types::now()?,
        )?;
        ensure!(
            access.body.nonce == nonce
                && access.body.session == temporary.credential()
                && access.body.contact == contact.reference()?,
            "unrelated attachment reply"
        );
        Ok(Attached {
            contact: contact.clone(),
            access,
        })
    }

    /// Route setup can be repeated without submitting any enrollment claim.
    pub fn connect(&self, pin: &Authority, attached: &Attached) -> Result<Authority> {
        let issuer = pin.issuer;
        let contact = &attached.contact;
        let now = types::now()?;
        Published::check(contact, issuer, now)?;
        let offered = &contact.body;
        ReaderAccess::check(
            &attached.access,
            issuer,
            offered.storage.binding.issuer,
            Address::of(self.identity.certificate()),
            now,
        )?;
        ensure!(
            attached.access.body.contact == contact.reference()?
                && pin.endpoint.destination()? == offered.directory.binding.body.destination,
            "changed reader attachment"
        );
        self.addresses.check()?;
        let mut routes = Routes::new(issuer);
        for (service, profile, local, peer) in [
            (
                &offered.directory,
                profiles::IRS,
                self.addresses.directory,
                offered.addresses.directory,
            ),
            (
                &offered.storage,
                profiles::IDS,
                self.addresses.storage,
                offered.addresses.storage,
            ),
        ] {
            let link = self.dial(service, local, peer)?;
            if profile == profiles::IRS {
                routes.allow(
                    service.target(PROFILE),
                    Contact::Quic {
                        link: link.clone(),
                        binding: ATTACH,
                        proof: Box::new(offered.attachment.clone()),
                        admission: None,
                    },
                )?;
            }
            routes.allow(
                service.target(profile),
                Contact::Quic {
                    link,
                    binding: READER,
                    proof: Box::new(service.binding.clone()),
                    admission: Some(serde_json::to_vec(&attached.access)?),
                },
            )?;
        }
        routed(issuer, &pin.endpoint, routes.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::{Id, Wallet};

    #[test]
    fn tampering_with_the_address_or_either_binding_stops_before_dialing() -> Result<()> {
        let issuer = Wallet::new()?;
        let ids = Wallet::new()?;
        let service = |owner: &Wallet, profile: &str| -> Result<Service> {
            Ok(Service {
                neighbor: Identity::generate()?.certificate().to_vec(),
                binding: owner.sign(ServiceBinding {
                    network: issuer.credential(),
                    destination: owner.id(),
                    profile: profile.into(),
                    certificate: Identity::generate()?.certificate().to_vec(),
                    from: 10,
                    until: 20,
                })?,
            })
        };
        let directory = service(&issuer, profiles::IRS)?;
        let proof = issuer.sign(Published {
            attachment: issuer.sign(ServiceBinding {
                profile: PROFILE.into(),
                ..directory.binding.body.clone()
            })?,
            addresses: Addresses {
                directory: "10.77.3.2:44443".parse()?,
                storage: "10.77.3.2:44444".parse()?,
            },
            directory,
            storage: service(&ids, profiles::IDS)?,
        })?;
        Published::check(&proof, issuer.credential(), 10)?;
        assert!(Published::check(&proof, issuer.credential(), 20).is_err());
        let mut altered = proof.clone();
        altered.body.addresses.directory.set_port(53);
        assert!(Published::check(&altered, issuer.credential(), 10).is_err());
        let mut swapped = proof.body;
        swapped.storage.binding.body.destination = Id::new()?;
        assert!(Published::check(&issuer.sign(swapped)?, issuer.credential(), 10).is_err());
        Ok(())
    }
}
