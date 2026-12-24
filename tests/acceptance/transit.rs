//! Deterministic clock and counters, with real independent signing keys and journals.
use super::World;
use anyhow::{Result, ensure};
use crypto::{Address, Id, Signed, Wallet};
use cucumber::{given, then, when};
use service_host::endpoint::link::{Binding, Forward, Hop, TransitFrame};
use std::{path::PathBuf, sync::Barrier};
use transit::{
    Acceptance, FinalUsage, Meter, Offer, Share,
    budget::{Budget, Delegation, Order},
    carrier::{Allocation, Carrier, Instruction, Route},
};

const CENT: u64 = 1_000_000_000;
const GB: u64 = 1_000_000_000;

pub(super) struct Trial {
    root: PathBuf,
    treasurer: Wallet,
    buyers: [Wallet; 2],
    providers: [Wallet; 2],
    manager: Wallet,
    grant: Signed<Delegation>,
    pool: Id,
    request: Id,
    route: Option<(Route, Hop, Hop)>,
}

impl Trial {
    fn open(&self) -> Result<Budget> {
        Budget::open(&self.root, self.treasurer.credential(), self.grant.clone())
    }

    fn carrier(&self) -> Carrier<'_> {
        Carrier::at(&self.root, &self.providers[0], self.pool)
    }

    fn order(&self, buyer: usize, provider: usize, bytes: u64) -> Result<Order> {
        let offer = self.providers[provider].sign(Offer {
            pool: self.pool,
            version: 1,
            meter: Meter::DownstreamAcceptedBytes,
            share: Share {
                floor_bps: 10_000_000,
                ceiling_bps: 100_000_000,
                weight: 1,
            },
            cents_per_gb: [5, 10][provider],
            max_bytes: 5 * GB,
            from: 10,
            until: 100,
        })?;
        let purchase = self.buyers[buyer].sign(Acceptance {
            request: Id::new()?,
            offer: offer.reference()?,
            delegation: self.grant.reference()?,
            beneficiary: self.treasurer.credential(),
            bytes,
            until: 99,
        })?;
        Ok(Order { offer, purchase })
    }
}

#[given("two workshop buyers with one twenty cent transit delegation")]
fn workshop(w: &mut World) -> Result<()> {
    let treasurer = Wallet::new()?;
    let buyers = [Wallet::new()?, Wallet::new()?];
    let providers = [Wallet::new()?, Wallet::new()?];
    let grant = treasurer.sign(Delegation {
        scope: Id::new()?,
        buyers: buyers.iter().map(Wallet::credential).collect(),
        providers: providers.iter().map(Wallet::credential).collect(),
        max_nanocents: 20 * CENT,
        from: 10,
        until: 101,
    })?;
    w.transit = Some(Box::new(Trial {
        root: w.temp.0.clone(),
        treasurer,
        buyers,
        providers,
        manager: Wallet::new()?,
        grant,
        pool: Id::new()?,
        request: Id::new()?,
        route: None,
    }));
    Ok(())
}

#[when("one settles three decimal GB at five cents per GB and restarts")]
fn first(w: &mut World) -> Result<()> {
    let trial = w.transit.as_ref().unwrap();
    let budget = trial.open()?;
    let order = trial.order(0, 0, 4 * GB)?;
    let id = order.purchase.body.request;
    let hold = budget.reserve(&trial.treasurer, order.clone(), 11)?;
    assert_eq!(budget.reserve(&trial.treasurer, order.clone(), 12)?, hold);
    assert_eq!(budget.balance()?.available_nanocents, 0);
    assert!(
        budget
            .reserve(&trial.treasurer, trial.order(0, 0, 1)?, 12)
            .is_err()
    );
    let usage = trial.providers[0].sign(FinalUsage {
        acceptance: order.purchase.reference()?,
        bytes: 3 * GB,
        at: 13,
    })?;
    assert_eq!(budget.settle(id, usage)?, 15 * CENT);
    drop(budget);
    let balance = trial.open()?.balance()?;
    assert_eq!(
        (balance.available_nanocents, balance.settled_nanocents),
        (5 * CENT, 15 * CENT)
    );
    assert!(balance.pending.is_empty());
    Ok(())
}

