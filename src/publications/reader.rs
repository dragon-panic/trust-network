use super::*;
use std::collections::{BTreeMap, VecDeque};

pub const FOLLOW: &str = "tn/publication-follow/1";

/// Store as a private value. Even the set of seen IDs can disclose interests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub network: Id,
    pub source: Item,
    pub labels: Vec<String>,
    pub notify: bool,
    pub max_age_seconds: u64,
    latest: Option<Exact>,
    seen: BTreeSet<String>,
    #[serde(default)]
    public_history: crate::public::History,
}

/// The pin identifies the verified source. A saved view can filter the
/// entries locally. Persist the checkpoint before surfacing alerts.
#[derive(Debug, Serialize)]
pub struct Selection {
    network: Id,
    pub pin: Exact,
    pub document: Document,
    pub new_entries: Vec<String>,
}

impl Follow {
    pub fn new(network: Id, address: &str) -> Result<Self> {
        let Link::Address { item, schema } = select(network, address)? else {
            anyhow::bail!("follow a stable address, save an exact pin separately")
        };
        ensure!(schema == SCHEMA, "expected publication");
        Ok(Self {
            network,
            source: item,
            labels: vec![],
            notify: true,
            max_age_seconds: 0,
            latest: None,
            seen: BTreeSet::new(),
            public_history: Default::default(),
        })
    }

    /// Carry withdrawal and rotation checkpoints across reader installations.
    pub fn remember_in(&self, history: &mut crate::public::History) -> Result<()> {
        history.merge(&self.public_history)
    }

    pub fn latest(&self) -> Option<&Exact> {
        self.latest.as_ref()
    }

    /// Keep verified release, placement and credential revisions in this
    /// private follow, including withdrawals. An unchanged edition can still
    /// advance those decisions. Persist the follow whenever it changes.
    pub fn refresh_public(
        &mut self,
        network: Credential,
        proof: &crate::public::Proof,
        now: u64,
        max_age: u64,
        fetch: impl FnOnce(Payload) -> Result<Vec<u8>>,
    ) -> Result<Option<Selection>> {
        use crate::public::{Evidence, Scope};
        ensure!(network.id == self.network, "wrong network");
        let mut history = self.public_history.clone();
        history.accept(
            network,
            &Scope::Edition(self.source, SCHEMA.into()),
            &Evidence::Edition(Box::new(proof.clone())),
            now,
            max_age,
        )?;
        let changed = if let Some(stored) = &proof.accepted {
            self.refresh(
                network.id,
                stored.resolution.body.credential,
                &stored.record,
                fetch,
            )?
        } else {
            None
        };
        self.public_history = history;
        Ok(changed)
    }

