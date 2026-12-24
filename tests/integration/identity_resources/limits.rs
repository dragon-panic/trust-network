//! Call the IDS directly. No SDK selection or routing check can refuse these requests.
use identity::collections::Collections;
use lab::Lab;
use trust_network::{
    Address, Descriptor, Id, Result, Wallet,
    authorization::{CircuitLimit, Grant, Revoke, Rights},
    profiles,
    resources::{
        Collection, Content, Definition, Item, Payload, Record, Reply, Request, Submission, Target,
    },
};

const SCHEMA: &str = "personal/note/1";

struct Fixture {
    lab: Lab,
    network: Wallet,
    provider: Wallet,
    owner: Wallet,
    friday: Item,
}

impl Fixture {
    fn new() -> Result<Self> {
        let root = std::env::temp_dir().join(format!("ids-limits-{}", Id::new()?));
        let lab = Lab::initialize(&root, false)?;
        let owner = lab.wallet("mira")?;
        let collection = Collection::named(owner.id(), "media/watchlist/1");
        let f = Self {
            network: lab.wallet("network")?,
            provider: lab.wallet("ids")?,
            lab,
            owner,
            friday: collection.item(Address::of(b"Friday")),
        };
        f.call(
            &f.owner,
            None,
            Request::Define(Definition {
                collection,
                schemas: vec![SCHEMA.into()],
                metadata: Default::default(),
            }),
        )?;
        Ok(f)
    }

    fn ids(&self) -> Collections<'_> {
        Collections::new(
            &self.lab.providers,
            &self.provider,
            self.network.credential(),
        )
    }

    fn call(
        &self,
        actor: &Wallet,
        limit: Option<&CircuitLimit>,
        request: Request,
    ) -> Result<Reply> {
        let mut ids = self.ids();
        if let Some(limit) = limit {
            ids = ids.with_limit(limit);
        }
        ids.handle(actor.credential(), request, |q| {
            self.lab
                .directory()?
                .answer_for(&self.network, self.provider.credential(), q)
        })
    }

    fn outside(&self, limit: &CircuitLimit, request: Request) {
        let err = self
            .ids()
            .with_limit(limit)
            .handle(self.owner.credential(), request, |_| {
                panic!("out-of-scope request reached the directory")
            })
            .unwrap_err();
        assert_eq!(err.to_string(), "outside circuit limit");
    }

    fn submission(&self, content: Content) -> Result<Box<Submission>> {
        Ok(Box::new(Submission {
            provider: self.provider.id(),
            assignment_revision: 1,
            expected_revision: 0,
            record: self.owner.sign(Record {
                item: self.friday,
                schema: SCHEMA.into(),
                revision: 1,
                content,
            })?,
        }))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.lab.path);
    }
}

#[test]
fn a_cursor_cannot_restore_snapshot_bodies_or_widen_a_filter() -> Result<()> {
    let f = Fixture::new()?;
    let collection = f.friday.collection;
    let filtered = Target::schema(collection, SCHEMA);
    let item = Target::Item(f.friday);
    let submit = f.submission(Content::Value(b"Friday".to_vec()))?;
    f.call(&f.owner, None, Request::Submit(submit))?;
    for (target, scope) in [(filtered, collection.scope()?), (item, f.friday.scope()?)] {
        let notices = CircuitLimit {
            capabilities: vec![(target.subscribe(), scope.clone())],
        };
        let mut both = notices.clone();
        both.capabilities.push((target.read(), scope));
        let snapshot = Request::Snapshot(target);
        let Reply::Snapshot(full) = f.call(&f.owner, Some(&both), snapshot.clone())? else {
            panic!()
        };
        assert_eq!(full.page.unwrap().records.len(), 1);
        let Reply::Snapshot(only) = f.call(&f.owner, Some(&notices), snapshot)? else {
            panic!()
        };
        assert_eq!(only.cursor, full.cursor);
        assert!(only.page.is_none());
        let next = Request::Continue(target, full.cursor, f.friday.key);
        f.call(&f.owner, Some(&both), next.clone())?;
        f.outside(&notices, next);
        f.outside(&notices, Request::Read(f.friday));
        f.call(&f.owner, Some(&notices), Request::Poll(target, full.cursor))?;
        let other = if target == item { filtered } else { item };
        f.outside(&both, Request::Poll(other, full.cursor));
    }
    Ok(())
}

