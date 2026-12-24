//! Private reading state shared by the feed and chat views. No automatic
//! attachment fetches. Each provider has its own verified cursor.
mod notices;
pub mod screening;
use crate::{
    Authority, Credential, Id, Result, Signed, Signer,
    channel::{Action, Channel, Definition, Event, Kind, Pending, Pin, Reply, Request},
    resources::{FRAME_BYTES, MAX_PAGE, Stored},
};
use anyhow::{Context, ensure};
pub use notices::{Discovery, Updates};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    pub channel: Channel,
    pub reader: Id,
    pub author: Id,
    entries: Vec<Stored>,
    pub read: u64,
    pub gap: bool,
}

impl Source {
    pub fn new(channel: Channel, reader: Id, author: Id) -> Self {
        Self {
            channel,
            reader,
            author,
            entries: vec![],
            read: 0,
            gap: true,
        }
    }

    pub fn entries(&self) -> &[Stored] {
        &self.entries
    }

    pub fn cursor(&self) -> Result<Option<Pin>> {
        self.entries
            .last()
            .map(|s| Event::pin(&s.record))
            .transpose()
    }

    pub fn mark_read(&mut self, through: u64) -> Result<()> {
        ensure!(
            through <= self.entries.len() as u64,
            "unverified reading position"
        );
        self.read = self.read.max(through);
        Ok(())
    }

