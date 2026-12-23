//! Comparison fixture. Only the host sees the wallet and circuits. The two
//! IDS writes use real restricted routes. The instruction sink is local.
use super::SCHEMA;
use crate::{
    World,
    resource_operators::{FIRST, IdsEvidence, Operators, SECOND},
};
use anyhow::{Context, Result, ensure};
use cucumber::{given, then, when};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, fs};
use trust_network::{
    Address, Connect, Credential, Id, Signed, Signer, Statement, Wallet,
    authorization::CircuitLimit,
    resources::{Collection, Content, Exact, Item, Record, Target, private},
};

// The host never receives a collection key under the opaque grant.
enum Grant {
    Text([u8; 32]),
    Opaque,
    Instructions,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Proposal {
    Revise(String),
    Sealed(Vec<u8>),
    Command(Vec<u8>),
    Retry,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ContextPin {
    instance: Id,
    release: Address,
    network: Credential,
    provider: Credential,
    persona: Credential,
}

struct Host {
    pin: ContextPin,
    reference: Id,
    item: Item,
    expected: u64,
    grant: Grant,
    pending: Option<Signed<Record>>,
    delivered: Vec<Exact>,
}

impl Host {
    fn check(&self, current: ContextPin, reference: Id) -> Result<()> {
        ensure!(
            current == self.pin && reference == self.reference,
            "inactive edit"
        );
        Ok(())
    }

    fn deliver(&mut self, current: ContextPin, reference: Id, reply: Exact) -> Result<()> {
        self.check(current, reference)?;
        let expected = self.pending.as_ref().context("no pending edit")?;
        reply.verify(expected, self.pin.persona)?;
        self.delivered.push(reply);
        Ok(())
    }

    fn invoke(
        &mut self,
        current: ContextPin,
        reference: Id,
        input: Value,
        services: &Services<'_>,
    ) -> Result<()> {
        self.check(current, reference)?;
        let request = serde_json::from_value::<Proposal>(input)?;
        // Match the fields under guest control, even if an updated adapter
        // offers more than one operation behind the same Save button.
        let record = match (&self.grant, request) {
            (Grant::Text(key), Proposal::Revise(text)) => {
                ensure!(text.len() <= 4096, "text too long");
                Some(private::encrypt(
                    key,
                    1,
                    self.item,
                    self.expected,
                    SCHEMA,
                    text.as_bytes(),
                )?)
            }
            (Grant::Opaque, Proposal::Sealed(bytes)) => {
                let envelope = Record {
                    item: self.item,
                    schema: private::SCHEMA.into(),
                    revision: self.expected.checked_add(1).context("revision exhausted")?,
                    content: Content::Value(bytes),
                };
                private::version(&envelope)?;
                Some(envelope)
            }
            (Grant::Instructions, Proposal::Command(bytes)) => {
                services.commands.borrow_mut().push(bytes);
                return Ok(());
            }
            (Grant::Text(_) | Grant::Opaque, Proposal::Retry) if self.pending.is_some() => None,
            _ => anyhow::bail!("operation not approved"),
        };
        let signer = &services.signer;
        ensure!(
            signer.credential() == current.persona
                && current.persona.id == self.item.collection.subject
                && services.network.issuer == current.network,
            "wrong authority"
        );
        ensure!(
            record.is_none() || self.pending.is_none(),
            "edit already prepared"
        );
        let target = Target::Item(self.item);
        let limit = CircuitLimit {
            capabilities: vec![(target.submit(), target.scope()?)],
        };
        let mut route =
            services
                .network
                .open_limited_target(signer, target, Some(current.provider), &limit)?;
        if let Some(record) = record {
            self.pending = Some(signer.sign(record)?);
        }
        let signed = self.pending.clone().context("missing edit")?;
        let revision = route.revision();
        let reply = route.client().submit(revision, signed)?;
        self.deliver(current, reference, reply)
    }
}

// Observe signing requests separately from the network and IDS processes.
#[derive(Clone, Copy)]
struct Counted<'a> {
    wallet: &'a Wallet,
    calls: &'a RefCell<Vec<&'static str>>,
}

impl Signer for Counted<'_> {
    fn credential(&self) -> Credential {
        self.wallet.credential()
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        self.calls.borrow_mut().push(T::SCHEMA);
        self.wallet.sign(body)
    }
}

#[derive(Clone, Copy)]
struct Services<'a> {
    network: &'a trust_network::Authority,
    signer: Counted<'a>,
    commands: &'a RefCell<Vec<Vec<u8>>>,
}