#[test]
fn staging_and_retries_require_one_scope_in_both_the_limit_and_the_live_grants() -> Result<()> {
    let f = Fixture::new()?;
    let writer = f.lab.wallet("player")?;
    let item = Target::Item(f.friday);
    let collection = Target::Collection(f.friday.collection);
    let issue = |target: Target| -> Result<_> {
        let grant = f.owner.sign(Grant {
            issuance: Id::new()?,
            subject: writer.id().into(),
            network: f.network.credential(),
            service: f.provider.id(),
            profile: profiles::IDS.into(),
            scope: target.scope()?,
            rights: Rights::Direct(vec![target.submit()]),
            through: u64::MAX,
        })?;
        let reference = grant.reference()?;
        f.call(&f.owner, None, Request::Grant(target, Box::new(grant)))?;
        Ok(reference)
    };
    let withdraw = |grant| {
        f.call(
            &f.owner,
            None,
            Request::Withdraw(f.friday.collection, f.owner.sign(Revoke { grant })?),
        )
    };
    let one = CircuitLimit {
        capabilities: vec![(item.submit(), item.scope()?)],
    };
    let any = CircuitLimit {
        capabilities: vec![(collection.submit(), collection.scope()?)],
    };
    let bytes = b"at the orchard".to_vec();
    let submission = f.submission(Content::Data(Payload::of(&bytes)))?;
    let stage = Request::Stage(submission.clone(), 0, bytes.clone());
    let submit = Request::Submit(submission);
    let denied = |limit, request| {
        let err = f.call(&writer, Some(limit), request).unwrap_err();
        assert_eq!(err.to_string(), "resource permission denied");
    };
    let read = CircuitLimit::item(f.friday)?;
    f.outside(&read, stage.clone());
    let wide = issue(collection)?;
    denied(&one, stage.clone());
    denied(&one, submit.clone());
    f.call(&writer, Some(&any), stage.clone())?;
    withdraw(wide)?;
    let narrow = issue(item)?;
    denied(&any, stage.clone());
    denied(&any, submit.clone());
    f.call(&writer, Some(&one), stage.clone())?;
    let Reply::Committed(pin) = f.call(&writer, Some(&one), submit.clone())? else {
        panic!()
    };
    f.call(&writer, Some(&one), submit.clone())?;
    withdraw(narrow)?;
    denied(&one, stage);
    denied(&one, submit);
    let part = Request::Part(pin.clone(), 0);
    f.outside(&one, part.clone());
    let Reply::Part {
        bytes: received, ..
    } = f.call(&f.owner, Some(&read), part)?
    else {
        panic!()
    };
    assert_eq!(received, bytes);
    f.outside(&read, Request::ExportData(pin, 0));
    Ok(())
}

#[test]
fn ordinary_item_writes_cannot_publish_a_service_descriptor() -> Result<()> {
    let f = Fixture::new()?;
    let descriptor = Descriptor {
        profile: "mira".into(),
        description: "new".into(),
    };
    let submission = descriptor.submission(&f.owner, f.provider.id(), 1, 1)?;
    let target = Target::Item(submission.record.body.item);
    let limit = CircuitLimit {
        capabilities: vec![(target.submit(), target.scope()?)],
    };
    let request = Request::Submit(Box::new(submission));
    f.outside(&limit, request.clone());
    f.call(&f.owner, None, request)?;
    Ok(())
}

#[test]
fn a_public_release_does_not_expand_an_empty_or_private_read_limit() -> Result<()> {
    use trust_network::public::{Change, Disclosure, Query, Release};
    let f = Fixture::new()?;
    let item = f.friday;
    let collection = item.collection;
    let directory = f.lab.directory()?;
    let route = directory.disclose(
        &f.network,
        f.owner.credential(),
        Disclosure {
            collection,
            assignment: directory.placement(collection.subject, collection.collection)?,
            challenge: Id::new()?,
        },
    )?;
    let empty = CircuitLimit {
        capabilities: vec![],
    };
    let submit = Request::Submit(f.submission(Content::Value(b"Friday".to_vec()))?);
    f.outside(&empty, submit.clone());
    let Reply::Committed(pin) = f.call(&f.owner, None, submit)? else {
        panic!()
    };
    let change = Request::Release(Box::new(Change {
        route: route.clone(),
        item,
        schema: SCHEMA.into(),
        expected: 0,
        release: Some(Release {
            pin,
            material: None,
        }),
    }));
    f.outside(&empty, change.clone());
    f.call(&f.owner, None, change)?;
    let query = Request::Public(Box::new(Query {
        route,
        item,
        schema: SCHEMA.into(),
    }));
    f.outside(&empty, query.clone());
    f.outside(&CircuitLimit::item(item)?, query.clone());
    let reader = f.lab.wallet("player")?;
    let Reply::Public(proof) = f.call(&reader, None, query)? else {
        panic!()
    };
    assert!(proof.accepted.is_some());
    Ok(())
}
