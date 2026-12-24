//! Two enrolled producers deliver exact, owner-signed batches to an assigned IDS.
//! The fixture holds the independent producer, owner and recovery credentials.
use super::{
    World,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Result, ensure};
use circuit::Ncs;
use cucumber::{given, then, when};
use directory::Registration;
use std::{sync::Barrier, thread};
use trust_network::{
    Id, Refusal, Signed, Wallet,
    authorization::{Grant, Permission, Rights},
    contribution_signer::{ContributionSigner, Observation},
    contributions::{
        Action, Batch, Change, Decision, Entry, Page, Policy, Receipt, Reply, Request, Route,
        Terms, limit,
    },
    profiles,
    resources::{Collection, private},
    routing::RoutedContributions,
};

mod authority;
mod devices;
mod move_log;
mod ordering;
mod readers;
mod retry;

struct Writer {
    actor: Wallet,
    approval: Signed<Change>,
    key: [u8; 32],
    backup: Vec<u8>,
}

pub(super) struct Trial {
    route: Route,
    policy: Policy,
    inner: &'static str,
    recovery: [u8; 32],
    writers: [Writer; 2],
    weather: Option<Route>,
    before: Vec<Entry>,
}

fn open(
    ops: &Operators,
    actor: &Wallet,
    route: Route,
    operations: &[&str],
) -> Result<RoutedContributions> {
    let link = ops.authority.open_contributions(
        actor,
        route.collection,
        Some(route.provider),
        &limit(route.collection, operations)?,
    )?;
    assert_eq!(link.route(), route);
    Ok(link)
}

fn change(ops: &Operators, route: Route, action: Action) -> Result<Signed<Change>> {
    ops.mira.sign(Change {
        id: Id::new()?,
        action,
        route,
    })
}

fn apply(link: &mut RoutedContributions, instruction: &Signed<Change>) -> Result<Signed<Decision>> {
    let Reply::Changed(result) = link.call(Request::Change(Box::new(instruction.clone())))? else {
        anyhow::bail!("missing decision")
    };
    Ok(result)
}

fn define(ops: &Operators, name: &str, policy: &Policy) -> Result<Route> {
    define_at(ops, name, policy, FIRST)
}

fn define_at(ops: &Operators, name: &str, policy: &Policy, host: &str) -> Result<Route> {
    let collection = Collection::named(ops.mira.id(), name);
    let locator = ops.locator(host);
    ops.directory.assign(
        &ops.network,
        ops.mira.id(),
        collection.collection,
        0,
        locator.clone(),
    )?;
    let mut link = ops.authority.open_contributions(
        &ops.mira,
        collection,
        Some(locator.ids),
        &limit(collection, &["DefineLog"])?,
    )?;
    let route = link.route();
    let define = change(ops, route, Action::Define(policy.clone()))?;
    let result = apply(&mut link, &define)?;
    assert_eq!(result.body.index, 1);
    assert_eq!(apply(&mut link, &define)?, result);
    Ok(route)
}

fn approve(ops: &Operators, actor: &Wallet, route: Route, terms: Terms) -> Result<Signed<Change>> {
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: actor.id().into(),
        service: route.provider.id,
        profile: profiles::CONTRIBUTIONS.into(),
        scope: route.collection.scope()?,
        rights: Rights::Direct(vec![Permission::Command("Append".into())]),
        through: types::now()? + 3600,
    })?;
    change(
        ops,
        route,
        Action::Grant {
            grant: Box::new(grant),
            terms,
        },
    )
}

fn enroll(ops: &Operators, route: Route, recipient: &[u8; 32], index: u64) -> Result<Writer> {
    let actor = Wallet::new()?;
    let admin = &ops.network;
    let proof = actor.sign(Registration {
        network: admin.id(),
        recovery: admin.credential(),
    })?;
    ops.directory.register(admin, proof, ops.locator(FIRST))?;
    let ncs = Ncs::at(&ops.root.join("network/providers"), admin.credential());
    for target in [admin.id(), route.provider.id] {
        ncs.bootstrap(admin, actor.id(), target)?;
    }
    assert!(open(ops, &actor, route, &["Append"]).is_err());
    ops.directory
        .permit_lookup(admin, Id::new()?, route.collection, actor.id(), true)?;
    let terms = Terms {
        stream: Id::new()?,
        bytes: if index == 2 { 256 * 1024 } else { 8192 },
        per_minute: if index == 2 { 60 } else { 1 },
    };
    let approval = approve(ops, &actor, route, terms)?;
    let mut owner = open(ops, &ops.mira, route, &["GrantStream"])?;
    assert_eq!(apply(&mut owner, &approval)?.body.index, index);
    let key = crypto::random()?;
    Ok(Writer {
        actor,
        approval,
        key,
        backup: crypto::deliver_key(recipient, &key)?,
    })
}

