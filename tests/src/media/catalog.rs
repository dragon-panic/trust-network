//! A catalog operator selects signed editions. Viewers query that operator's projection.
use super::Edition;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::Path,
};
use {
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Signed, Wallet},
    service_host::Network,
    store::{Aggregate, Stream},
    transfer::Reader,
    transport,
    transport::with_channel,
};

#[derive(Serialize, Deserialize)]
enum Decision {
    Listed {
        reference: Address,
        edition: Signed<Edition>,
    },
    Withdrawn(Address),
}
#[derive(Default)]
struct State(BTreeMap<Address, Signed<Edition>>);
impl Aggregate for State {
    type Event = Decision;
    fn apply(&mut self, event: &Decision) {
        match event {
            Decision::Listed { reference, edition } => {
                self.0.insert(*reference, edition.clone());
            }
            Decision::Withdrawn(r) => {
                self.0.remove(r);
            }
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Listing {
    pub reference: Address,
    pub title: String,
    pub segments: usize,
    pub duration_us: u64,
}
#[derive(Serialize, Deserialize)]
enum Query {
    Browse { after: Option<Address> },
    Get(Address),
}
pub const ROLES: [&str; 2] = ["catalog-a", "catalog-b"];
pub struct Catalog {
    service: Credential,
    stream: Stream<State>,
}
impl Catalog {
    fn at(root: &Path, service: Credential) -> Self {
        Self {
            service,
            stream: Stream::new(root.join(service.id.to_string()).join("media-catalog")),
        }
    }
    /// Local operator chooses the publisher to recognize when listing this edition.
    pub fn list(
        lab: &Network,
        name: &str,
        publisher: &str,
        edition: Signed<Edition>,
    ) -> Result<Address> {
        let operator = operator(lab, name)?;
        let pin = lab.attachment.role(publisher)?;
        ensure!(
            lab.directory()?.credential(pin.id)? == pin,
            "publisher identity conflict"
        );
        edition.verify(pin)?;
        edition.body.validate()?;
        let reference = edition.reference()?;
        Self::at(&lab.providers, operator.credential())
            .stream
            .decide(|s, _| {
                Ok((
                    (!s.0.contains_key(&reference))
                        .then_some(Decision::Listed { reference, edition }),
                    reference,
                ))
            })
    }
    pub fn withdraw(lab: &Network, name: &str, reference: Address) -> Result<()> {
        let operator = operator(lab, name)?;
        Self::at(&lab.providers, operator.credential())
            .stream
            .decide(|s, _| {
                Ok((
                    s.0.contains_key(&reference)
                        .then_some(Decision::Withdrawn(reference)),
                    (),
                ))
            })
    }
    fn query(&self, caller: &Caller, query: Query) -> Result<serde_json::Value> {
        caller.for_service(self.service, Pattern::Query)?;
        let state = self.stream.state()?;
        match query {
            Query::Get(id) => Ok(serde_json::to_value(
                state.0.get(&id).context("no visible listing")?,
            )?),
            Query::Browse { after } => {
                use std::ops::Bound::{Excluded, Unbounded};
                let rows: Vec<_> = state
                    .0
                    .range((after.map_or(Unbounded, Excluded), Unbounded))
                    .take(32)
                    .map(|(id, e)| Listing {
                        reference: *id,
                        title: e.body.title.clone(),
                        segments: e.body.segments.len(),
                        duration_us: e.body.segments.iter().map(|s| s.duration_us).sum(),
                    })
                    .collect();
                Ok(serde_json::to_value(rows)?)
            }
        }
    }
}
fn operator(lab: &Network, name: &str) -> Result<Wallet> {
    ensure!(ROLES.contains(&name), "unknown media catalog");
    lab.wallet(name)
}
pub fn serve(lab: &Network, name: &str, input: impl Read, output: impl Write) -> Result<()> {
    ensure!(ROLES.contains(&name), "unknown media catalog");
    service_host::endpoint::serve(
        lab,
        input,
        output,
        &[(name, "fixture/catalog/1")],
        |_, server, caller, q| Catalog::at(&lab.providers, server.credential()).query(caller, q),
    )
}
fn query<T: serde::de::DeserializeOwned>(
    reader: &Reader<'_>,
    catalog: &str,
    q: Query,
) -> Result<T> {
    ensure!(ROLES.contains(&catalog), "unknown media catalog");
    with_channel(
        reader.peer,
        reader.attachment.role("network")?.id,
        reader.wallet,
        reader.attachment.role(catalog)?,
        "fixture/catalog/1",
        |c| c.call(Pattern::Query, &q),
    )
}
pub fn browse(reader: &Reader<'_>, catalog: &str, after: Option<Address>) -> Result<Vec<Listing>> {
    query(reader, catalog, Query::Browse { after })
}
pub fn get(
    reader: &Reader<'_>,
    catalog: &str,
    publisher: &str,
    id: Address,
) -> Result<Signed<Edition>> {
    let edition: Signed<Edition> = query(reader, catalog, Query::Get(id))?;
    ensure!(
        edition.reference()? == id,
        "catalog substituted another edition"
    );
    edition.verify(reader.attachment.role(publisher)?)?;
    edition.body.validate()?;
    Ok(edition)
}