pub(crate) struct Trial {
    editor: Host,
    foreign: Host,
    foreign_reply: Exact,
    key: [u8; 32],
    guest_bytes: Vec<u8>,
    signatures: RefCell<Vec<&'static str>>,
    commands: RefCell<Vec<Vec<u8>>>,
    traffic: usize,
}

fn provision(ops: &Operators, name: &str, key: [u8; 32]) -> Result<(Host, Exact)> {
    let collection = Collection::named(ops.mira.id(), name);
    ops.define(&ops.mira, collection, vec![private::SCHEMA.into()], FIRST)?;
    let item = collection.item(Address::of(b"Friday"));
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let revision = route.revision();
    let mut put = |expected| {
        let initial = private::encrypt(&key, 1, item, expected, SCHEMA, b"Original")?;
        route.client().submit(revision, ops.mira.sign(initial)?)
    };
    let first = put(0)?;
    // Match even the eventual reply's revision, issuer, schema and item key.
    let pin = if name == "medical" { put(1)? } else { first };
    let host = Host {
        pin: ContextPin {
            instance: Id::new()?,
            release: Address::of(b"checked-editor/1"),
            network: ops.authority.issuer,
            provider: ops.locator(FIRST).ids,
            persona: ops.mira.credential(),
        },
        reference: Id::new()?,
        item,
        expected: pin.revision,
        grant: Grant::Text(key),
        pending: None,
        delivered: vec![],
    };
    Ok((host, pin))
}

const EDIT: &str = "Meet at the orchard";
const OTHER_SCHEMA: &str = "private/other/1";

#[given("Mira's notes and medical collections share a provider and a private outer schema")]
fn setup(w: &mut World) -> Result<()> {
    let mut ops = Operators::new(&w.temp.0)?;
    let key = crypto::random()?;
    let (editor, _) = provision(&ops, "notes", key)?;
    let (foreign, foreign_reply) = provision(&ops, "medical", crypto::random()?)?;
    let sealed = private::encrypt(
        &key,
        1,
        editor.item,
        editor.expected,
        OTHER_SCHEMA,
        EDIT.as_bytes(),
    )?;
    let Content::Value(guest_bytes) = sealed.content else {
        unreachable!()
    };
    ops.enable_evidence()?;
    w.edits = Some(Box::new(Trial {
        editor,
        foreign,
        foreign_reply,
        key,
        guest_bytes,
        signatures: RefCell::default(),
        commands: RefCell::default(),
        traffic: fs::read(ops.root.join("traffic"))?.len(),
    }));
    w.operators = Some(ops);
    Ok(())
}