    /// A failed exchange preserves every earlier verified page. Retry an
    /// expired cursor from a fresh snapshot and compare the known prefix.
    pub fn refresh(&mut self, authority: &Authority, actor: &impl Signer) -> Result<usize> {
        ensure!(
            actor.id() == self.reader && authority.issuer == self.channel.network,
            "wrong channel reader"
        );
        self.gap = true;
        let before = self.entries.len();
        let mut position = before;
        let mut recovering = false;
        loop {
            let after = position
                .checked_sub(1)
                .map(|p| Event::pin(&self.entries[p].record))
                .transpose()?;
            let result = authority.channel_request(
                actor,
                None,
                &Request {
                    channel: self.channel,
                    action: Action::Page {
                        author: self.author,
                        after,
                    },
                },
            );
            let page = match result {
                Ok(Reply::Page(page)) => page,
                Err(e)
                    if !recovering
                        && after.is_some()
                        && e.is::<crate::Refusal>()
                        && e.to_string() == "missing channel event" =>
                {
                    recovering = true;
                    position = 0;
                    continue;
                }
                Err(e) => return Err(e),
                _ => anyhow::bail!("missing channel page"),
            };
            for (index, stored) in page.iter().enumerate() {
                let expected = position + index;
                let event = Event::decode(&stored.record)?;
                ensure!(
                    event.header.sequence == expected as u64 + 1
                        && expected < crate::resources::transfer::MAX_REVISIONS,
                    "channel sequence gap"
                );
                ensure!(
                    self.entries
                        .get(expected)
                        .is_none_or(|saved| saved == stored),
                    "conflicting channel history"
                );
            }
            let count = page.len();
            self.entries
                .extend(page.into_iter().skip(self.entries.len() - position));
            position += count;
            if count < MAX_PAGE {
                ensure!(position == self.entries.len(), "incomplete channel history");
                self.gap = false;
                return Ok(position - before);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
    Withdrawn(Pin),
}

#[derive(Debug)]
pub struct Entry {
    pub pin: Pin,
    pub event: Event,
    pub visibility: Visibility,
    pub missing_parent: bool,
}

/// Merge ready source heads in sequence and stable pin order. A reply waits
/// for a known parent. If every head waits, break just one reply edge using
/// the same ordering. No recursive traversal of untrusted links.
pub fn merge(
    terms: &Signed<Definition>,
    sources: &[Source],
    moderated: bool,
) -> Result<Vec<Entry>> {
    let d = &terms.body;
    terms.verify(d.channel.network)?;
    ensure!(sources.len() <= 128, "too many channel sources");
    let mut pins = BTreeSet::new();
    let mut removed = BTreeMap::new();
    let mut streams = BTreeMap::new();
    for source in sources {
        ensure!(
            source.channel == d.channel
                && source.reader == sources[0].reader
                && !streams.contains_key(&source.author),
            "unrelated or duplicate source"
        );
        let mut entries = Vec::new();
        for stored in &source.entries {
            let event = Event::decode(&stored.record)?;
            stored.verify(
                d.channel.network,
                stored.receipt.issuer,
                event.header.item()?,
                crate::channel::EVENT,
            )?;
            let pin = Event::pin(&stored.record)?;
            ensure!(
                event.header.channel == d.channel
                    && pin.author == source.author
                    && event.header.sequence == entries.len() as u64 + 1
                    && pins.insert(pin),
                "invalid channel stream"
            );
            if let Kind::Withdraw(target) = event.header.kind {
                ensure!(
                    pins.contains(&target) && removed.insert(target, pin).is_none(),
                    "unknown withdrawal"
                );
            }
            entries.push((pin, event));
        }
        streams.insert(source.author, entries.into_iter().peekable());
    }

    let mut pending = pins.clone();
    let mut result = Vec::with_capacity(pins.len());
    while !pending.is_empty() {
        let (_,_,next) = streams.values_mut().filter_map(|s|{
            let (pin,event) = s.peek()?;
            let blocked = matches!(event.header.kind, Kind::Post{reply:Some(p),..} if pending.contains(&p));
            Some((blocked,event.header.sequence,*pin))
        }).min().context("missing source")?;
        let (pin, event) = streams
            .get_mut(&next.author)
            .and_then(Iterator::next)
            .context("empty source")?;
        let visibility = if let Some(&withdrawal) = removed.get(&pin) {
            Visibility::Withdrawn(withdrawal)
        } else if moderated && d.hidden.contains(&pin) {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        let missing_parent =
            matches!(event.header.kind, Kind::Post{reply:Some(p),..} if !pins.contains(&p));
        result.push(Entry {
            pin,
            event,
            visibility,
            missing_parent,
        });
        pending.remove(&pin);
    }
    Ok(result)
}

/// Fetch only on explicit selection. Validate the commitment and authenticated
/// payload before giving the caller any plaintext.
pub fn attachment(
    authority: &Authority,
    actor: &impl Signer,
    entry: &Entry,
    key: &[u8; 32],
) -> Result<Vec<u8>> {
    ensure!(
        entry.visibility == Visibility::Visible,
        "attachment unavailable"
    );
    let h = entry.event.header;
    let expected = h.attachment.context("no attachment")?;
    let mut data = Vec::new();
    for offset in (0..expected.length).step_by(FRAME_BYTES) {
        let query = Request {
            channel: h.channel,
            action: Action::Part {
                event: entry.pin,
                offset,
            },
        };
        let Reply::Part { payload, bytes, .. } = authority.channel_request(actor, None, &query)?
        else {
            anyhow::bail!("missing attachment")
        };
        ensure!(payload == expected, "wrong attachment");
        data.extend(bytes);
    }
    entry.event.attachment(key, &data)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Delivery {
    pub pending: Pending,
    pub provider: Credential,
    pub accepted: Option<Box<Stored>>,
    pub announced: bool,
}

impl Delivery {
    /// Commit the exact operation before dispatch. The host stores this in
    /// the selected persona's private space. A lost reply repeats the same
    /// signed event and can never allocate a second sequence number.
    pub fn send(
        &mut self,
        authority: &Authority,
        author: &impl Signer,
        mut persist: impl FnMut(&Self) -> Result<()>,
    ) -> Result<Pin> {
        let record = &self.pending.record;
        record.verify(author.credential())?;
        let header = Event::decode(record)?.header;
        let channel = header.channel;
        ensure!(channel.network == authority.issuer, "wrong sending network");
        let pin = Event::pin(record)?;
        if let Some(receipt) = self.accepted.as_deref() {
            ensure!(receipt.record == *record, "wrong accepted event");
            receipt.verify(
                authority.issuer,
                self.provider,
                header.item()?,
                crate::channel::EVENT,
            )?;
            return Ok(pin);
        }
        persist(self)?;
        let call = |action| {
            authority.channel_request(author, Some(self.provider), &Request { channel, action })
        };
        if let Some(data) = &self.pending.attachment {
            ensure!(
                header.attachment == Some(crate::resources::Payload::of(data)),
                "queued attachment changed"
            );
            for (index, part) in data.chunks(FRAME_BYTES).enumerate() {
                call(Action::Store {
                    record: Box::new(record.clone()),
                    offset: (index * FRAME_BYTES) as u64,
                    bytes: part.to_vec(),
                })?;
            }
        }
        let Reply::Accepted(receipt) = call(Action::Append(Box::new(record.clone())))? else {
            anyhow::bail!("no acceptance")
        };
        self.accepted = Some(receipt);
        self.pending.attachment = None;
        persist(self)?;
        Ok(pin)
    }

    /// A failure here leaves the accepted event intact. Save the signed
    /// announcement with its own revision before invoking this method.
    pub fn announce(
        &mut self,
        authority: &Authority,
        author: &impl Signer,
        announcement: &Signed<crate::directory::Record>,
        persist: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        let stored = self.accepted.as_deref().context("not yet accepted")?;
        ensure!(
            stored.record == self.pending.record && stored.record.issuer == author.credential(),
            "wrong accepted event"
        );
        let header = Event::decode(&stored.record)?.header;
        let channel = header.channel;
        stored.verify(
            authority.issuer,
            self.provider,
            header.item()?,
            crate::channel::EVENT,
        )?;
        let Reply::Topic { definition, topic } = authority.channel_request(
            author,
            None,
            &Request {
                channel,
                action: Action::Observe,
            },
        )?
        else {
            anyhow::bail!("missing announcement topic")
        };
        let topic = crate::directory::topic::Topic {
            network: authority.issuer,
            owner: authority.issuer.id,
            name: topic,
        };
        ensure!(
            topic.marker(channel.address()?, &announcement.body)?
                == Some(stored.record.reference()?),
            "unrelated change marker"
        );
        authority
            .directory(author, definition.body.discovery)?
            .announce(topic, announcement)?;
        self.announced = true;
        persist(self)
    }
}
