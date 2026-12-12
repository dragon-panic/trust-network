//! Index owner-signed service descriptors by profile. The circuit service controls admission.
use anyhow::Result;
use std::{collections::BTreeMap, path::Path};
use {
    circuit::{Caller, Pattern},
    crypto::{Credential, Id, Signed},
    protocol::Descriptor,
    store::{Aggregate, Stream},
};

#[derive(Default)]
struct Listings(BTreeMap<Id, Signed<Descriptor>>);
impl Aggregate for Listings {
    type Event = Signed<Descriptor>;
    fn apply(&mut self, listed: &Self::Event) {
        self.0.insert(listed.issuer.id, listed.clone());
    }
}
pub struct Discovery {
    service: Credential,
    stream: Stream<Listings>,
}
impl Discovery {
    pub fn at(root: &Path, service: Credential) -> Self {
        Self {
            service,
            stream: Stream::new(root.join(service.id.to_string()).join("discovery")),
        }
    }
    pub fn publish(&self, caller: &Caller, descriptor: Signed<Descriptor>) -> Result<()> {
        descriptor.verify(caller.for_service(self.service, Pattern::Command)?)?;
        self.stream.decide(|s, _| {
            let event = (s.0.get(&descriptor.issuer.id) != Some(&descriptor)).then_some(descriptor);
            Ok((event, ()))
        })
    }
    pub fn find(&self, caller: &Caller, profile: &str) -> Result<Vec<Signed<Descriptor>>> {
        caller.for_service(self.service, Pattern::Query)?;
        Ok(self
            .stream
            .state()?
            .0
            .into_values()
            .filter(|d| d.body.profile == profile)
            .collect())
    }
}