fn run(
    w: &mut World,
    exercise: impl FnOnce(&mut Host, &Host, &[u8], &Services<'_>) -> Result<()>,
) -> Result<()> {
    let trial = w.edits.as_mut().unwrap();
    let ops = w.operators.as_ref().unwrap();
    let services = Services {
        network: &ops.authority,
        signer: Counted {
            wallet: &ops.mira,
            calls: &trial.signatures,
        },
        commands: &trial.commands,
    };
    exercise(
        &mut trial.editor,
        &trial.foreign,
        &trial.guest_bytes,
        &services,
    )
}

#[when(regex = "^the host permits a (host-sealed|guest-sealed) edit of Friday in notes$")]
fn edit(w: &mut World, mode: String) -> Result<()> {
    run(w, |host, _, bytes, services| {
        let input = if mode == "host-sealed" {
            json!({"Revise": EDIT})
        } else {
            host.grant = Grant::Opaque;
            json!({"Sealed": bytes})
        };
        host.invoke(host.pin, host.reference, input, services)
    })
}

#[then("the provider sees one limited submission and no other editor calls")]
fn observed(w: &mut World) -> Result<()> {
    let trial = w.edits.as_ref().unwrap();
    let ops = w.operators.as_ref().unwrap();
    assert_eq!(
        *trial.signatures.borrow(),
        [Connect::SCHEMA, Connect::SCHEMA, Record::SCHEMA]
    );
    assert!(trial.commands.borrow().is_empty());
    assert_eq!(trial.editor.delivered.len(), 1);
    let log = fs::read_to_string(ops.root.join("traffic"))?;
    let traffic = &log[trial.traffic..];
    // One client-side lookup and the IDS's own fresh placement check.
    assert_eq!(traffic.matches("directory_calls private 1\n").count(), 2);
    assert_eq!(traffic.matches("directory_calls public 1\n").count(), 0);
    assert_eq!(
        ops.evidence()?,
        [IdsEvidence {
            caller: ops.mira.id(),
            limited: true,
            operation: "Submit".into(),
            collection: trial.editor.item.collection.collection,
            ok: true,
        }]
    );
    Ok(())
}

#[then("a foreign reference, replacement record and helper lookup stop at the host")]
fn confused(w: &mut World) -> Result<()> {
    let other_provider = w.operators.as_ref().unwrap().locator(SECOND).ids;
    run(w, |host, foreign, bytes, services| {
        let valid = match host.grant {
            Grant::Text(_) => json!({"Revise": EDIT}),
            _ => json!({"Sealed": bytes}),
        };
        for (pin, reference) in [
            (host.pin, foreign.reference),
            (foreign.pin, host.reference),
            (
                ContextPin {
                    provider: other_provider,
                    ..host.pin
                },
                host.reference,
            ),
            (
                ContextPin {
                    release: Address::of(b"changed release"),
                    ..host.pin
                },
                host.reference,
            ),
        ] {
            let error = host
                .invoke(pin, reference, valid.clone(), services)
                .unwrap_err();
            assert_eq!(error.to_string(), "inactive edit");
        }
        let mut replacement = host.pending.as_ref().unwrap().body.clone();
        replacement.item = foreign.item;
        for input in [
            json!({"Replace": replacement}),
            json!({"Lookup": foreign.item.collection}),
            json!({"Revise": EDIT, "item": foreign.item}),
        ] {
            let error = host
                .invoke(host.pin, host.reference, input, services)
                .unwrap_err();
            assert!(error.is::<serde_json::Error>());
        }
        Ok(())
    })?;
    observed(w)
}

#[then(
    "changing the adapter, delegating an instruction or retrying as Jo cannot use that permission"
)]
fn denied(w: &mut World) -> Result<()> {
    let jo = w.operators.as_ref().unwrap().jo.credential();
    run(w, |host, _, bytes, services| {
        let command = json!({"Command": bytes});
        let other = match host.grant {
            Grant::Text(_) => json!({"Sealed": bytes}),
            _ => json!({"Revise": EDIT}),
        };
        for input in [other, command.clone()] {
            let error = host
                .invoke(host.pin, host.reference, input, services)
                .unwrap_err();
            assert_eq!(error.to_string(), "operation not approved");
        }
        let switched = ContextPin {
            persona: jo,
            ..host.pin
        };
        let retry = host
            .invoke(switched, host.reference, json!("Retry"), services)
            .unwrap_err();
        assert_eq!(retry.to_string(), "inactive edit");
        // Control. The same bytes are accepted only by a separately approved
        // instruction sink. This does not exercise another remote endpoint.
        let commands = RefCell::default();
        let control = Services {
            commands: &commands,
            ..*services
        };
        let mut unrestricted = Host {
            grant: Grant::Instructions,
            pin: ContextPin {
                instance: Id::new()?,
                ..host.pin
            },
            reference: Id::new()?,
            pending: None,
            delivered: vec![],
            ..*host
        };
        unrestricted.invoke(unrestricted.pin, unrestricted.reference, command, &control)?;
        assert_eq!(&*commands.borrow(), &[bytes]);
        Ok(())
    })?;
    observed(w)
}

#[then("the other collection's valid reply never reaches the guest")]
fn wrong_reply(w: &mut World) -> Result<()> {
    let trial = w.edits.as_mut().unwrap();
    let host = &mut trial.editor;
    let reply = trial.foreign_reply.clone();
    assert_eq!(reply.item.key, host.item.key);
    assert_eq!(reply.revision, host.delivered[0].revision);
    assert_ne!(reply.item.collection, host.item.collection);
    assert!(host.deliver(host.pin, host.reference, reply).is_err());
    observed(w)
}

#[then("only the selected letter has the proposed new private value")]
fn verify(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let trial = w.edits.as_ref().unwrap();
    for (item, pin) in [
        (trial.editor.item, &trial.editor.delivered[0]),
        (trial.foreign.item, &trial.foreign_reply),
    ] {
        let mut owner = ops.authority.open_item_read(&ops.mira, item)?;
        let record = owner.client().read(item, private::SCHEMA)?.record;
        pin.verify(&record, ops.mira.credential())?;
        if item == trial.editor.item {
            let schema = match trial.editor.grant {
                Grant::Text(_) => SCHEMA,
                _ => {
                    assert_eq!(
                        record.body.content,
                        Content::Value(trial.guest_bytes.clone())
                    );
                    assert!(private::decrypt(&trial.key, &record.body, SCHEMA).is_err());
                    OTHER_SCHEMA
                }
            };
            assert_eq!(
                private::decrypt(&trial.key, &record.body, schema)?,
                EDIT.as_bytes()
            );
        }
    }
    Ok(())
}
