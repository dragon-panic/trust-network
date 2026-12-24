//! A console-approved setup is retried from its original keys and roster.
//! The participant receives the signed definition, never the group wallet.
use super::{Enrollment, Network, Pins, Wallet, directory_host};
use anyhow::{Result, ensure};
use client::local_operator::Workshop;
use crypto::{Address, Id};
use protocol::{
    authorization::Permission,
    channel::{
        Action, Audience, Channel, Definition, Group, History, Order, Request, Secrets, Status,
    },
    directory::topic::{Access, Topic},
    group,
    resolution::Registration,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs::File};

pub(super) fn create(
    console: &mut File,
    pins: &Pins,
    lab: &Network,
    admin: &Wallet,
    proposal: Workshop,
) -> Result<Value> {
    let network = admin.credential();
    let provider = pins.ids;
    let members = &proposal.members;
    ensure!(
        members.len() <= 32
            && members.contains(&proposal.administrator)
            && members.iter().collect::<BTreeSet<_>>().len() == members.len()
            && proposal.title.len() <= 128
            && proposal.title.starts_with('#')
            && !proposal.title.chars().any(char::is_control)
            && proposal.retention_days > 0,
        "invalid workshop setup"
    );
    let dir = lab.directory()?;
    for &member in members {
        dir.credential(member)?;
    }
    let discovery = dir.credential(proposal.directory)?;
    pins.network
        .locate(discovery.id, protocol::profiles::DIRECTORY)?;
    eprintln!(
        "Network {}. Create {:?} with instructor {} and direct members {:?}. Every member can read back issues, post, observe activity and look up all sources. Retention term {} days. IDS {} can read the keys. Directory {} sees publisher identities and timing. Approve these assignments, group and topic rights?",
        network.id,
        proposal.title,
        proposal.administrator,
        members,
        proposal.retention_days,
        provider.id,
        discovery.id
    );
    super::approve(console)?;
    let root = lab.path.join("workshops");
    crate::setup::create(&root)?;
    let path = root.join(proposal.operation.to_string());
    crate::setup::create(&path)?;
    store::save(&path.join("proposal"), &proposal)?;
    let receipt = path.join("receipt");
    if receipt.try_exists()? {
        return store::load(&receipt);
    }
    let signer = crate::setup::key(&path, "class")?;
    let group = signer.id();
    let state = path.join("channel");
    if !state.try_exists()? {
        store::save(
            &state,
            &(
                Channel {
                    network,
                    id: Id::new()?,
                },
                Secrets::fresh()?,
            ),
        )?;
    }
    let (channel, secrets): (Channel, Secrets) = store::load(&state)?;
    ensure!(channel.network == network, "wrong setup network");
    let audience = Audience {
        identities: vec![],
        groups: vec![Group {
            id: group,
            provider,
            nested: false,
        }],
    };
    let mut definition = Definition {
        channel,
        provider,
        revision: 1,
        actor: network.id,
        title: proposal.title,
        administrator: proposal.administrator,
        moderators: vec![],
        readers: audience.clone(),
        writers: audience.clone(),
        observers: audience,
        discovery,
        history: History::IncludeEarlier,
        order: Order::AuthorStreams,
        retention_days: proposal.retention_days,
        key: Address::of(&[]),
        topic: Address::of(&[]),
        status: Status::Active,
        hidden: vec![],
    };
    secrets.bind(&mut definition);
    let definition = definition.approve(admin, None)?;
    let proof = signer.sign(Registration {
        network: network.id,
        recovery: network,
    })?;
    let participants = if dir.registered(&proof)? {
        vec![]
    } else {
        vec![proof]
    };
    let permissions = [group, network.id]
        .into_iter()
        .flat_map(|actor| [(actor, network.id), (actor, provider.id)])
        .chain([(network.id, discovery.id)])
        .chain(members.iter().map(|&m| (m, discovery.id)))
        .collect();
    directory_host::enroll(
        &lab.path,
        Enrollment {
            participants,
            identity: None,
            permissions,
        },
    )?;
    let assign = |c: protocol::resources::Collection, readers: &[Id]| -> Result<()> {
        dir.assign(admin, c.subject, c.collection, 0, pins.locator()?)?;
        ensure!(
            dir.placement(c.subject, c.collection)?.locator == pins.locator()?,
            "assignment moved"
        );
        for reader in readers {
            let id = Id::for_obligation(Address::of(&serde_json::to_vec(&(
                "workshop/lookup/1",
                channel,
                c,
                reader,
            ))?));
            dir.permit_lookup(admin, id, c, *reader, true)?;
        }
        Ok(())
    };
    assign(group::collection(group), &[])?;
    assign(channel.controls(), members)?;
    let grant = group::Action::SetAccess {
        actor: provider.id,
        rights: vec![Permission::Query("CheckMember".into())],
    };
    for (index, action) in std::iter::once(grant)
        .chain(members.iter().copied().map(group::Action::Admit))
        .enumerate()
    {
        let change = signer.sign(group::Change {
            network,
            provider,
            group,
            actor: group,
            revision: index as u64 + 1,
            action,
        })?;
        pins.network
            .group(&signer, provider, &group::Request::Apply(Box::new(change)))?;
    }
    let topic = Topic {
        network,
        owner: network.id,
        name: secrets.topic,
    };
    let mut directory = pins.network.directory(admin, discovery)?;
    for &actor in members {
        assign(channel.source(actor)?, members)?;
        directory.set_topic_access(&admin.sign(Access {
            topic,
            provider: discovery,
            actor,
            revision: 1,
            announce: true,
            observe: true,
            through: u64::MAX,
        })?)?;
    }
    pins.network.channel_request(
        admin,
        Some(provider),
        &Request {
            channel,
            action: Action::Revise {
                definition: Box::new(definition.clone()),
                secrets: Some(secrets.clone()),
            },
        },
    )?;
    let current = Managed {
        terms: definition.clone(),
        secrets,
        members: members.clone(),
        group_revision: members.len() as u64 + 1,
    };
    store::save(&path.join("revision-1"), &current)?;
    store::save(
        &root.join(format!("index-{}", channel.id)),
        &proposal.operation,
    )?;
    store::save(&receipt, &definition)?;
    Ok(json!(definition))
}

