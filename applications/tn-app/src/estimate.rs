//! Private trial catalog. Each price group has its own key. An estimate
//! stays attached to the verified edition used when the fields were edited.
use crate::kit::{self, Objects, Release, Source};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trust_network::{
    Address, Credential, Signer,
    data::Edition,
    directory::TrackerHint,
    resources::{Exact, Item, Record},
};

pub mod orders;
pub const SCHEMA: &str = "trial/prices/1";

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub from: u64,
    pub until: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    part: u32,
    unit: u64,
}

pub struct Group(Source, Objects);

impl Group {
    pub fn new(rows: impl Iterator<Item = (u32, u64)>) -> Result<Self> {
        let rows = rows
            .map(|(part, unit)| Price { part, unit })
            .collect::<Vec<_>>();
        ensure!(!rows.is_empty(), "empty price group");
        let mut data = serde_json::to_vec(&rows)?;
        data.push(b'\n');
        let mut objects = Objects::new();
        Ok(Self(kit::pack("prices", data, &mut objects)?, objects))
    }
}

pub fn publish(
    supplier: &impl Signer,
    item: Item,
    prior: Option<&Exact>,
    dates: Window,
    groups: &[&Group],
    tracker: TrackerHint,
) -> Result<Release> {
    ensure!(dates.from < dates.until, "empty price window");
    let mut objects = Objects::new();
    let mut line = serde_json::to_vec(&dates)?;
    line.push(b'\n');
    let header = kit::pack("dates", line, &mut objects)?;
    for g in groups {
        objects.extend(g.1.clone());
    }
    kit::assemble(
        supplier,
        item,
        SCHEMA,
        prior,
        tracker,
        objects,
        std::iter::once(&header).chain(groups.iter().map(|g| &g.0)),
    )
}

pub struct Catalog {
    pub edition: Exact,
    pub dates: Window,
    prices: BTreeMap<u32, u64>,
}

impl Catalog {
    pub fn open(
        supplier: Credential,
        item: Item,
        link: &kit::PublicLink,
        fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Self> {
        let edition = Record::verify(&link.record, supplier, item, SCHEMA)?;
        let mut stream = Edition::open(
            &edition,
            &link.record,
            supplier,
            &serde_json::to_vec(&link.material)?,
        )?;
        ensure!(
            stream.payload().length <= kit::MAX_PACKAGE as u64,
            "catalog too large"
        );
        let mut data = Vec::new();
        stream.copy(fetch, &mut data)?;
        ensure!(stream.verified(), "unverified prices");
        let mut lines = std::str::from_utf8(&data)?.lines();
        let dates: Window = serde_json::from_str(lines.next().context("missing dates")?)?;
        ensure!(dates.from < dates.until, "invalid effective dates");
        let mut prices = BTreeMap::new();
        for line in lines {
            for row in serde_json::from_str::<Vec<Price>>(line)? {
                ensure!(
                    row.unit > 0 && prices.insert(row.part, row.unit).is_none(),
                    "invalid or repeated price"
                );
            }
        }
        ensure!(!prices.is_empty(), "empty catalog");
        Ok(Self {
            edition,
            dates,
            prices,
        })
    }
    pub fn edit(&self, customer: String, part: u32, quantity: u32, at: u64) -> Result<Estimate> {
        let unit = *self.prices.get(&part).context("part not found")?;
        ensure!(quantity > 0, "empty estimate");
        Ok(Estimate {
            customer,
            part,
            quantity,
            unit,
            catalog: self.edition.clone(),
            dates: self.dates,
            prepared: at,
            total: unit
                .checked_mul(quantity.into())
                .context("estimate overflow")?,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct Estimate {
    pub customer: String,
    pub part: u32,
    pub quantity: u32,
    pub unit: u64,
    pub total: u64,
    pub catalog: Exact,
    pub dates: Window,
    pub prepared: u64,
}
impl Estimate {
    pub fn needs_confirmation(&self, at: u64) -> bool {
        at < self.dates.from || at >= self.dates.until
    }
    pub fn fields(&self, inquire: bool, available: Option<u32>) -> Fields {
        Fields {
            part: self.part,
            quantity: self.quantity,
            unit: self.unit,
            inquire,
            available,
        }
    }
}

/// The finite worker input excludes customer details, supplier routes and payment state.
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Fields {
    pub part: u32,
    pub quantity: u32,
    pub unit: u64,
    pub inquire: bool,
    pub available: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub total: u64,
    pub lookup: Option<u32>,
    pub sufficient: Option<bool>,
}
impl Fields {
    pub fn expected(&self) -> Result<View> {
        ensure!(self.unit > 0 && self.quantity > 0, "empty input");
        Ok(View {
            total: self
                .unit
                .checked_mul(self.quantity.into())
                .context("estimate overflow")?,
            lookup: self.inquire.then_some(self.part),
            sufficient: self.available.map(|v| v >= self.quantity),
        })
    }
}
