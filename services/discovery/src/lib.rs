//! Index owner-signed service descriptors by profile. The circuit service controls admission.
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, path::Path};
use {
    circuit::{Caller, Pattern},
    crypto::{Credential, Id, Signed},
    protocol::Descriptor,
    store::{Aggregate, Stream},
};

#[derive(Default)]
struct Listings(BTreeMap<Id, Vec<Signed<Descriptor>>>);
impl Aggregate for Listings {
    type Event = Signed<Descriptor>;
    fn apply(&mut self, listed: &Self::Event) {
        self.0
            .entry(listed.issuer.id)
            .or_default()
            .push(listed.clone());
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
    /// Supply the issuer's previous listing revision, initially zero.
    /// A retry uses the same expected revision and signed descriptor.
    pub fn publish(
        &self,
        caller: &Caller,
        expected: u64,
        descriptor: Signed<Descriptor>,
    ) -> Result<u64> {
        self.stream.decide(|s, _| {
            descriptor.verify(caller.for_service(self.service, Pattern::Command)?)?;
            let history =
                s.0.get(&descriptor.issuer.id)
                    .map_or(&[][..], Vec::as_slice);
            let index = usize::try_from(expected).context("listing revision conflict")?;
            if let Some(listed) = history.get(index) {
                ensure!(listed == &descriptor, "listing revision conflict");
                return Ok((None, expected + 1));
            }
            ensure!(index == history.len(), "listing revision conflict");
            Ok((Some(descriptor), expected + 1))
        })
    }
    pub fn find(&self, caller: &Caller, profile: &str) -> Result<Vec<Signed<Descriptor>>> {
        caller.for_service(self.service, Pattern::Query)?;
        Ok(self
            .stream
            .state()?
            .0
            .into_values()
            .filter_map(|mut history| history.pop())
            .filter(|d| d.body.profile == profile)
            .collect())
    }
}
