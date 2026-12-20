//! A signed route identifies a destination. Only local configuration supplies
//! the next hop and authorizes its use for a particular credential and profile.
use crate::{
    endpoint::{ConnectionMethod, ROUTE, Stream},
    link::{Binding, Link, ServiceBinding},
    pipe,
};
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id, Signed};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// A minimum payload rate in bits per second and a total new spending
/// ceiling in billionths of a cent. Zero defaults to best effort, free only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Delivery {
    pub deadline: Option<Instant>,
    pub minimum_bps: u64,
    pub max_nanocents: u64,
}

impl Delivery {
    pub fn narrow(self, requested: Self) -> Self {
        Self {
            deadline: self.deadline.into_iter().chain(requested.deadline).min(),
            minimum_bps: self.minimum_bps.max(requested.minimum_bps),
            max_nanocents: self.max_nanocents.min(requested.max_nanocents),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub service: Credential,
    pub profile: String,
    pub destination: Id,
}

/// A private installation can offer the same service over local IPC and
/// a virtual link while publishing only its stable destination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalRoute {
    pub target: Target,
    pub contact: ConnectionMethod,
}

impl LocalRoute {
    pub fn find<'a>(
        entries: &'a [Self],
        service: Credential,
        profile: &str,
    ) -> Result<Option<&'a Self>> {
        let mut matches = entries
            .iter()
            .filter(|e| e.target.service == service && e.target.profile == profile);
        let entry = matches.next();
        ensure!(matches.next().is_none(), "conflicting local contacts");
        if let Some(entry) = entry {
            entry.contact.local_path()?;
        }
        Ok(entry)
    }
}

pub struct Routes {
    pub network: Credential,
    entries: Vec<(Target, Contact)>,
}

pub enum Contact {
    Operator(ConnectionMethod),
    Quic {
        link: Link,
        binding: Binding,
        proof: Box<Signed<ServiceBinding>>,
        /// Optional capability presented only inside the pinned service session.
        admission: Option<Vec<u8>>,
    },
}

impl Routes {
    pub fn new(network: Credential) -> Self {
        Self {
            network,
            entries: Vec::new(),
        }
    }

    pub fn allow(&mut self, target: Target, contact: Contact) -> Result<()> {
        ensure!(
            protocol::resources::versioned(&target.profile),
            "invalid route profile"
        );
        ensure!(
            !self.entries.iter().any(|(key, _)| key == &target),
            "conflicting route"
        );
        match &contact {
            Contact::Operator(method) => {
                method.local_path()?;
            }
            Contact::Quic { proof, .. } => {
                ServiceBinding::check(proof, self.network, &target, types::now()?)?
            }
        }
        self.entries.push((target, contact));
        Ok(())
    }

    fn find(
        &self,
        service: Credential,
        profile: &str,
        destination: Id,
    ) -> Option<&(Target, Contact)> {
        self.entries.iter().find(|(key, _)| {
            key.destination == destination && key.service == service && key.profile == profile
        })
    }
}

