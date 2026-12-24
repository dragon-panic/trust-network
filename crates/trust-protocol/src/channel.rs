//! A stable workshop address, signed access decisions and separate author streams.
mod event;
use crate::{
    authorization::{CircuitLimit, Permission, Scope},
    resources::{Collection, Record, Stored},
};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
pub use event::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub network: Credential,
    pub id: Id,
}

impl Channel {
    pub fn address(self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&(
            Definition::SCHEMA,
            self,
        ))?))
    }

    pub fn controls(self) -> Collection {
        Collection::named(self.network.id, Definition::SCHEMA)
    }

    pub fn source(self, author: Id) -> Result<Collection> {
        Ok(Collection {
            subject: author,
            collection: Id::for_obligation(Address::of(&serde_json::to_vec(&(EVENT, self))?)),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: Id,
    pub provider: Credential,
    /// Permit bounded paths through this operator's local roster journals.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Audience {
    pub identities: Vec<Id>,
    pub groups: Vec<Group>,
}

impl Audience {
    fn valid(&self) -> bool {
        self.identities.len() <= 128
            && self.groups.len() <= crate::group::MAX_GROUPS
            && self
                .identities
                .iter()
                .enumerate()
                .all(|(i, id)| !self.identities[..i].contains(id))
            && self
                .groups
                .iter()
                .enumerate()
                .all(|(i, g)| self.groups[..i].iter().all(|other| other.id != g.id))
    }

    pub fn allows(&self, actor: Id, check: impl Fn(Group, Id) -> Result<bool>) -> bool {
        self.identities.contains(&actor)
            || self
                .groups
                .iter()
                .any(|g| check(*g, actor).unwrap_or(false))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Active,
    Rotating,
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum History {
    IncludeEarlier,
    FromAdmission,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    AuthorStreams,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub channel: Channel,
    pub provider: Credential,
    pub revision: u64,
    pub actor: Id,
    pub title: String,
    pub administrator: Id,
    pub moderators: Vec<Id>,
    pub readers: Audience,
    pub writers: Audience,
    pub observers: Audience,
    pub discovery: Credential,
    pub history: History,
    pub order: Order,
    pub retention_days: u32,
    pub key: Address,
    pub topic: Address,
    pub status: Status,
    pub hidden: Vec<Pin>,
}

impl Statement for Definition {
    const SCHEMA: &'static str = "tn/channel/1";
}

impl Definition {
    /// The workshop signer and the assigned IDS both check the complete diff.
    pub fn validate(&self, previous: Option<&Self>) -> Result<()> {
        ensure!(
            self.title.starts_with('#')
                && self.title.len() > 1
                && self.title.len() <= 128
                && !self.title.chars().any(char::is_control)
                && self.retention_days > 0
                && self.moderators.len() <= 32
                && self.hidden.len() <= 256
                && self.readers.valid()
                && self.writers.valid()
                && self.observers.valid(),
            "invalid channel terms"
        );
        ensure!(
            self.readers
                .groups
                .iter()
                .all(|g| !g.nested || g.provider == self.provider)
                && self
                    .writers
                    .groups
                    .iter()
                    .chain(&self.observers.groups)
                    .all(|g| !g.nested),
            "nested groups require local channel readers"
        );
        if self.history == History::FromAdmission {
            ensure!(
                self.readers.groups.is_empty(),
                "continuous access requires individual admissions"
            );
        }
        let Some(old) = previous else {
            ensure!(
                self.actor == self.channel.network.id
                    && self.revision == 1
                    && self.status == Status::Active,
                "workshop creation required"
            );
            return Ok(());
        };
        ensure!(
            old.channel == self.channel
                && old.provider == self.provider
                && old.revision.checked_add(1) == Some(self.revision)
                && old.status != Status::Retired,
            "channel revision conflict"
        );
        ensure!(self.history == old.history, "history terms are fixed");
        if self.history == History::FromAdmission && self.readers != old.readers {
            ensure!(
                self.key != old.key,
                "rotate the content key on admission changes"
            );
        }
        if self.actor == self.channel.network.id {
            return Ok(());
        }
        if self.actor == old.administrator {
            ensure!(
                self.administrator == old.administrator,
                "workshop appoints administrator"
            );
            return Ok(());
        }
        ensure!(
            old.moderators.contains(&self.actor),
            "channel authority required"
        );
        let mut allowed = old.clone();
        allowed.revision = self.revision;
        allowed.actor = self.actor;
        allowed.title.clone_from(&self.title);
        allowed.hidden.clone_from(&self.hidden);
        ensure!(*self == allowed, "moderation cannot change channel policy");
        Ok(())
    }

    pub fn approve(self, signer: &Wallet, previous: Option<&Signed<Self>>) -> Result<Signed<Self>> {
        ensure!(
            signer.credential() == self.channel.network,
            "workshop signer required"
        );
        if let Some(old) = previous {
            old.verify(signer.credential())?;
        }
        self.validate(previous.map(|s| &s.body))?;
        signer.sign(self)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Secrets {
    pub key: [u8; 32],
    pub topic: Address,
}

impl Secrets {
    pub fn fresh() -> Result<Self> {
        Ok(Self {
            key: crypto::random()?,
            topic: Address::from_bytes(crypto::random()?),
        })
    }
    pub fn bind(&self, definition: &mut Definition) {
        definition.key = Address::of(&self.key);
        definition.topic = Address::of(self.topic.as_bytes());
    }
    pub fn check(&self, definition: &Definition) -> Result<()> {
        ensure!(
            definition.key == Address::of(&self.key)
                && definition.topic == Address::of(self.topic.as_bytes()),
            "wrong channel secrets"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Use {
    Read,
    Follow,
    Post,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    Revise {
        definition: Box<Signed<Definition>>,
        secrets: Option<Secrets>,
    },
    Open {
        key: Option<Address>,
    },
    Observe,
    Check {
        actor: Id,
        author: Id,
        purpose: Use,
    },
    Store {
        record: Box<Signed<Record>>,
        offset: u64,
        bytes: Vec<u8>,
    },
    Append(Box<Signed<Record>>),
    Page {
        author: Id,
        after: Option<Pin>,
    },
    Part {
        event: Pin,
        offset: u64,
    },
    Follow {
        author: Id,
        after: Option<Pin>,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub channel: Channel,
    pub action: Action,
}

impl Request {
    pub fn source(&self) -> Option<(Id, Use)> {
        match &self.action {
            Action::Store { record, .. } | Action::Append(record) => {
                Some((record.issuer.id, Use::Post))
            }
            Action::Page { author, .. } => Some((*author, Use::Read)),
            Action::Part { event, .. } => Some((event.author, Use::Read)),
            Action::Follow { author, .. } => Some((*author, Use::Follow)),
            _ => None,
        }
    }

    pub fn collection(&self) -> Result<Collection> {
        match self.source() {
            Some((author, _)) => self.channel.source(author),
            None => Ok(self.channel.controls()),
        }
    }

    pub fn permission(&self) -> Permission {
        use Permission::*;
        match self.action {
            Action::Revise { .. } => Command("ReviseChannel".into()),
            Action::Open { .. } => Query("OpenChannel".into()),
            Action::Observe => Query("ObserveChannel".into()),
            Action::Check { .. } => Query("CheckChannel".into()),
            Action::Store { .. } => Command("StoreAttachment".into()),
            Action::Append(_) => Command("Contribute".into()),
            Action::Page { .. } => Query("ReadChannel".into()),
            Action::Part { .. } => Query("ReadAttachment".into()),
            Action::Follow { .. } => Subscribe("SourceChanged".into()),
        }
    }

    pub fn scope(&self) -> Result<Scope> {
        if self.source().is_some() {
            self.collection()?.scope()
        } else {
            Ok(Scope::Reference("Channel".into(), self.channel.address()?))
        }
    }

    pub fn limit(&self) -> Result<CircuitLimit> {
        Ok(CircuitLimit {
            capabilities: vec![(self.permission(), self.scope()?)],
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Reply {
    Revised(Address),
    Opened {
        definition: Box<Signed<Definition>>,
        key: [u8; 32],
    },
    Topic {
        definition: Box<Signed<Definition>>,
        topic: Address,
    },
    Checked(Box<Signed<Definition>>),
    Staged,
    Accepted(Box<Stored>),
    Page(Vec<Stored>),
    Part {
        payload: crate::resources::Payload,
        offset: u64,
        bytes: Vec<u8>,
    },
    Changed(Option<Pin>),
}
