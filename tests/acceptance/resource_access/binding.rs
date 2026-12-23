//! Fixed host policy for one SDK trial. The guest gets one opaque reference.
use anyhow::{Context, Result, ensure};
use trust_network::{
    Address, Authority, Credential, Id, Wallet,
    activity::{
        Capture, Category, Claim, Detail, Evidence, Guest, Operation, Outcome, Recipient, Source,
        Trace,
    },
    authorization::CircuitLimit,
    profiles,
    resources::{Changes, Collection, Content, Cursor, MAX_PAGE, Page, Query, Record, Target},
    routing::RoutedCollection,
};

// The host supplies this context from its live installation. A guest can
// present a reference and request a read, but cannot supply this binding.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Binding {
    release: Address,
    instance: Id,
    persona: Id,
    network: Credential,
    provider: Credential,
    profile: &'static str,
    collection: Collection,
}

fn records(page: Page) -> Vec<Record> {
    page.records.into_iter().map(|r| r.record.body).collect()
}

enum Caller<'a> {
    Delegate(Wallet),
    Restricted(&'a Wallet),
}

impl Caller<'_> {
    fn credential(&self) -> Credential {
        match self {
            Self::Delegate(wallet) => wallet.credential(),
            Self::Restricted(owner) => owner.credential(),
        }
    }
}

struct Host<'a> {
    approved: Binding,
    live: Option<Binding>,
    reference: Id,
    expected: Credential,
    caller: Option<Caller<'a>>,
    network: Authority,
    route: Option<RoutedCollection>,
    outstanding: Option<[Address; 2]>,
    trace: Trace,
}

impl Host<'_> {
    fn check(&self, reference: Id) -> Result<&Caller<'_>> {
        let caller = self.caller.as_ref().context("missing Observe wallet")?;
        let owner = self.expected.id == self.approved.persona;
        ensure!(
            self.live == Some(self.approved)
                && reference == self.reference
                && self.network.issuer == self.approved.network
                && self.approved.profile == profiles::IDS
                && self.approved.persona == self.approved.collection.subject
                && matches!(caller, Caller::Restricted(_)) == owner
                && caller.credential() == self.expected,
            "Observe binding refused"
        );
        Ok(caller)
    }

    fn route(&mut self, reference: Id) -> Result<&mut RoutedCollection> {
        let caller = self.check(reference)?;
        let collection = self.approved.collection;
        if self.route.is_none() {
            let pin = Some(self.approved.provider);
            self.route = Some(match caller {
                Caller::Delegate(wallet) => {
                    self.network.open_collection_at(wallet, collection, pin)?
                }
                Caller::Restricted(owner) => {
                    let target = Target::Collection(collection);
                    let limit = CircuitLimit {
                        capabilities: vec![
                            (target.read(), target.scope()?),
                            (target.subscribe(), target.scope()?),
                        ],
                    };
                    self.network
                        .open_limited_collection(*owner, collection, pin, &limit)?
                }
            });
        }
        self.route.as_mut().context("missing Observe circuit")
    }

    fn deliver<T>(&self, reference: Id, category: Category, reply: T) -> Result<T> {
        self.check(reference)?;
        self.trace.handoff(Guest::Observe, category);
        Ok(reply)
    }

    fn describe(&mut self, reference: Id) -> Result<Vec<String>> {
        let collection = self.approved.collection;
        let definition = self
            .route(reference)?
            .client()
            .describe(collection)?
            .context("undefined activity")?;
        self.deliver(reference, Category::Metadata, definition.schemas)
    }

    // Keep the verified page in the host until the delivery decision.
    fn fetch(&mut self, reference: Id) -> Result<Vec<Record>> {
        let query = Query {
            collection: self.approved.collection,
            after: None,
            limit: MAX_PAGE,
            schema: None,
            linked_to: None,
        };
        Ok(records(self.route(reference)?.client().list(query)?))
    }

    fn list(&mut self, reference: Id) -> Result<Vec<Record>> {
        let page = self.fetch(reference)?;
        self.deliver(reference, Category::Record, page)
    }

    fn snapshot(&mut self, reference: Id) -> Result<(Vec<Record>, Cursor)> {
        let target = Target::Collection(self.approved.collection);
        let snapshot = self.route(reference)?.client().snapshot(target)?;
        let page = records(snapshot.page.context("missing page")?);
        self.deliver(reference, Category::Record, (page, snapshot.cursor))
    }

    fn poll(&mut self, reference: Id, cursor: Cursor) -> Result<Changes> {
        let target = Target::Collection(self.approved.collection);
        let changes = self.route(reference)?.client().poll(target, cursor)?;
        self.deliver(reference, Category::Metadata, changes)
    }

    fn block(&mut self) {
        self.live = None;
        self.route = None;
    }

    fn uninstall(&mut self) {
        self.block();
        self.caller = None;
    }
}

pub(super) fn exercise(
    network: &Authority,
    delegate: Wallet,
    collection: Collection,
    provider: Credential,
    grants: [Address; 2],
    unwanted: Collection,
    release: Address,
) -> Result<()> {
    run(
        network,
        Caller::Delegate(delegate),
        collection,
        provider,
        Some(grants),
        unwanted,
        release,
    )
}

pub(super) fn restricted(
    network: &Authority,
    owner: &Wallet,
    collection: Collection,
    provider: Credential,
    unwanted: Collection,
    release: Address,
) -> Result<()> {
    run(
        network,
        Caller::Restricted(owner),
        collection,
        provider,
        None,
        unwanted,
        release,
    )
}

