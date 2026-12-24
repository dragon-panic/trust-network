//! One Collection endpoint with a direct FIFO and a signed destination whose
//! installed next hop is that same FIFO. Both paths use network admission.
use super::*;
mod editors;
use crate::resource_operators::Operators;
use client::routes::{Contact, Routes, Target};
use orders::{Completion, Inspection, OrderId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, to_value};
use service_host::{
    Network,
    directory_host::{self, Enrollment},
    endpoint::{self, pipe},
};
use std::thread::{self, JoinHandle};
use transport::endpoint::RoutedChannel;
use trust_network::{
    Authority, ConnectionMethod, Credential, Refusal,
    authorization::CircuitLimit,
    profiles::{self, COLLECTION},
    resolution::Registration,
};

#[derive(Serialize, Deserialize)]
enum Request {
    SetAccess(Id, ReadAccess),
    Grant(Box<Signed<Grant>>),
    Revoke(Signed<Revoke>),
    Publish(Signed<Edition>),
    Attach(u64, Box<Signed<Completion>>),
    Current,
    Since(u64),
}

fn serve(provider: &Network, stream: endpoint::Stream) -> Result<()> {
    let (input, output) = stream.split();
    endpoint::serve(
        provider,
        input,
        output,
        &[("collection", COLLECTION)],
        |_, signer, caller, request| {
            let publication = Collection::at(
                &provider.providers,
                provider.attachment.role("network")?,
                signer.credential(),
                provider.attachment.role("mira")?,
                provider.attachment.collection,
            )
            .with_membership(|network, group, member| {
                use trust_network::group::{Reply, Request};
                let authority = provider.authority()?;
                anyhow::ensure!(network == authority.issuer, "wrong group network");
                let roster = provider.attachment.role("roster")?;
                Ok(
                    authority.group(signer, roster, &Request::Check { group, member })?
                        == Reply::Eligible(vec![true]),
                )
            });
            Ok(match request {
                Request::SetAccess(id, mode) => {
                    to_value(publication.set_read_access(caller, id, mode)?)?
                }
                Request::Grant(grant) => to_value(publication.grant(caller, *grant)?)?,
                Request::Revoke(revoke) => to_value(publication.revoke(signer, caller, revoke)?)?,
                Request::Publish(edition) => {
                    publication.publish(caller, edition)?;
                    Value::Null
                }
                Request::Attach(revision, completion) => {
                    publication.attach(
                        caller,
                        revision,
                        provider.attachment.role("runner")?,
                        *completion,
                    )?;
                    Value::Null
                }
                Request::Current => to_value(publication.current(caller)?)?,
                Request::Since(cursor) => to_value(publication.since(caller, cursor)?)?,
            })
        },
    )
}

#[given("the collection advertises direct and routed access to the same provider")]
fn advertise(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let provider = Wallet::new()?;
    let runner = Wallet::new()?;
    store::save(&ops.root.join("runner.json"), &runner)?;
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![provider.sign(Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?],
            identity: None,
            permissions: vec![(ops.mira.id(), provider.id()), (ops.jo.id(), provider.id())],
        },
    )?;
    let home = ops.root.join("publisher");
    std::fs::create_dir(&home)?;
    store::save(&home.join("wallet.json"), &provider)?;
    store::save(
        &home.join("attachment.json"),
        &serde_json::json!({
            "profile": client::PROFILE,
            "collection": Id::new()?,
            "roles": {
                "network": ops.authority.issuer,
                "collection": provider.credential(),
                "roster": ops.locator(crate::resource_operators::SECOND).ids,
                "runner": runner.credential(),
                "mira": ops.mira.credential()
            },
            "networks": {"village": ops.authority}
        }),
    )?;
    let destination = Id::new()?;
    store::save(&ops.root.join("publisher-destination"), &destination)?;
    let methods = vec![
        ConnectionMethod::from_path(&ops.root.join("publisher-pipe"))?,
        ConnectionMethod::routed(destination),
    ];
    let record = ops
        .authority
        .service_change(&provider, COLLECTION, methods)?;
    ops.authority.register_service(&record)?;
    w.operators = Some(ops);
    Ok(())
}

fn client_for(ops: &Operators, provider: Credential, access: &str) -> Result<Authority> {
    let local = ConnectionMethod::from_path(&ops.root.join("publisher-pipe"))?;
    if access == "FIFO" {
        assert_eq!(
            ops.authority.locate(provider.id, COLLECTION)?.endpoint,
            local
        );
        return Ok(ops.authority.clone());
    }
    assert_eq!(access, "routed");
    let network = ops.authority.issuer;
    let directory = Id::new()?;
    let mut routes = Routes::new(network);
    routes.allow(
        Target {
            service: network,
            profile: profiles::IRS.into(),
            destination: directory,
        },
        Contact::Operator(ops.authority.connection_method()?),
    )?;
    let destination = store::load(&ops.root.join("publisher-destination"))?;
    routes.allow(
        Target {
            service: provider,
            profile: COLLECTION.into(),
            destination,
        },
        Contact::Operator(local),
    )?;
    let routed = client::routed(network, &ConnectionMethod::routed(directory), routes.into())?;
    assert_eq!(
        routed.locate(provider.id, COLLECTION)?.endpoint,
        ConnectionMethod::routed(destination)
    );
    Ok(routed)
}