#[given(
    regex = r"^Mira admits two writers to a private (activity|weather) log with room for 9 batches$"
)]
fn setup(w: &mut World, name: String) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let policy = Policy {
        capacity: 9,
        retry_seconds: 3600,
        schema: private::SCHEMA.into(),
    };
    let route = define(&ops, &name, &policy)?;
    let recovery = crypto::random()?;
    let recipient = crypto::EphemeralKey::from_seed(&recovery)?.public;
    let writers = [
        enroll(&ops, route, &recipient, 2)?,
        enroll(&ops, route, &recipient, 3)?,
    ];
    w.operators = Some(ops);
    w.contributions = Some(Box::new(Trial {
        route,
        policy,
        writers,
        recovery,
        inner: if name == "activity" {
            "trial/activity/1"
        } else {
            "station/weather/1"
        },
        weather: None,
        before: Vec::new(),
    }));
    Ok(())
}

fn trial(w: &mut World) -> (&mut Operators, &mut Trial) {
    (
        w.operators.as_mut().unwrap(),
        w.contributions.as_deref_mut().unwrap(),
    )
}

impl Trial {
    fn writer(&self, ops: &Operators, i: usize) -> Result<RoutedContributions> {
        open(ops, &self.writers[i].actor, self.route, &["Append"])
    }

    fn values(&self, i: usize, sequence: u64) -> Result<Vec<Vec<u8>>> {
        let clock = if i == 0 { 7200 } else { 0 };
        let count = if sequence == 7 { 3 } else { 1 };
        (0..count)
            .map(|p| {
                let at = clock + sequence * 10 + p;
                if self.inner == "trial/activity/1" {
                    Ok(serde_json::to_vec(
                        &serde_json::json!({"at": at, "task": "Save note"}),
                    )?)
                } else {
                    let mut measurement = at.to_le_bytes().to_vec();
                    measurement.extend((1300 + p as i16).to_le_bytes());
                    Ok(measurement)
                }
            })
            .collect()
    }

    fn prepare(&self, ops: &Operators, i: usize, through: u64) -> Result<()> {
        let writer = &self.writers[i];
        let Action::Grant { grant, terms } = &writer.approval.body.action else {
            unreachable!()
        };
        let mut signer = ContributionSigner::new(
            &ops.mira,
            self.route.pin(ops.network.credential())?,
            &self.policy,
            &writer.approval,
            writer.actor.credential(),
            self.inner,
            &writer.key,
        )?;
        for sequence in 1..=through {
            let values = self.values(i, sequence)?;
            let observation = Observation::prepare(
                &writer.actor,
                self.route,
                grant.reference()?,
                terms.stream,
                sequence,
                self.inner,
                &values,
            )?;
            let signed = signer.seal(types::now()?, &observation, &values)?;
            store::install_or_compare(&pending(ops, i, sequence), &serde_json::to_vec(&signed)?)?;
        }
        Ok(())
    }
}

fn pending(ops: &Operators, i: usize, sequence: u64) -> std::path::PathBuf {
    ops.root.join(format!("writer-{i}-{sequence}.json"))
}

fn saved(ops: &Operators, i: usize, sequence: u64) -> Result<Signed<Batch>> {
    store::load(&pending(ops, i, sequence))
}

fn append(link: &mut RoutedContributions, batch: &Signed<Batch>) -> Result<Signed<Receipt>> {
    let Reply::Appended(receipt) = link.call(Request::Append(Box::new(batch.clone())))? else {
        anyhow::bail!("missing receipt")
    };
    assert_eq!(receipt.body.batch, batch.reference()?);
    Ok(receipt)
}

fn history(route: Route, after: u64) -> Request {
    Request::History {
        route,
        after,
        limit: 4,
    }
}

fn page(ops: &Operators, route: Route, after: u64) -> Result<Page> {
    let mut owner = open(ops, &ops.mira, route, &["History"])?;
    let Reply::History(page) = owner.call(history(route, after))? else {
        anyhow::bail!("missing history")
    };
    Ok(page.body)
}

fn refused<T: std::fmt::Debug>(result: Result<T>) -> String {
    let error = result.unwrap_err();
    assert!(
        error.is::<Refusal>(),
        "expected a service refusal, got {error:#}"
    );
    error.to_string()
}

fn race<A: Send, B>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B) -> (A, B) {
    let start = Barrier::new(2);
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            start.wait();
            a()
        });
        start.wait();
        let second = b();
        (first.join().unwrap(), second)
    })
}