use client::local_operator::{Manage, Stewardship};
use crypto::Signed;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Managed {
    terms: Signed<Definition>,
    secrets: Secrets,
    members: Vec<Id>,
    group_revision: u64,
}

impl Managed {
    fn advance(
        &mut self,
        admin: &Wallet,
        status: Status,
        edit: impl FnOnce(&mut Definition),
    ) -> Result<()> {
        let mut d = self.terms.body.clone();
        d.actor = admin.id();
        d.revision += 1;
        d.status = status;
        edit(&mut d);
        self.secrets.bind(&mut d);
        self.terms = d.approve(admin, Some(&self.terms))?;
        Ok(())
    }

    fn submit(&self, pins: &Pins, admin: &Wallet) -> Result<()> {
        pins.network.channel_request(
            admin,
            Some(pins.ids),
            &Request {
                channel: self.terms.body.channel,
                action: Action::Revise {
                    definition: Box::new(self.terms.clone()),
                    secrets: Some(self.secrets.clone()),
                },
            },
        )?;
        Ok(())
    }

    fn topic_access(&self, pins: &Pins, admin: &Wallet, enable: bool) -> Result<()> {
        let provider = self.terms.body.discovery;
        let mut directory = pins.network.directory(admin, provider)?;
        let topic = Topic {
            network: admin.credential(),
            owner: admin.id(),
            name: self.secrets.topic,
        };
        for &actor in &self.members {
            directory.set_topic_access(&admin.sign(Access {
                topic,
                provider,
                actor,
                revision: if enable { 1 } else { 2 },
                observe: enable,
                announce: enable,
                through: if enable { u64::MAX } else { 0 },
            })?)?;
        }
        Ok(())
    }
}