fn run(
    network: &Authority,
    caller: Caller<'_>,
    collection: Collection,
    provider: Credential,
    grants: Option<[Address; 2]>,
    unwanted: Collection,
    release: Address,
) -> Result<()> {
    let expected = caller.credential();
    let approved = Binding {
        release,
        instance: Id::new()?,
        persona: collection.subject,
        network: network.issuer,
        provider,
        profile: profiles::IDS,
        collection,
    };
    let reference = Id::new()?;
    let capture = Capture::new(Source::SdkTrial, 128);
    let trace = capture.action_for_release(
        Some(Guest::Observe),
        Some(release),
        Operation::Observe,
        Some(network.issuer.id),
        Some(expected.id),
    );
    let mut host = Host {
        approved,
        live: Some(approved),
        reference,
        expected,
        caller: None,
        network: network.observed(&trace),
        route: None,
        outstanding: grants,
        trace,
    };

    // Reject missing keys, unrestricted owner credentials and wrong keys locally.
    assert!(host.list(reference).is_err());
    host.caller = Some(Caller::Delegate(Wallet::for_id(collection.subject)?));
    assert!(host.list(reference).is_err());
    let wrong = Wallet::for_id(expected.id)?;
    host.caller = Some(match caller {
        Caller::Delegate(_) => Caller::Delegate(wrong),
        Caller::Restricted(_) => Caller::Restricted(&wrong),
    });
    assert!(host.list(reference).is_err());
    host.caller = Some(caller);
    assert!(host.list(unwanted.collection).is_err());
    for mismatch in [
        Binding {
            collection: unwanted,
            ..approved
        },
        Binding {
            persona: Id::new()?,
            ..approved
        },
        Binding {
            network: provider,
            ..approved
        },
        Binding {
            provider: network.issuer,
            ..approved
        },
        Binding {
            profile: profiles::IRS,
            ..approved
        },
    ] {
        host.live = Some(mismatch);
        assert!(host.list(reference).is_err());
    }
    assert_eq!(capture.snapshot().events.len(), 1); // only the local action

    host.live = Some(approved);
    assert_eq!(host.describe(reference)?, ["personal/note/1"]);
    let page = host.list(reference)?;
    assert!(!page.is_empty());
    assert!(
        page.iter()
            .all(|r| r.item.collection == collection && matches!(r.content, Content::Value(_)))
    );
    let (initial, cursor) = host.snapshot(reference)?;
    assert_eq!(initial, page);
    assert!(host.poll(reference, cursor)?.notices.is_empty());

    // Recheck the caller on an existing circuit, including its installed key.
    let before = capture.snapshot();
    let installed = host.caller.take();
    assert!(host.list(reference).is_err());
    host.caller = installed;
    assert!(host.list(unwanted.collection).is_err());
    for replacement in [
        Binding {
            instance: Id::new()?,
            ..approved
        },
        Binding {
            release: Address::of(b"replacement"),
            ..approved
        },
    ] {
        host.live = Some(replacement);
        assert!(host.list(reference).is_err());
    }
    assert_eq!(capture.snapshot(), before);
    host.live = Some(approved);
    let held = host.fetch(reference)?;
    assert_eq!(held, page);
    host.block();
    assert!(host.route.is_none());
    assert!(host.deliver(reference, Category::Record, held).is_err());
    assert!(host.list(reference).is_err());
    host.uninstall();
    assert!(host.caller.is_none());
    assert_eq!(host.outstanding, grants);
    assert!(host.list(reference).is_err());

    let log = capture.snapshot();
    assert_eq!((log.gaps, log.truncated), (0, 0));
    let sent = |recipient| {
        log.events
            .iter()
            .filter(|e| e.recipient == recipient && matches!(e.detail, Detail::Sent { .. }))
            .map(|e| e.operation)
            .collect::<Vec<_>>()
    };
    use Operation::{Describe, List, Open, OpenLimited, Poll, ResolveCollection, Snapshot};
    let open = if grants.is_some() { Open } else { OpenLimited };
    assert_eq!(
        sent(Recipient::Irs(network.issuer.id)),
        [open, ResolveCollection]
    );
    assert_eq!(
        sent(Recipient::Ids(provider.id)),
        [open, Describe, List, Snapshot, Poll, List]
    );
    let confirmed = log
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.detail,
                Detail::Trust {
                    claim: Claim::Limit,
                    evidence: Evidence::CircuitReply
                }
            )
        })
        .map(|e| e.recipient)
        .collect::<Vec<_>>();
    if open == OpenLimited {
        assert_eq!(
            confirmed,
            [
                Recipient::Irs(network.issuer.id),
                Recipient::Ids(provider.id)
            ]
        );
    } else {
        assert!(confirmed.is_empty());
    }
    assert!(
        log.events
            .iter()
            .all(|e| e.release == Some(release) && e.subject == Some(expected.id))
    );
    assert_eq!(
        log.events
            .iter()
            .filter(|e| e.recipient == Recipient::Guest(Guest::Observe))
            .count(),
        4
    );
    assert!(
        log.events
            .iter()
            .any(|e| e.recipient == Recipient::Ids(provider.id)
                && e.operation == Operation::Close
                && e.detail == Detail::Outcome(Outcome::Stopped))
    );
    Ok(())
}