    /// A failed check leaves the previous checkpoint intact. An unchanged head
    /// needs neither a stream nor a replay of the document.
    pub fn refresh(
        &mut self,
        network: Id,
        publisher: Credential,
        signed: &Signed<Record>,
        fetch: impl FnOnce(Payload) -> Result<Vec<u8>>,
    ) -> Result<Option<Selection>> {
        ensure!(network == self.network, "wrong network");
        let pin = Record::verify(signed, publisher, self.source, SCHEMA)?;
        if let Some(last) = &self.latest {
            if last == &pin {
                return Ok(None);
            }
            ensure!(
                last.item == pin.item && last.revision < pin.revision,
                "rollback or conflicting publication"
            );
        }
        let (_, document) = Document::open(
            network,
            &Link::Revision(pin.clone()),
            publisher,
            signed,
            fetch,
        )?;
        let mut new_entries = vec![];
        for entry in &document.entries {
            if self.seen.insert(entry.id.clone()) && document.form == Form::Feed && self.notify {
                new_entries.push(entry.id.clone());
            }
        }
        self.latest = Some(pin.clone());
        Ok(Some(Selection {
            network,
            pin,
            document,
            new_entries,
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Introduction {
    pub network: Id,
    pub source: Item,
    pub entry: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub read: BTreeSet<Introduction>,
    pub notes: Vec<(Exact, String)>,
    pub pins: Vec<Exact>,
    pub progress: Vec<(Exact, u64)>,
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub edition: Exact,
    pub introductions: Vec<(Introduction, Entry, bool)>,
    pub reviews: BTreeMap<String, Signed<Record>>,
}

/// Group only verified targets in one selected network. Resolve from a local
/// index or an approved connection. An old review stays with the earlier cut.
pub fn group<'a>(
    network: Id,
    sources: impl IntoIterator<Item = &'a Selection>,
    reading: &Reading,
    mut resolve: impl FnMut(&Link) -> Result<(Credential, Signed<Record>)>,
    mut recognize: impl FnMut(Id) -> Result<Credential>,
) -> Result<Vec<Group>> {
    let mut groups = BTreeMap::new();
    for selection in sources {
        ensure!(
            selection.network == network,
            "selection for another network"
        );
        for entry in &selection.document.entries {
            let origin = Introduction {
                network,
                source: selection.pin.item,
                entry: entry.id.clone(),
            };
            for reference in &entry.references {
                let target = select(network, &reference.address)?;
                let (owner, signed) = resolve(&target)?;
                let pin = Record::verify(&signed, owner, target.item(), target.schema())?;
                ensure!(
                    target.matches(&pin) && signed.body.content != Content::Removed,
                    "target unavailable or changed"
                );
                let mut introduce =
                    |edition: Exact, review: Option<&Signed<Record>>| -> Result<()> {
                        let group = groups.entry(edition.digest).or_insert_with(|| Group {
                            edition,
                            introductions: vec![],
                            reviews: BTreeMap::new(),
                        });
                        if !group.introductions.iter().any(|(key, _, _)| key == &origin) {
                            group.introductions.push((
                                origin.clone(),
                                entry.clone(),
                                !reading.read.contains(&origin),
                            ));
                        }
                        if let Some(signed) = review {
                            group
                                .reviews
                                .insert(signed.reference()?.to_string(), signed.clone());
                        }
                        Ok(())
                    };
                introduce(pin, None)?;
                if let Some(signed) = &reference.review {
                    let review =
                        Review::verify(signed, recognize(signed.issuer.id)?, network, &target)?;
                    let exact = Link::Revision(review.edition.clone());
                    let (owner, record) = resolve(&exact)?;
                    review.edition.verify(&record, owner)?;
                    introduce(review.edition, Some(signed))?;
                }
            }
        }
    }
    Ok(groups.into_values().collect())
}

/// Traversal is opt-in. Give the transport the remaining byte allowance before
/// each request. Denials and missing branches do not hide other selections.
pub struct Limits {
    pub depth: usize,
    pub visits: usize,
    pub bytes: usize,
}

pub fn traverse(
    network: Id,
    root: Link,
    mut limits: Limits,
    allow: impl Fn(&Link) -> bool,
    mut fetch: impl FnMut(&Link, usize) -> Result<(Credential, Signed<Record>, Vec<u8>)>,
) -> Vec<(Link, Result<Document>)> {
    let mut pending = VecDeque::from([(root, 0)]);
    let mut visited = BTreeSet::new();
    let mut results = vec![];
    while let Some((link, depth)) = pending.pop_front() {
        if limits.bytes == 0 || visited.len() == limits.visits {
            break;
        }
        if link.schema() != SCHEMA || !allow(&link) || !visited.insert(link.item()) {
            continue;
        }
        let result = (|| {
            let (owner, signed, bytes) = fetch(&link, limits.bytes)?;
            let size = serde_json::to_vec(&signed)?
                .len()
                .saturating_add(bytes.len());
            let remaining = limits.bytes;
            limits.bytes = remaining.saturating_sub(size);
            ensure!(size <= remaining, "traversal budget exhausted");
            let (_, doc) = Document::open(network, &link, owner, &signed, |_| Ok(bytes))?;
            if depth < limits.depth {
                for reference in doc.entries.iter().flat_map(|e| &e.references) {
                    let next = select(network, &reference.address)?;
                    if next.schema() == SCHEMA {
                        pending.push_back((next, depth + 1));
                    }
                }
            }
            Ok(doc)
        })();
        results.push((link, result));
    }
    results
}

pub const VIEW: &str = "tn/publication-view/1";
pub const READING: &str = "tn/publication-reading/1";

/// A query is private. It holds stable source IDs and no local permission
/// to contact those sources, disclose a result or start a program.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub network: Id,
    pub sources: BTreeSet<Item>,
    pub tag: Option<String>,
    pub unread_only: bool,
}

/// The host can give an approved player just this one edition.
#[derive(Debug, Serialize)]
pub struct Play {
    pub network: Id,
    pub edition: Exact,
}

impl View {
    pub fn select(&self, sources: &[Selection], reading: &Reading) -> Vec<Selection> {
        sources
            .iter()
            .filter(|s| s.network == self.network && self.sources.contains(&s.pin.item))
            .map(|s| {
                let mut doc = s.document.clone();
                doc.entries.retain(|e| {
                    self.tag.as_ref().is_none_or(|tag| e.tags.contains(tag))
                        && (!self.unread_only
                            || !reading.read.contains(&Introduction {
                                network: self.network,
                                source: s.pin.item,
                                entry: e.id.clone(),
                            }))
                });
                Selection {
                    network: self.network,
                    pin: s.pin.clone(),
                    document: doc,
                    new_entries: vec![],
                }
            })
            .collect()
    }

    /// An edited selection gets its own IDs and captions. Do not export the
    /// query, original notes, reading state or local delivery policy.
    pub fn curate(&self, title: String, selected: Vec<(String, String, Play)>) -> Result<Document> {
        let entries = selected
            .into_iter()
            .map(|(id, caption, play)| -> Result<_> {
                ensure!(
                    play.network == self.network,
                    "selection from another network"
                );
                let address = ResourceAddress {
                    network: Some(self.network),
                    link: Link::Revision(play.edition),
                }
                .to_string();
                Ok(Entry {
                    id,
                    title: Some(caption),
                    references: vec![Reference {
                        name: "work".into(),
                        address,
                        review: None,
                    }],
                    summary: None,
                    attribution: None,
                    tags: vec![],
                    date: None,
                })
            })
            .collect::<Result<_>>()?;
        let doc = Document {
            title,
            description: String::new(),
            presentation: None,
            form: Form::OrderedList,
            entries,
        };
        doc.links(self.network)?;
        Ok(doc)
    }
}