#[then("only one buyer can reserve five hundred MB at ten cents per GB")]
fn compete(w: &mut World) -> Result<()> {
    let trial = w.transit.as_mut().unwrap();
    assert!(
        trial
            .open()?
            .reserve(&trial.treasurer, trial.order(1, 1, 500_000_001)?, 14)
            .is_err()
    );
    let orders = [trial.order(0, 1, GB / 2)?, trial.order(1, 1, GB / 2)?];
    let start = Barrier::new(2);
    let t = &*trial;
    let results = std::thread::scope(|scope| {
        orders
            .map(|order| {
                let barrier = &start;
                scope.spawn(move || {
                    let book = t.open()?;
                    barrier.wait();
                    book.reserve(&t.treasurer, order, 15)
                })
            })
            .map(|handle| handle.join().unwrap())
    });
    let (approval, error) = match results {
        [Ok(a), Err(b)] | [Err(b), Ok(a)] => (a, b),
        _ => anyhow::bail!("expected one reservation"),
    };
    ensure!(error.to_string() == "over budget", "{error:#}");
    trial.request = approval.body.order.purchase.body.request;
    Ok(())
}

#[then("a missing final reading blocks reuse until the original receipt settles once")]
fn reconcile(w: &mut World) -> Result<()> {
    let t = w.transit.as_ref().unwrap();
    let budget = t.open()?;
    let (hold, missing) = budget.reconcile(t.request)?;
    assert!(missing.is_none());
    let balance = budget.balance()?;
    assert_eq!(balance.available_nanocents, 0);
    assert_eq!(balance.pending.len(), 1);
    assert_eq!(balance.pending[0].reserved_nanocents, 5 * CENT);
    let order = hold.body.order;
    let usage = FinalUsage {
        acceptance: order.purchase.reference()?,
        bytes: GB / 2,
        at: 16,
    };
    assert!(
        budget
            .settle(t.request, t.providers[0].sign(usage.clone())?)
            .is_err()
    );
    let issued = |bytes| {
        t.providers[1].sign(FinalUsage {
            bytes,
            ..usage.clone()
        })
    };
    assert!(budget.settle(t.request, issued(GB / 2 + 1)?).is_err());
    let receipt = issued(GB / 2)?;
    assert_eq!(budget.settle(t.request, receipt.clone())?, 5 * CENT);
    let restart = t.open()?;
    assert_eq!(restart.settle(t.request, receipt.clone())?, 5 * CENT);
    assert_eq!(restart.reconcile(t.request)?.1, Some(receipt));
    assert!(restart.settle(t.request, issued(1)?).is_err());
    assert_eq!(restart.balance()?.settled_nanocents, 20 * CENT);
    assert!(restart.balance()?.pending.is_empty());
    assert!(
        restart
            .reserve(&t.treasurer, t.order(0, 0, 1)?, 17)
            .is_err()
    );
    Ok(())
}

fn labels(generation: u64) -> Forward {
    Forward {
        ingress: Binding {
            generation,
            incoming: 42,
            outgoing: 81,
        },
        egress: Binding {
            generation,
            incoming: 23,
            outgoing: 17,
        },
    }
}
fn frame(west: Hop, east: Hop) -> TransitFrame {
    TransitFrame {
        source: east,
        target: west,
        generation: 1,
        received: 23,
        forwarded: 81,
        stream: 0,
        sequence: 0,
        size: 3,
    }
}

