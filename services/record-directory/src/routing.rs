//! Provider-private XOR routing. Peers exchange signed versions, including
//! withdrawals, so a nearer replica cannot undo a newer decision.
use super::*;
use anyhow::Context;
use circuit::Pattern;
use crypto::Wallet;
use protocol::{
    directory::{Reply, Request},
    profiles::DIRECTORY,
};
use serde::{Deserialize, Serialize};
use service_host::{Network, endpoint};
use std::collections::BTreeSet;

pub const NEIGHBORS: usize = 4;
pub const REPLICAS: usize = 3;
pub const HOPS: usize = 24;

pub fn node(id: Id) -> Address {
    Address::of(id.to_string().as_bytes())
}
pub fn distance(a: Address, b: Address) -> [u8; 32] {
    std::array::from_fn(|i| a.as_bytes()[i] ^ b.as_bytes()[i])
}

#[derive(Serialize, Deserialize)]
enum Peer {
    Find(Address),
    Store(Signed<Record>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Incoming {
    Topic(protocol::directory::topic::Request),
    Mirror(protocol::public::MirrorRequest),
    Public(Request),
    Internal(Peer),
}
#[derive(Serialize, Deserialize)]
struct Answer {
    neighbors: Vec<Id>,
    records: Vec<Signed<Record>>,
}
#[derive(Serialize)]
#[serde(untagged)]
enum Outgoing {
    Topic(protocol::directory::topic::Reply),
    Mirror(protocol::public::MirrorReply),
    Public(Reply),
    Internal(Answer),
}

pub struct Provider {
    pub(super) mirror: super::mirror::Mirror,
    pub(super) local: Directory,
    pub(super) peers: BTreeSet<Id>,
}
struct Search {
    values: Values,
    complete: bool,
    homes: Vec<Credential>,
}

impl Provider {
    pub fn new(lab: &Network, peers: &[Id]) -> Result<Self> {
        let own = lab.attachment.role("directory")?.id;
        let set = peers.iter().copied().collect::<BTreeSet<_>>();
        ensure!(
            set.len() == peers.len() && peers.len() <= HOPS && !set.contains(&own),
            "invalid directory peers"
        );
        Ok(Self {
            mirror: Default::default(),
            local: Directory::at(&lab.providers, lab.authority()?.issuer.id),
            peers: set,
        })
    }

    pub(super) fn neighbors(&self, key: Address) -> Vec<Id> {
        let mut nearest: Vec<_> = self.peers.iter().copied().collect();
        nearest.sort_by_key(|id| distance(node(*id), key));
        nearest.truncate(NEIGHBORS);
        nearest
    }

    fn find(
        &self,
        lab: &Network,
        owner: &Wallet,
        id: Id,
        key: Address,
    ) -> Result<(Credential, Answer)> {
        let network = lab.authority()?;
        let peer = network.locate(id, DIRECTORY)?.credential;
        let mut channel = network.channel(owner, peer, DIRECTORY)?;
        let answer: Answer = channel.call(Pattern::Query, &Peer::Find(key))?;
        ensure!(
            answer.neighbors.len() <= NEIGHBORS && answer.records.len() <= CAPACITY,
            "oversized peer answer"
        );
        Ok((peer, answer))
    }

    fn search(&self, lab: &Network, owner: &Wallet, key: Address) -> Result<Search> {
        let mut values = Values::new();
        let mut known = self.peers.clone();
        let mut tried = BTreeSet::from([owner.id()]);
        let mut homes = Vec::new();
        let mut complete = true;
        let mut keys = BTreeMap::new();
        let mut merge = |records: Vec<Signed<Record>>| -> Result<bool> {
            let mut valid = true;
            let now = types::now()?;
            for record in records {
                let body = &record.body;
                if !retained(body, now) {
                    continue;
                }
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    keys.entry(body.publisher)
                {
                    let Ok(resolution) = lab.resolve(body.publisher) else {
                        valid = false;
                        continue;
                    };
                    entry.insert(resolution.credential);
                }
                if Record::verify(&record, self.local.network, key, keys[&body.publisher], now)
                    .is_err()
                {
                    valid = false;
                    continue;
                }
                if let Some(old) = values.get(&body.cursor()) {
                    ensure!(
                        old.body.revision != body.revision || old == &record,
                        "publisher signed conflicting revisions"
                    );
                    if old.body.revision >= body.revision {
                        continue;
                    }
                }
                values.insert(body.cursor(), record);
            }
            Ok(valid)
        };
        complete &= merge(self.local.snapshot(key)?.into_values().collect())?;
        for _ in 0..HOPS {
            let Some(id) = known
                .difference(&tried)
                .copied()
                .min_by_key(|id| distance(node(*id), key))
            else {
                break;
            };
            tried.insert(id);
            cost::count("directory_hops", "find", 1);
            let Ok((peer, answer)) = self.find(lab, owner, id, key) else {
                complete = false;
                continue;
            };
            homes.push(peer);
            known.extend(answer.neighbors);
            complete &= merge(answer.records)?;
        }
        complete &= known.is_subset(&tried);
        homes.sort_by_key(|c| distance(node(c.id), key));
        homes.truncate(REPLICAS);
        Ok(Search {
            values,
            complete,
            homes,
        })
    }

    fn write(
        &self,
        lab: &Network,
        owner: &Wallet,
        actor: Credential,
        record: Signed<Record>,
    ) -> Result<Reply> {
        // The local key stream already checks signatures, conflicts and slot
        // capacity atomically. Only a peered writer needs remote revisions.
        if self.peers.is_empty() {
            return Ok(Reply::Applied(self.local.apply(
                actor,
                &record,
                types::now()?,
            )?));
        }
        let key = record.body.key;
        Record::verify(&record, self.local.network, key, actor, types::now()?)?;
        let search = self.search(lab, owner, key)?;
        if let Some(old) = search.values.get(&record.body.cursor()) {
            ensure!(
                old == &record
                    || (old.body.revision < record.body.revision
                        && old.body.issued <= record.body.issued),
                "stale or conflicting directory revision"
            );
        }
        let digest = self.local.apply(actor, &record, types::now()?)?;
        // A retry can restore missing replicas after the local commit.
        for peer in search.homes {
            let result = lab.channel(owner, peer, DIRECTORY).and_then(|mut c| {
                c.call::<_, Reply>(Pattern::Command, &Peer::Store(record.clone()))
            });
            if !matches!(result, Ok(Reply::Applied(r)) if r == digest) {
                cost::count("directory_replication", "pending", 1);
            }
        }
        Ok(Reply::Applied(digest))
    }

    pub fn serve(&self, lab: &Network, stream: endpoint::Stream) -> Result<()> {
        let (input, output) = stream.split();
        endpoint::serve(
            lab,
            cost::Traffic("records", input),
            cost::Traffic("records", output),
            &[("directory", DIRECTORY)],
            |_, owner, caller, request| {
                let actor = |pattern| caller.for_service(owner.credential(), pattern);
                let result = match request {
                    Incoming::Topic(request) => {
                        let network = lab.authority()?.issuer;
                        ensure!(caller.network() == network, "wrong topic network");
                        return super::topic::handle(
                            &lab.providers,
                            network,
                            owner,
                            actor(request.pattern())?,
                            request,
                            |id| Ok(lab.resolve(id)?.credential),
                            types::now,
                        )
                        .map(Outgoing::Topic);
                    }
                    Incoming::Mirror(query) => {
                        let pattern = if matches!(query, protocol::public::MirrorRequest::Seed(_)) {
                            Pattern::Command
                        } else {
                            Pattern::Query
                        };
                        return self
                            .mirror_request(lab, owner, actor(pattern)?, query)
                            .map(Outgoing::Mirror);
                    }
                    Incoming::Public(Request::Lookup { key, after }) => {
                        actor(Pattern::Query)?;
                        cost::count("directory_calls", "lookup", 1);
                        let search = self.search(lab, owner, key)?;
                        Reply::Resolved(page(
                            search.values,
                            key,
                            after,
                            types::now()?,
                            search.complete,
                        ))
                    }
                    Incoming::Public(Request::Publish(record)) if record.body.value.is_some() => {
                        self.write(lab, owner, actor(Pattern::Command)?, *record)?
                    }
                    Incoming::Public(Request::Withdraw(record)) if record.body.value.is_none() => {
                        self.write(lab, owner, actor(Pattern::Command)?, *record)?
                    }
                    Incoming::Public(_) => anyhow::bail!("wrong directory operation"),
                    Incoming::Internal(request) => {
                        let pattern = match request {
                            Peer::Find(_) => Pattern::Query,
                            Peer::Store(_) => Pattern::Command,
                        };
                        let remote = actor(pattern)?;
                        ensure!(
                            self.peers.contains(&remote.id)
                                && lab.authority()?.locate(remote.id, DIRECTORY)?.credential
                                    == remote,
                            "not a configured directory peer"
                        );
                        match request {
                            Peer::Find(key) => {
                                let records = self.local.snapshot(key)?.into_values().collect();
                                return Ok(Outgoing::Internal(Answer {
                                    neighbors: self.neighbors(key),
                                    records,
                                }));
                            }
                            Peer::Store(record) => {
                                let publisher = lab
                                    .resolve(record.body.publisher)
                                    .context("unknown directory publisher")?
                                    .credential;
                                Reply::Applied(self.local.apply(
                                    publisher,
                                    &record,
                                    types::now()?,
                                )?)
                            }
                        }
                    }
                };
                Ok(Outgoing::Public(result))
            },
        )
    }
}