/// A locally configured FIFO authority can use its local operator's paths.
/// A routed authority can use only destinations in its own installed table.
#[derive(Clone, Copy)]
pub enum Policy<'a> {
    Local(&'a [LocalRoute]),
    Routed(&'a Routes),
}

impl Policy<'_> {
    pub fn select(
        self,
        service: Credential,
        profile: &str,
        offered: impl IntoIterator<Item = ConnectionMethod>,
    ) -> Result<ConnectionMethod> {
        let mut installed = false;
        for method in offered {
            method.validate()?;
            let allowed = match (method.method.as_str(), self) {
                (pipe::METHOD, Policy::Local(_)) => true,
                (ROUTE, Policy::Local(entries)) => {
                    let destination = method.destination()?;
                    LocalRoute::find(entries, service, profile)?
                        .is_some_and(|entry| entry.target.destination == destination)
                }
                (ROUTE, Policy::Routed(routes)) => routes
                    .find(service, profile, method.destination()?)
                    .is_some(),
                (pipe::METHOD, Policy::Routed(_)) => false,
                _ => continue,
            };
            if allowed {
                return Ok(method);
            }
            installed = true;
        }
        ensure!(
            !installed,
            "disallowed connection method for this service and profile"
        );
        anyhow::bail!("unsupported connection method")
    }

    pub fn open(
        self,
        service: Credential,
        profile: &str,
        method: &ConnectionMethod,
        delivery: Delivery,
    ) -> Result<Stream> {
        ensure!(
            delivery.minimum_bps == 0,
            "required delivery rate unavailable"
        );
        super::with_deadline(delivery.deadline, || {
            if crate::remaining(std::time::Duration::MAX).is_zero() {
                return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
            }
            self.dial(service, profile, method)
                .map(|s| s.until(delivery.deadline))
        })
    }

    fn dial(self, service: Credential, profile: &str, method: &ConnectionMethod) -> Result<Stream> {
        let selected = self.select(service, profile, [method.clone()])?;
        match self {
            Policy::Local(entries) if selected.method == ROUTE => {
                LocalRoute::find(entries, service, profile)?
                    .context("local contact unavailable")?
                    .contact
                    .connect_local()
            }
            Policy::Local(_) => selected.connect_local(),
            Policy::Routed(routes) => {
                let (target, contact) = routes
                    .find(service, profile, selected.destination()?)
                    .context("route unavailable")?;
                match contact {
                    Contact::Operator(local) => local.connect_local(),
                    Contact::Quic {
                        link,
                        binding,
                        proof,
                        admission,
                    } => {
                        let mut stream = link.open(*binding, routes.network, target, proof)?;
                        if let Some(bytes) = admission {
                            crate::send(&mut stream, bytes)?;
                        }
                        Ok(stream)
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;
    use std::path::Path;

    #[test]
    fn stricter_limits_survive_nested_handles() -> Result<()> {
        let now = Instant::now();
        let first = Delivery {
            deadline: Some(now),
            minimum_bps: 100,
            max_nanocents: 40,
        };
        let second = Delivery {
            deadline: None,
            minimum_bps: 10,
            max_nanocents: 5,
        };
        let limits = first.narrow(second);
        assert_eq!(limits, second.narrow(first));
        assert_eq!(
            limits,
            Delivery {
                max_nanocents: 5,
                ..first
            }
        );
        assert_eq!(Delivery::default().narrow(first).max_nanocents, 0);
        let unavailable = Policy::Local(&[]).open(
            Wallet::new()?.credential(),
            "addition/1",
            &ConnectionMethod::from_path(Path::new("/no/such/listener"))?,
            second,
        );
        assert_eq!(
            unavailable.err().unwrap().to_string(),
            "required delivery rate unavailable"
        );
        Ok(())
    }

    #[test]
    fn only_exact_local_grants_can_supply_a_contact() -> Result<()> {
        let network = Wallet::new()?.credential();
        let service = Wallet::new()?.credential();
        let mut routes = Routes::new(network);
        let destination = Id::new()?;
        let target = Target {
            service,
            profile: "addition/1".into(),
            destination,
        };
        let local = ConnectionMethod::from_path(Path::new("/operator/math"))?;
        routes.allow(target.clone(), Contact::Operator(local.clone()))?;
        assert!(
            routes
                .allow(target, Contact::Operator(local.clone()))
                .is_err()
        );
        let policy = Policy::Routed(&routes);
        let approved = ConnectionMethod::routed(destination);
        let offered = || [local.clone(), approved.clone()];
        assert_eq!(policy.select(service, "addition/1", offered())?, approved);
        assert!(policy.select(service, "addition/2", offered()).is_err());
        let other = Wallet::for_id(service.id)?.credential();
        assert!(policy.select(other, "addition/1", offered()).is_err());
        assert!(policy.select(service, "addition/1", [local]).is_err());
        for invalid in ["127.0.0.1:8080", "/run/agent", "sh -c true", ""] {
            let bad = ConnectionMethod {
                method: ROUTE.into(),
                endpoint: invalid.into(),
            };
            assert!(
                policy
                    .select(service, "addition/1", [bad, approved.clone()])
                    .is_err()
            );
        }
        assert!(ConnectionMethod::from_path(Path::new(&approved.locator()?)).is_err());
        Ok(())
    }
}