#[when("the relay installs a two-way route for a five byte allocation")]
fn install(w: &mut World) -> Result<()> {
    let t = w.transit.as_mut().unwrap();
    let order = t.order(0, 0, 5)?;
    t.request = order.purchase.body.request;
    let commitment = t.open()?.reserve(&t.treasurer, order, 12)?;
    let carrier = t.carrier();
    let grant = carrier.allocate(
        t.treasurer.credential(),
        Allocation {
            commitment,
            manager: t.manager.credential(),
            upstream_limit: 10,
        },
        12,
    )?;
    let west = Hop {
        session: Id::new()?,
        local: Address::of(b"west"),
        peer: Address::of(b"client"),
    };
    let east = Hop {
        session: Id::new()?,
        local: Address::of(b"east"),
        peer: Address::of(b"host"),
    };
    let path = Instruction {
        allocation: grant.reference()?,
        laptop: west.peer,
        destination: east.peer,
        generation: 1,
        until: 80,
    };
    assert!(
        carrier
            .install(t.request, t.buyers[0].sign(path.clone())?, 13)
            .is_err()
    );
    assert!(carrier.bind(t.request, west, east, labels(1), 13).is_err());
    carrier.install(t.request, t.manager.sign(path)?, 13)?;
    let route = carrier.bind(t.request, west, east, labels(1), 14)?;
    t.route = Some((route, west, east));
    Ok(())
}

#[then("substituted sessions, repeated frames, stale leases and oversized charges are refused")]
fn frames(w: &mut World) -> Result<()> {
    let t = w.transit.as_ref().unwrap();
    let (route, west, east) = t.route.as_ref().unwrap();
    let carrier = t.carrier();
    let f = frame(*west, *east);
    for altered in [
        TransitFrame {
            source: Hop {
                session: Id::new()?,
                ..*east
            },
            ..f
        },
        TransitFrame { received: 42, ..f },
        TransitFrame { forwarded: 17, ..f },
        TransitFrame { generation: 2, ..f },
        TransitFrame { sequence: 1, ..f },
        TransitFrame { size: 6, ..f },
    ] {
        assert!(carrier.accept(route, altered, 15).is_err());
    }
    assert!(carrier.accept(route, f, 80).is_err());
    assert_eq!(carrier.usage(t.request)?, (0, 0));
    carrier.accept(
        route,
        TransitFrame {
            source: *west,
            target: *east,
            received: 42,
            forwarded: 17,
            ..f
        },
        15,
    )?;
    carrier.accept(route, f, 15)?;
    assert!(carrier.accept(route, f, 15).is_err());
    assert_eq!(carrier.usage(t.request)?, (3, 3));
    Ok(())
}

#[then("a restart keeps the remaining quota and withdrawal closes the current route")]
fn restart(w: &mut World) -> Result<()> {
    let t = w.transit.as_ref().unwrap();
    let (route, west, east) = t.route.as_ref().unwrap();
    let f = frame(*west, *east);
    let carrier = t.carrier();
    assert!(carrier.accept(route, f, 16).is_err());
    assert!(
        carrier
            .accept(route, TransitFrame { sequence: 1, ..f }, 16)
            .is_err()
    );
    carrier.accept(
        route,
        TransitFrame {
            sequence: 1,
            size: 2,
            ..f
        },
        16,
    )?;
    let receipt = carrier.release(t.request, 17)?;
    assert_eq!(receipt, t.carrier().release(t.request, 18)?);
    assert_eq!(t.open()?.settle(t.request, receipt)?, 25);
    assert!(
        carrier
            .bind(t.request, *west, *east, labels(1), 19)
            .is_err()
    );
    assert!(
        carrier
            .accept(
                route,
                TransitFrame {
                    source: *west,
                    target: *east,
                    received: 42,
                    forwarded: 17,
                    sequence: 1,
                    ..f
                },
                19
            )
            .is_err()
    );
    assert_eq!(carrier.usage(t.request)?, (3, 5));
    Ok(())
}