pub(super) struct Trial {
    workers: Vec<JoinHandle<Result<()>>>,
    admin: RoutedChannel,
    editor: RoutedChannel,
    reader: RoutedChannel,
    grant: Signed<Grant>,
    second: Signed<Edition>,
}

fn denied(channel: &mut RoutedChannel, pattern: Pattern, request: Request, reason: &str) {
    let error = channel.call::<_, Value>(pattern, &request).unwrap_err();
    assert!(error.is::<Refusal>(), "{error:#}");
    assert_eq!(error.to_string(), reason);
}

const OUTSIDE: &str = "outside circuit limit";
const WITHHELD: &str = "collection permission denied";

fn inspection(ops: &Operators, first: &Edition) -> Result<Request> {
    let runner: Wallet = store::load(&ops.root.join("runner.json"))?;
    let result = runner.sign(Completion {
        order: OrderId {
            production: ops.mira.id(),
            reference: Id::new()?,
        },
        terms: Address::of(b"inspection terms"),
        input: first.root,
        output: Inspection {
            bytes: 5,
            digest: first.root,
        },
        eligible_kib: 1,
    })?;
    Ok(Request::Attach(first.revision, Box::new(result)))
}

#[when(expr = "Mira separates publishing from viewing over {word}")]
fn separate(w: &mut World, access: String) -> Result<()> {
    use Permission::{Command, Query, Subscribe};
    use Request::*;
    let ops = w.operators.as_ref().unwrap();
    let home = ops.root.join("publisher");
    let pins = Network::open(&home)?.attachment;
    let provider = pins.role("collection")?;
    let client = client_for(ops, provider, &access)?;
    let mut workers = vec![];
    let mut open = |actor: &Wallet, id: Id, permissions: &[Permission]| -> Result<RoutedChannel> {
        let limit = CircuitLimit {
            capabilities: permissions
                .iter()
                .map(|p| (p.clone(), Scope::Id("Collection".into(), id)))
                .collect(),
        };
        let path = ops.root.join("publisher-pipe");
        let mut listener = pipe::Listener::bind(&path)?;
        let lab = Network::open(&home)?;
        workers.push(thread::spawn(move || {
            let stream = listener.accept()?;
            drop(listener);
            serve(&lab, stream)
        }));
        let channel = client.limited_channel(actor, provider, COLLECTION, &limit);
        if channel.is_err() {
            // Unblock the listener if opening failed before reaching it.
            let _ = pipe::connect(&path);
        }
        channel
    };
    let id = pins.collection;
    let view = [Query(profiles::CURRENT.into())];
    let publish = [Command(profiles::PUBLISH.into())];
    let editing = [publish[0].clone(), Subscribe(profiles::PUBLISHED.into())];
    let mut admin = open(
        &ops.mira,
        id,
        &[
            Command("SetReadAccess".into()),
            Command("Grant".into()),
            Command("Revoke".into()),
        ],
    )?;
    let mut viewer = open(&ops.mira, id, &view)?;
    let mut publisher = open(&ops.mira, id, &publish)?;
    let mut attach = open(&ops.mira, id, &[Command(profiles::ATTACH.into())])?;
    let mut empty = open(&ops.mira, id, &[])?;
    let mut wrong_id = open(&ops.mira, Id::new()?, &view)?;
    let mut editor = open(&ops.jo, id, &editing)?;
    let mut reader = open(&ops.jo, id, &view)?;
    let first = ops.mira.sign(Edition {
        collection: id,
        revision: 1,
        previous: None,
        root: Address::of(b"first"),
    })?;
    let second = ops.mira.sign(Edition {
        collection: id,
        revision: 2,
        previous: Some(first.body.root),
        root: Address::of(b"second"),
    })?;
    // Both owners and admitted readers have broader rights than these sessions.
    denied(
        &mut viewer,
        Pattern::Command,
        Publish(first.clone()),
        OUTSIDE,
    );
    publisher.call::<_, ()>(Pattern::Command, &Publish(first.clone()))?;
    let result = inspection(ops, &first.body)?;
    attach.call::<_, ()>(Pattern::Command, &result)?;
    denied(&mut publisher, Pattern::Command, result, OUTSIDE);
    denied(
        &mut publisher,
        Pattern::Command,
        SetAccess(Id::new()?, ReadAccess::Granted),
        OUTSIDE,
    );
    for channel in [&mut publisher, &mut empty, &mut wrong_id, &mut editor] {
        denied(channel, Pattern::Query, Current, OUTSIDE);
    }
    for channel in [&mut viewer, &mut reader] {
        assert_eq!(
            channel.call::<_, Option<Signed<Edition>>>(Pattern::Query, &Current)?,
            Some(first.clone())
        );
        denied(channel, Pattern::Subscribe, Since(0), OUTSIDE);
    }
    let access = SetAccess(Id::new()?, ReadAccess::Granted);
    admin.call::<_, ReadAccessReceipt>(Pattern::Command, &access)?;
    denied(&mut reader, Pattern::Query, Current, WITHHELD);
    denied(&mut editor, Pattern::Subscribe, Since(0), WITHHELD);
    let grant = ops.mira.sign(trust_network::authorization::Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: match &w.authorization.editors {
            Some(group) => trust_network::authorization::Subject::MembersOf(
                group.id(),
                trust_network::authorization::Membership::Direct,
            ),
            None => ops.jo.id().into(),
        },
        service: provider.id,
        profile: COLLECTION.into(),
        scope: Scope::Id("Collection".into(), id),
        rights: if w.authorization.editors.is_some() {
            Rights::Role(ops.mira.sign(Role {
                profile: COLLECTION.into(),
                name: "Editor".into(),
                version: 1,
                permissions: editing.to_vec(),
            })?)
        } else {
            Rights::Direct(editing.to_vec())
        },
        through: u64::MAX,
    })?;
    denied(
        &mut publisher,
        Pattern::Command,
        Grant(Box::new(grant.clone())),
        OUTSIDE,
    );
    assert_eq!(
        admin.call::<_, Address>(Pattern::Command, &Grant(Box::new(grant.clone())))?,
        grant.reference()?
    );
    let revoke = ops.mira.sign(trust_network::authorization::Revoke {
        grant: grant.reference()?,
    })?;
    denied(&mut publisher, Pattern::Command, Revoke(revoke), OUTSIDE);
    editor.call::<_, ()>(Pattern::Command, &Publish(second.clone()))?;
    assert_eq!(
        editor.call::<_, Vec<Signed<Edition>>>(Pattern::Subscribe, &Since(1))?,
        std::slice::from_ref(&second)
    );
    denied(
        &mut viewer,
        Pattern::Command,
        Publish(second.clone()),
        OUTSIDE,
    );
    w.authorization.restricted = Some(Box::new(Trial {
        workers,
        admin,
        editor,
        reader,
        grant,
        second,
    }));
    Ok(())
}