/// This operator owns the class signer and the workshop signer. A revision
/// managed through a different signer workflow cannot silently be overwritten.
pub(super) fn manage(
    console: &mut File,
    pins: &Pins,
    lab: &Network,
    admin: &Wallet,
    proposal: Manage,
) -> Result<Value> {
    use Stewardship::*;
    let Manage {
        channel,
        expected,
        ref action,
    } = proposal;
    ensure!(
        channel.network == admin.credential() && (1..u64::MAX - 1).contains(&expected),
        "invalid workshop revision"
    );
    let root = lab.path.join("workshops");
    let operation: Id = store::load(&root.join(format!("index-{}", channel.id)))?;
    let path = root.join(operation.to_string());
    let revision = |n| path.join(format!("revision-{n}"));
    let mut state: Managed = store::load(&revision(expected))?;
    state.terms.verify(admin.credential())?;
    let d = &state.terms.body;
    state.secrets.check(d)?;
    ensure!(
        d.channel == channel && d.revision == expected && d.status == Status::Active,
        "wrong workshop decision"
    );
    let intent = path.join(format!("change-{expected}"));
    if intent.try_exists()? {
        ensure!(
            store::load::<Manage>(&intent)? == proposal,
            "conflicting workshop decision"
        );
    }
    match action {
        Remove(id) => ensure!(
            state.members.contains(id) && *id != d.administrator,
            "appoint a remaining instructor before removing a class member"
        ),
        Rotate { content, topic } => ensure!(*content || *topic, "choose a secret to rotate"),
        Appoint(id) => ensure!(
            state.members.contains(id) && d.administrator != *id,
            "choose another current member"
        ),
        Hide(pin) => ensure!(
            !d.hidden.contains(pin) && d.hidden.len() < 256,
            "already hidden or moderation list full"
        ),
        Reveal(pin) => ensure!(d.hidden.contains(pin), "not hidden"),
        Retire => {}
    }
    eprintln!(
        "Workshop {} channel {:?} {} at revision {}. Approve {:?} as the network authority? Removal freezes access and replaces both secrets. Retirement is final.",
        admin.id(),
        d.title,
        channel.id,
        expected,
        action
    );
    super::approve(console)?;
    let result = path.join(format!("result-{expected}"));
    if result.try_exists()? {
        return store::load(&result);
    }
    store::save(&intent, &proposal)?;
    match *action {
        Remove(_) | Rotate { .. } => {
            let (content, topic) = match action {
                Rotate { content, topic } => (*content, *topic),
                _ => (true, true),
            };
            let next: Secrets = store::prepared(&path.join(format!("keys-{expected}")), || {
                let mut next = Secrets::fresh()?;
                if !content {
                    next.key = state.secrets.key;
                }
                if !topic {
                    next.topic = state.secrets.topic;
                }
                Ok(next)
            })?;
            state.advance(admin, Status::Rotating, |_| {})?;
            state.submit(pins, admin)?;
            if topic {
                state.topic_access(pins, admin, false)?;
            }
            if let Remove(id) = *action {
                let signer: Wallet = store::load(&path.join("class/wallet.json"))?;
                ensure!(
                    state.terms.body.readers.groups[0].id == signer.id(),
                    "wrong group signer"
                );
                state.group_revision += 1;
                let change = signer.sign(group::Change {
                    network: channel.network,
                    provider: pins.ids,
                    group: signer.id(),
                    actor: signer.id(),
                    revision: state.group_revision,
                    action: group::Action::Remove(id),
                })?;
                pins.network
                    .group(&signer, pins.ids, &group::Request::Apply(Box::new(change)))?;
                state.members.retain(|&m| m != id);
            }
            state.secrets = next;
            if topic {
                state.topic_access(pins, admin, true)?;
            }
            state.advance(admin, Status::Active, |_| {})?;
        }
        Appoint(id) => state.advance(admin, Status::Active, |d| d.administrator = id)?,
        Hide(pin) => state.advance(admin, Status::Active, |d| d.hidden.push(pin))?,
        Reveal(pin) => state.advance(admin, Status::Active, |d| d.hidden.retain(|p| *p != pin))?,
        Retire => state.advance(admin, Status::Retired, |_| {})?,
    }
    state.submit(pins, admin)?;
    if matches!(action, Retire) {
        state.topic_access(pins, admin, false)?;
    }
    store::save(&revision(state.terms.body.revision), &state)?;
    store::save(&result, &state.terms)?;
    Ok(json!(state.terms))
}
