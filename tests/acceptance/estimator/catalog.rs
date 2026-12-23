//! Produce signed price groups for the independent supplier in the parts trial.
use crate::application_bundles::{self, Objects, Release, Source};
use anyhow::{Result, ensure};
use tn_app::estimate::{Price, SCHEMA, Window};
use trust_network::{
    Signer,
    directory::TrackerHint,
    resources::{Exact, Item},
};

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
        Ok(Self(
            application_bundles::pack("prices", data, &mut objects)?,
            objects,
        ))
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
    let header = application_bundles::pack("dates", line, &mut objects)?;
    for g in groups {
        objects.extend(g.1.clone());
    }
    application_bundles::assemble(
        supplier,
        item,
        SCHEMA,
        prior,
        tracker,
        objects,
        std::iter::once(&header).chain(groups.iter().map(|g| &g.0)),
    )
}