#[then("a replacement path inherits the used bytes and rejects the old generation")]
fn replace(w: &mut World) -> Result<()> {
    use service_host::endpoint::link::Egress;
    let t = w.transit.as_ref().unwrap();
    let (old, west, east) = t.route.as_ref().unwrap();
    let provider = t.carrier();
    provider.accept(old, frame(*west, *east), 20)?;
    let grant = provider.allocate(
        t.treasurer.credential(),
        Allocation {
            commitment: t.open()?.reconcile(t.request)?.0,
            manager: t.manager.credential(),
            upstream_limit: 10,
        },
        21,
    )?;
    let direct = Hop {
        peer: west.peer,
        local: east.peer,
        session: Id::new()?,
    };
    let change = t.manager.sign(Instruction {
        allocation: grant.reference()?,
        laptop: direct.peer,
        destination: direct.local,
        generation: 2,
        until: 90,
    })?;
    assert!(provider.install(t.request, change.clone(), 19).is_err());
    provider.install(t.request, change, 21)?;
    assert!(
        provider
            .accept(
                old,
                TransitFrame {
                    sequence: 1,
                    size: 1,
                    ..frame(*west, *east)
                },
                22
            )
            .is_err()
    );
    assert!(
        provider
            .bind(t.request, *west, *east, labels(1), 22)
            .is_err()
    );
    let binding = labels(2).ingress;
    let origin = t.carrier().origin(t.request, direct, binding, 22)?;
    let outbound = Egress {
        hop: direct,
        binding,
        stream: 0,
        sequence: 0,
        size: 2,
    };
    assert!(
        provider
            .send(
                &origin,
                Egress {
                    size: 3,
                    ..outbound
                },
                22
            )
            .is_err()
    );
    assert!(
        provider
            .send(
                &origin,
                Egress {
                    hop: *west,
                    ..outbound
                },
                22
            )
            .is_err()
    );
    assert!(
        provider
            .send(
                &origin,
                Egress {
                    binding: binding.reverse(),
                    ..outbound
                },
                22
            )
            .is_err()
    );
    assert!(provider.send(&origin, outbound, 90).is_err());
    provider.send(&origin, outbound, 22)?;
    assert!(provider.send(&origin, outbound, 22).is_err());
    assert_eq!(provider.usage(t.request)?, (0, 5));
    let receipt = provider.release(t.request, 23)?;
    assert_eq!(t.open()?.settle(t.request, receipt)?, 25);
    Ok(())
}

#[then("the two buyers can each use half of the final GB under separate commitments")]
fn split(w: &mut World) -> Result<()> {
    let t = w.transit.as_ref().unwrap();
    let hold = |buyer| -> Result<_> {
        let order = t.order(buyer, 0, GB / 2)?;
        Ok(t.open()?
            .reserve(&t.treasurer, order, 20)?
            .body
            .order
            .purchase)
    };
    let first = hold(0)?;
    assert!(
        t.open()?
            .reserve(&t.treasurer, t.order(1, 0, 1)?, 19)
            .is_err()
    );
    let second = hold(1)?;
    ensure!(first.issuer != second.issuer);
    assert!(
        t.open()?
            .reserve(&t.treasurer, t.order(0, 0, 1)?, 20)
            .is_err()
    );
    for purchase in [second, first] {
        let reading = t.providers[0].sign(FinalUsage {
            acceptance: purchase.reference()?,
            bytes: GB / 2,
            at: 21,
        })?;
        t.open()?.settle(purchase.body.request, reading)?;
    }
    let balance = t.open()?.balance()?;
    assert!(balance.pending.is_empty());
    assert_eq!(balance.available_nanocents, 0);
    assert_eq!(balance.settled_nanocents, 20 * CENT);
    Ok(())
}

