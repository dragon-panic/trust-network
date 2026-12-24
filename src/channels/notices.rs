//! A watch is a hint about a known author. It cannot add an author, fetch a
//! file, hide a record, or certify that a silent publisher never existed.
use super::Source;
use crate::{
    Address, Authority, Credential, Id, Result, Signer,
    channel::{Action, Channel, Reply, Request},
    directory::topic::{Topic, WINDOW},
};
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
pub struct Discovery {
    channel: Channel,
    reader: Id,
    // Store only the topic commitment, never the discovery secret.
    position: Option<(Credential, Address, Address)>,
}

#[derive(Debug, Default)]
pub struct Updates {
    pub added: usize,
    /// True after a cold lookup, replacement or an expired subscription.
    /// A fresh snapshot has no account of expired or silent publishers.
    pub snapshot: bool,
    pub unknown: BTreeSet<Id>,
    pub unavailable: BTreeSet<Id>,
    pub unrelated: BTreeSet<Id>,
    pub more: bool,
}

impl Discovery {
    pub fn new(channel: Channel, reader: Id) -> Self {
        Self {
            channel,
            reader,
            position: None,
        }
    }

    /// Forget the notification cursor. This changes no membership or source.
    pub fn cancel(&mut self) {
        self.position = None
    }

    /// One bounded watch page, or a complete lookup after a gap. Save the
    /// sources and this cursor together. Failed sources keep their prior
    /// positions and the notification page is retried on the next call.
    pub fn poll(
        &mut self,
        authority: &Authority,
        actor: &impl Signer,
        sources: &mut [Source],
    ) -> Result<Updates> {
        let channel = self.channel;
        ensure!(
            actor.id() == self.reader
                && authority.issuer == channel.network
                && sources.len() <= 128,
            "wrong channel observer"
        );
        let mut known = BTreeMap::new();
        for s in sources {
            ensure!(
                s.channel == channel
                    && s.reader == self.reader
                    && known.insert(s.author, s).is_none(),
                "unrelated or repeated source"
            );
        }
        let Reply::Topic { topic, definition } = authority.channel_request(
            actor,
            None,
            &Request {
                channel,
                action: Action::Observe,
            },
        )?
        else {
            anyhow::bail!("missing current topic")
        };
        let d = &definition.body;
        let topic = Topic {
            network: authority.issuer,
            owner: authority.issuer.id,
            name: topic,
        };
        let address = channel.address()?;
        let mut directory = authority.directory(actor, d.discovery)?;
        let mut updated = Updates::default();
        let mut notices = vec![];
        let mut next = None;
        if let Some((provider, commitment, cursor)) = self.position
            && (provider, commitment) == (d.discovery, d.topic)
        {
            let mut watch = directory.watch_topic(topic, address, cursor)?;
            let page = watch.poll()?.body;
            next = page.cursor;
            updated.more = page.more;
            notices = page.records;
            watch.cancel();
        }
        if next.is_none() {
            updated.snapshot = true;
            let mut after = None;
            loop {
                let page = directory.lookup_topic(topic, address, after)?.body;
                after = page.continuation()?;
                notices.extend(page.records);
                ensure!(notices.len() <= WINDOW, "too many topic markers");
                if after.is_none() {
                    next = page.cursor;
                    break;
                }
            }
        }
        let mut changes = BTreeMap::new();
        for record in notices {
            changes.insert(record.body.publisher, topic.marker(address, &record.body)?);
        }
        for (author, marker) in changes {
            let Some(marker) = marker else { continue };
            let Some(source) = known.get_mut(&author) else {
                updated.unknown.insert(author);
                continue;
            };
            let received = |s: &Source| s.entries().iter().any(|r| r.receipt.body.record == marker);
            if !source.gap && received(source) {
                continue;
            }
            match source.refresh(authority, actor) {
                Ok(n) => {
                    updated.added += n;
                    if !received(source) {
                        updated.unrelated.insert(author);
                    }
                }
                Err(_) => {
                    updated.unavailable.insert(author);
                }
            }
        }
        if updated.unavailable.is_empty() {
            self.position = Some((
                d.discovery,
                d.topic,
                next.context("missing Directory cursor")?,
            ));
        }
        Ok(updated)
    }
}
