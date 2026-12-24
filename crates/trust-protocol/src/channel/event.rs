use super::*;
use crate::resources::{Content, Item, Payload};
use crypto::{Signer, aead};

pub const EVENT: &str = "tn/channel-event/1";
pub const MAX_ATTACHMENT: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub author: Id,
    pub operation: Id,
    pub digest: Address,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Kind {
    Post {
        work: Id,
        revision: u64,
        reply: Option<Pin>,
    },
    Withdraw(Pin),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub channel: Channel,
    pub author: Id,
    pub operation: Id,
    pub sequence: u64,
    pub terms: Address,
    pub key: Address,
    pub kind: Kind,
    pub attachment: Option<Payload>,
}

impl Header {
    pub fn item(self) -> Result<Item> {
        Ok(self
            .channel
            .source(self.author)?
            .item(Address::of(&serde_json::to_vec(&(EVENT, self.operation))?)))
    }

    fn attachment_context(self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(&(
            "tn/channel-attachment/1",
            self.channel,
            self.author,
            self.operation,
            self.kind,
        ))?)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub header: Header,
    pub ciphertext: Vec<u8>,
}

/// The sender retains these exact bytes until both acceptance and announcement
/// are confirmed. No key or plaintext belongs in the delivery queue.
#[derive(Clone, Serialize, Deserialize)]
pub struct Pending {
    pub record: Signed<Record>,
    pub attachment: Option<Vec<u8>>,
}

impl Event {
    pub fn seal(
        signer: &impl Signer,
        mut header: Header,
        key: &[u8; 32],
        text: &str,
        attachment: Option<&[u8]>,
    ) -> Result<Pending> {
        ensure!(
            signer.id() == header.author
                && header.key == Address::of(key)
                && text.len() <= 4096
                && header.attachment.is_none(),
            "wrong channel draft"
        );
        let attachment = attachment
            .map(|bytes| aead::seal(key, &header.attachment_context()?, bytes))
            .transpose()?;
        header.attachment = attachment.as_deref().map(Payload::of);
        let ciphertext = aead::seal(key, &serde_json::to_vec(&(EVENT, header))?, text.as_bytes())?;
        let event = Self { header, ciphertext };
        event.validate()?;
        let record = Record {
            item: header.item()?,
            schema: EVENT.into(),
            revision: 1,
            content: Content::Value(serde_json::to_vec(&event)?),
        };
        record.validate(signer.credential(), record.item, EVENT)?;
        Ok(Pending {
            record: signer.sign(record)?,
            attachment,
        })
    }

    fn validate(&self) -> Result<()> {
        let h = self.header;
        ensure!(
            h.sequence > 0 && (40..=4136).contains(&self.ciphertext.len()),
            "invalid channel event"
        );
        match h.kind {
            Kind::Post { revision, .. } => ensure!(
                revision > 0
                    && h.attachment
                        .is_none_or(|p| (40..=MAX_ATTACHMENT).contains(&p.length)),
                "invalid channel post"
            ),
            Kind::Withdraw(target) => ensure!(
                target.author == h.author
                    && target.operation != h.operation
                    && h.attachment.is_none(),
                "invalid channel withdrawal"
            ),
        }
        Ok(())
    }

    /// Check the record envelope separately against the owner's IRS evidence.
    pub fn decode(record: &Signed<Record>) -> Result<Self> {
        Self::inspect(record.issuer.id, &record.body)
    }

    /// Check the header and derived item before signing a private proposal.
    pub fn inspect(author: Id, record: &Record) -> Result<Self> {
        let Content::Value(value) = &record.content else {
            anyhow::bail!("expected inline event")
        };
        let event: Self = serde_json::from_slice(value)?;
        event.validate()?;
        ensure!(
            record.revision == 1
                && record.schema == EVENT
                && author == event.header.author
                && record.item == event.header.item()?,
            "wrong channel event address"
        );
        Ok(event)
    }

    pub fn pin(record: &Signed<Record>) -> Result<Pin> {
        let h = Self::decode(record)?.header;
        Ok(Pin {
            author: h.author,
            operation: h.operation,
            digest: record.reference()?,
        })
    }

    pub fn open(&self, key: &[u8; 32]) -> Result<String> {
        ensure!(self.header.key == Address::of(key), "wrong channel key");
        Ok(String::from_utf8(aead::open(
            key,
            &serde_json::to_vec(&(EVENT, self.header))?,
            &self.ciphertext,
        )?)?)
    }

    pub fn attachment(&self, key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>> {
        ensure!(
            self.header.key == Address::of(key)
                && self.header.attachment == Some(Payload::of(bytes)),
            "wrong channel attachment"
        );
        aead::open(key, &self.header.attachment_context()?, bytes)
    }
}
