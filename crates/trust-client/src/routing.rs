//! Local destination selection followed by a fresh, authenticated IRS lookup.
use crate::{Authority, ResourceClient, connect};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Id, Signed, Signer};
use protocol::{
    resolution::{Lookup, Resolution},
    resources::{Collection, Content, Definition, Exact, Record, Reply, Request, Snapshot, Target},
};
use std::{collections::BTreeMap, path::Path};
use transport::{Channel, pipe::Pipe};

/// The caller groups known definitions locally. Owners can rediscover IDs via Authority::assignments.
#[derive(Default)]
pub struct Catalog {
    entries: BTreeMap<Collection, (Definition, String)>,
    defaults: BTreeMap<(Id, String), Collection>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Destination {
    Selected(Collection),
    Choose(Vec<Collection>),
}

impl Catalog {
    pub fn add(&mut self, definition: Definition, group: &str) -> Result<()> {
        definition.validate()?;
        ensure!(
            !group.is_empty() && !self.entries.contains_key(&definition.collection),
            "invalid group or duplicate collection"
        );
        self.entries
            .insert(definition.collection, (definition, group.into()));
        Ok(())
    }

    /// Expand a group or schema into an explicit list before requesting assignments.
    pub fn select(
        &self,
        subject: Id,
        group: Option<&str>,
        schema: Option<&str>,
    ) -> Vec<Collection> {
        self.entries
            .iter()
            .filter_map(|(collection, (def, domain))| {
                (collection.subject == subject
                    && group.is_none_or(|g| g == domain)
                    && schema.is_none_or(|s| def.schemas.iter().any(|accepted| accepted == s)))
                .then_some(*collection)
            })
            .collect()
    }

    pub fn set_default(&mut self, collection: Collection, schema: &str) -> Result<()> {
        self.destination(collection.subject, schema, Some(collection))?;
        self.defaults
            .insert((collection.subject, schema.to_owned()), collection);
        Ok(())
    }

    pub fn destination(
        &self,
        subject: Id,
        schema: &str,
        explicit: Option<Collection>,
    ) -> Result<Destination> {
        let candidates = self.select(subject, None, Some(schema));
        if let Some(chosen) =
            explicit.or_else(|| self.defaults.get(&(subject, schema.into())).copied())
        {
            ensure!(
                candidates.contains(&chosen),
                "destination does not accept this schema"
            );
            return Ok(Destination::Selected(chosen));
        }
        match candidates.as_slice() {
            [] => anyhow::bail!("no collection for this schema"),
            [one] => Ok(Destination::Selected(*one)),
            _ => Ok(Destination::Choose(candidates)),
        }
    }
}

pub struct RoutedCollection {
    lookup: Lookup,
    resolution: Signed<Resolution>,
    channel: Channel<Pipe, Pipe>,
}

impl RoutedCollection {
    pub fn resolution(&self) -> &Signed<Resolution> {
        &self.resolution
    }
    pub fn revision(&self) -> u64 {
        self.resolution
            .body
            .assignment
            .as_ref()
            .expect("verified assignment")
            .revision
    }

    /// The circuit stays pinned to one host and one addressed collection.
    pub fn client(&mut self) -> ResourceClient<impl FnMut(Request) -> Result<Reply> + '_> {
        let network = self.resolution.issuer;
        let assignment = self
            .resolution
            .body
            .assignment
            .clone()
            .expect("verified assignment");
        let provider = assignment.locator.ids;
        ResourceClient::new(network, provider, move |request| {
            let collection = request.collection();
            ensure!(
                collection.subject == self.lookup.subject
                    && Some(collection.collection) == self.lookup.collection,
                "request outside selected collection"
            );
            self.channel.call(request.pattern(), &request)
        })
        .routed(assignment)
    }
}

pub struct Source {
    pub target: Target,
    /// An error is an incomplete source. An empty page is a successful result.
    pub result: Result<Snapshot>,
}

impl Authority {
    pub fn open_collection(
        &self,
        actor: &impl Signer,
        collection: Collection,
    ) -> Result<RoutedCollection> {
        self.open_collection_at(actor, collection, None)
    }

    /// Enforce an optional provider pin against the same fresh lookup used
    /// for the introduction. Never contact a substitute on mismatch.
    pub fn open_collection_at(
        &self,
        actor: &impl Signer,
        collection: Collection,
        expected: Option<crypto::Credential>,
    ) -> Result<RoutedCollection> {
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let resolution = self.private_lookup(actor, &lookup)?;
        let assignment = resolution
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?;
        ensure!(
            expected.is_none_or(|pin| pin == assignment.locator.ids),
            "assignment differs from preferred provider"
        );
        let path = Path::new(&assignment.locator.access_point);
        ensure!(path.is_absolute(), "expected an absolute operator endpoint");
        let stream = connect(path)?;
        let channel = Channel::connect(
            stream.try_clone()?,
            stream,
            self.issuer.id,
            actor,
            assignment.locator.ids,
        )?;
        Ok(RoutedCollection {
            lookup,
            resolution,
            channel,
        })
    }

    /// Start each requested source independently. A continuation uses that
    /// source's target and cursor, even after another source becomes available.
    pub fn snapshots(
        &self,
        actor: &impl Signer,
        targets: impl IntoIterator<Item = Target>,
    ) -> Vec<Source> {
        targets
            .into_iter()
            .map(|target| {
                let result = self
                    .open_collection(actor, target.collection())
                    .and_then(|mut route| route.client().snapshot(target));
                Source { target, result }
            })
            .collect()
    }
}

pub enum Save {
    Committed(Exact),
    Choose(Vec<Collection>),
}

/// An owner edit is signed only after the local destination is unambiguous.
pub struct Edit {
    pub key: Address,
    pub schema: String,
    pub revision: u64,
    pub content: Content,
}

impl Edit {
    pub fn save(
        self,
        catalog: &Catalog,
        network: &Authority,
        owner: &impl Signer,
        explicit: Option<Collection>,
    ) -> Result<Save> {
        let selected = catalog.destination(owner.id(), &self.schema, explicit)?;
        let collection = match selected {
            Destination::Choose(candidates) => return Ok(Save::Choose(candidates)),
            Destination::Selected(collection) => collection,
        };
        let mut route = network.open_collection(owner, collection)?;
        let revision = route.revision();
        let signed = owner.sign(Record {
            item: collection.item(self.key),
            schema: self.schema,
            revision: self.revision,
            content: self.content,
        })?;
        let exact = route.client().submit(revision, signed)?;
        Ok(Save::Committed(exact))
    }
}