#[then("Jo's new reading grant cannot widen the publishing circuit")]
fn widen(w: &mut World) -> Result<()> {
    let t = w.authorization.restricted.as_mut().unwrap();
    let ops = w.operators.as_ref().unwrap();
    let reading = ops.mira.sign(Grant {
        issuance: Id::new()?,
        subject: ops.jo.id().into(),
        rights: Rights::Direct(vec![Permission::Query(profiles::CURRENT.into())]),
        ..t.grant.body.clone()
    })?;
    t.admin
        .call::<_, Address>(Pattern::Command, &Request::Grant(Box::new(reading)))?;
    denied(&mut t.editor, Pattern::Query, Request::Current, OUTSIDE);
    assert_eq!(
        t.reader
            .call::<_, Option<Signed<Edition>>>(Pattern::Query, &Request::Current)?,
        Some(t.second.clone())
    );
    Ok(())
}

#[then("withdrawing the editor grant stops retries and polls while the reader stays connected")]
fn withdraw(w: &mut World) -> Result<()> {
    let mut t = *w.authorization.restricted.take().unwrap();
    let ops = w.operators.as_ref().unwrap();
    let grant = t.grant.reference()?;
    let request = Request::Revoke(ops.mira.sign(Revoke { grant })?);
    let provider = Network::open(&ops.root.join("publisher"))?;
    let target = provider.attachment.role("collection")?;
    let receipt = t
        .admin
        .call::<_, Signed<RevocationReceipt>>(Pattern::Command, &request)?;
    RevocationReceipt::verify(&receipt, target, COLLECTION, grant)?;
    let third = ops.mira.sign(Edition {
        collection: t.second.body.collection,
        revision: 3,
        previous: Some(t.second.body.root),
        root: Address::of(b"third"),
    })?;
    for edition in [t.second.clone(), third] {
        denied(
            &mut t.editor,
            Pattern::Command,
            Request::Publish(edition),
            WITHHELD,
        );
    }
    denied(
        &mut t.editor,
        Pattern::Subscribe,
        Request::Since(1),
        WITHHELD,
    );
    assert_eq!(
        t.reader
            .call::<_, Option<Signed<Edition>>>(Pattern::Query, &Request::Current)?,
        Some(t.second)
    );
    drop((t.admin, t.editor, t.reader));
    for worker in t.workers {
        worker.join().unwrap()?;
    }
    let path = provider
        .providers
        .join(target.id.to_string())
        .join("collections")
        .join(
            provider
                .attachment
                .role("network")?
                .storage_key()
                .to_string(),
        )
        .join(provider.attachment.collection.to_string());
    // Two editions, one inspection, one read policy, two grants and one withdrawal.
    assert_eq!(crate::history::revisions(&path)?, 7);
    Ok(())
}