#[then("a lost withdrawal receipt keeps the hold while forwarding has already stopped")]
fn withdraw(w: &mut World) -> Result<()> {
    use transit::path::Refusal;
    let t = w.transit.as_ref().unwrap();
    let (route, west, east) = t.route.as_ref().unwrap();
    let f = frame(*west, *east);
    t.carrier().accept(route, f, 15)?;
    assert!(t.open()?.withdraw(&t.buyers[0], t.request).is_err());
    let command = t.open()?.withdraw(&t.treasurer, t.request)?;
    let wrong = t.buyers[0].sign(command.body.clone())?;
    assert!(t.carrier().withdraw(t.request, &wrong, 16).is_err());
    let lost = t.carrier().withdraw(t.request, &command, 16)?;
    assert!(
        t.carrier()
            .accept(
                route,
                TransitFrame {
                    sequence: 1,
                    size: 1,
                    ..f
                },
                17
            )
            .is_err()
    );
    let open = t.open()?;
    let hold = open.balance()?.pending.remove(0);
    assert!(hold.withdrawal_pending);
    assert_eq!(hold.reserved_nanocents, 25);
    assert_eq!(
        open.final_reading(t.request)
            .unwrap_err()
            .downcast::<Refusal>()?,
        Refusal::UnknownOutcome
    );
    let retry = open.withdraw(&t.treasurer, t.request)?;
    let receipt = t.carrier().withdraw(t.request, &retry, 90)?;
    assert_eq!(lost, receipt);
    assert_eq!(open.settle(t.request, receipt.clone())?, 15);
    assert_eq!(open.final_reading(t.request)?, receipt);
    assert!(open.balance()?.pending.is_empty());
    Ok(())
}

#[then("withdrawing the association feed leaves the grower subscription and last bill intact")]
fn subscriptions(w: &mut World) -> Result<()> {
    use super::resource_operators::{FIRST, Operators, SECOND};
    use trust_network::{
        authorization::{Grant, Revoke, Rights},
        resources::{Collection, Content, Record, Target},
    };
    let t = w.transit.as_ref().unwrap();
    let balance = t.open()?.balance()?;
    let ops = Operators::new(&t.root.join("subscriptions"))?;
    let reader = &ops.jo;
    let schema = "field/selection/1";
    // Two independently signed selections, placed with different operators.
    let subscribe = |owner: &Wallet, name: &str, host: &str| -> Result<_> {
        let list = Collection::named(owner.id(), name);
        ops.define(owner, list, vec![schema.into()], host)?;
        ops.directory.permit_lookup(
            &ops.network,
            trust_network::Id::new()?,
            list,
            reader.id(),
            true,
        )?;
        let item = list.item(Address::of(b"Thursday"));
        let target = Target::Item(item);
        let mut publication = ops.authority.open_collection(owner, list)?;
        let record = |revision| {
            owner.sign(Record {
                item,
                schema: schema.into(),
                revision,
                content: Content::Value(vec![revision as u8]),
            })
        };
        publication.client().submit(1, record(1)?)?;
        let grant = publication.client().grant(
            target,
            owner.sign(Grant {
                issuance: Id::new()?,
                network: ops.network.credential(),
                subject: reader.id().into(),
                service: ops.locator(host).ids.id,
                profile: "ids/2".into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read(), target.subscribe()]),
                through: u64::MAX,
            })?,
        )?;
        let mut route = ops.authority.open_collection(reader, list)?;
        let cursor = route.client().snapshot(target)?.cursor;
        Ok((publication, route, target, cursor, grant, record(2)?))
    };
    let (mut editor, mut feed, selection, old, grant, next) =
        subscribe(&ops.network, "association", FIRST)?;
    let (mut publisher, mut direct, issue, since, _, release) =
        subscribe(&ops.mira, "grower", SECOND)?;
    editor
        .client()
        .withdraw(selection.collection(), ops.network.sign(Revoke { grant })?)?;
    editor.client().submit(1, next)?;
    publisher.client().submit(1, release.clone())?;
    assert!(feed.client().poll(selection, old).is_err());
    let changes = direct.client().poll(issue, since)?;
    assert_eq!(changes.notices.len(), 1);
    assert_eq!(changes.notices[0].revision, 2);
    assert_eq!(
        direct.client().read(release.body.item, schema)?.record,
        release
    );
    assert_eq!(t.open()?.balance()?, balance);
    Ok(())
}
