//! Two unrelated directories use the same subject, provider and collection numbers.
//! Both IDS registrations write to one storage root.
use circuit::{Ncs, Opening};
use client::ResourceClient;
use directory::{Directory, Registration};
use identity::collections::Collections;
use std::path::Path;
use trust_network::{
    Address, Id, Result, Wallet,
    authorization::{Grant, Revoke, Rights, Role},
    profiles,
    resolution::{ChangeProof, KeyChange, Locator, Lookup, Participation, SubjectStatus},
    resources::{Collection, Content, Definition, Record, Reply, Request, Target},
};

const SCHEMA: &str = "notes/plain/1";

struct Site<'a> {
    root: &'a Path,
    admin: Wallet,
    directory: Directory,
    ncs: Ncs,
    mira: Wallet,
    jo: Wallet,
    ids: Wallet,
    replacement: Wallet,
}

impl<'a> Site<'a> {
    fn new(root: &'a Path, notes: Collection, reader: Id, provider: Id) -> Result<Self> {
        let admin = Wallet::new()?;
        let directory = Directory::attach(root, admin.credential());
        let controller = Wallet::new()?;
        let ncs = Ncs::at(root, controller.credential());
        let mira = Wallet::for_id(notes.subject)?;
        let jo = Wallet::for_id(reader)?;
        let ids = Wallet::for_id(provider)?;
        let replacement = Wallet::new()?;
        for wallet in [&mira, &jo, &ids, &replacement] {
            directory.register(
                &admin,
                wallet.sign(Registration {
                    network: admin.id(),
                    recovery: admin.credential(),
                })?,
                None,
            )?;
        }
        for actor in [&mira, &jo] {
            for service in [&ids, &replacement] {
                ncs.bootstrap(&controller, actor.id(), service.id())?;
            }
        }
        directory.assign(
            &admin,
            notes.subject,
            notes.collection,
            0,
            Locator {
                ids: ids.credential(),
                access_point: "shared".into(),
            },
        )?;
        Ok(Self {
            root,
            admin,
            directory,
            ncs,
            mira,
            jo,
            ids,
            replacement,
        })
    }

    fn client<'s>(
        &'s self,
        actor: &Wallet,
        provider: &'s Wallet,
    ) -> Result<ResourceClient<impl FnMut(Request) -> Result<Reply> + 's>> {
        let mut circuit = self
            .ncs
            .establish(&self.directory, actor, provider, profiles::IDS)?;
        let network = self.admin.credential();
        let ids = Collections::new(self.root, provider, network);
        Ok(ResourceClient::new(
            network,
            provider.credential(),
            move |request| {
                circuit.call(request.pattern(), &request, |caller, request| {
                    assert_eq!(caller.network(), network);
                    let actor = caller.for_service(provider.credential(), request.pattern())?;
                    ids.handle(actor, request, |lookup| {
                        self.directory
                            .answer_for(&self.admin, provider.credential(), lookup)
                    })
                })
            },
        ))
    }
}

#[test]
fn overlapping_guids_on_a_shared_ids_do_not_share_authority_or_history() -> Result<()> {
    let root = std::env::temp_dir().join(format!("trust-collision-{}", Id::new()?));
    let notes = Collection::named(Id::new()?, "workshop/notes/1");
    let friday = notes.item(Address::of(b"Friday"));
    let target = Target::Item(friday);
    let jo = Id::new()?;
    let provider = Id::new()?;
    let home = Site::new(&root, notes, jo, provider)?;
    let workshop = Site::new(&root, notes, jo, provider)?;

    // Even a local caller and local provider cannot use the wrong network's opening.
    let opening = Opening::begin(
        home.admin.credential(),
        &workshop.jo,
        workshop.ids.credential(),
        profiles::IDS,
    )?;
    assert!(
        workshop
            .ncs
            .accept(&workshop.directory, &workshop.ids, &opening.request)
            .is_err()
    );
    assert!(workshop.client(&home.jo, &workshop.ids).is_err());
    assert!(workshop.client(&workshop.jo, &home.ids).is_err());
    let lookup = Lookup::new(notes.subject, Some(notes.collection))?;
    let answer = home.directory.answer(&home.admin, &lookup)?;
    lookup.verify(&answer, home.admin.credential())?;
    assert!(lookup.verify(&answer, workshop.admin.credential()).is_err());

    let issuance = Id::new()?;
    let publish = |site: &Site, text: &[u8]| -> Result<_> {
        let mut client = site.client(&site.mira, &site.ids)?;
        client.define(Definition {
            collection: notes,
            schemas: vec![SCHEMA.into()],
            metadata: Default::default(),
        })?;
        let post = site.mira.sign(Record {
            item: friday,
            schema: SCHEMA.into(),
            revision: 1,
            content: Content::Value(text.to_vec()),
        })?;
        client.submit(1, post.clone())?;
        let role = site.mira.sign(Role {
            profile: profiles::IDS.into(),
            name: "Reader".into(),
            version: 1,
            permissions: vec![target.read(), target.subscribe()],
        })?;
        let grant = site.mira.sign(Grant {
            issuance,
            subject: jo.into(),
            network: site.admin.credential(),
            service: provider,
            profile: profiles::IDS.into(),
            scope: target.scope()?,
            rights: Rights::Role(role),
            through: u64::MAX,
        })?;
        Ok((post, grant))
    };
    let (book, personal) = publish(&home, b"private book")?;
    let (post, class) = publish(&workshop, b"field notes")?;
    let mut owner = home.client(&home.mira, &home.ids)?;
    let mut instructor = workshop.client(&workshop.mira, &workshop.ids)?;
    let personal_ref = owner.grant(target, personal.clone())?;
    let mut personal_reader = home.client(&home.jo, &home.ids)?;
    let mut student = workshop.client(&workshop.jo, &workshop.ids)?;
    assert_eq!(personal_reader.read(friday, SCHEMA)?.record, book);
    assert!(instructor.grant(target, personal).is_err());
    // Even the local owner's signature cannot install a Home grant.
    let mut wrong_pin = class.body.clone();
    wrong_pin.network = home.admin.credential();
    assert!(
        instructor
            .grant(target, workshop.mira.sign(wrong_pin)?)
            .is_err()
    );
    assert!(student.read(friday, SCHEMA).is_err());
    let class_ref = instructor.grant(target, class)?;
    let foreign = home.mira.sign(Revoke { grant: class_ref })?;
    assert!(instructor.withdraw(notes, foreign).is_err());
    let cursor = personal_reader.snapshot(target)?.cursor;
    assert!(student.poll(target, cursor).is_err());
    let class_cursor = student.snapshot(target)?.cursor;
    let decide = |revision, status| {
        workshop.directory.set_status(
            &workshop.admin,
            SubjectStatus {
                subject: jo,
                revision,
                status,
            },
        )
    };
    let mut prior = workshop.client(&workshop.jo, &workshop.ids)?;
    decide(1, Participation::Suspended)?;
    assert!(workshop.client(&workshop.jo, &workshop.ids).is_err());
    assert!(prior.poll(target, class_cursor).is_err());
    assert!(student.read(friday, SCHEMA).is_err());
    assert_eq!(personal_reader.read(friday, SCHEMA)?.record, book);
    let live = identity::collections::direct_grants(
        &root,
        workshop.ids.credential(),
        workshop.admin.credential(),
        jo,
    )?;
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].1.reference()?, class_ref);
    decide(2, Participation::Active)?;
    let mut student = workshop.client(&workshop.jo, &workshop.ids)?;
    assert_eq!(student.poll(target, class_cursor)?.cursor, class_cursor);
    owner.withdraw(
        notes,
        home.mira.sign(Revoke {
            grant: personal_ref,
        })?,
    )?;
    assert!(personal_reader.poll(target, cursor).is_err());
    assert_eq!(student.read(friday, SCHEMA)?.record, post);

    let next = Wallet::for_id(notes.subject)?;
    let change = KeyChange {
        network: home.admin.id(),
        previous: home.mira.credential(),
        next: next.credential(),
        expected_revision: 1,
    };
    let proof = ChangeProof {
        approval: home.mira.sign(change.clone())?,
        possession: next.sign(change)?,
    };
    assert!(
        workshop
            .directory
            .change(&workshop.admin, proof.clone())
            .is_err()
    );
    home.directory.change(&home.admin, proof)?;
    assert!(owner.read(friday, SCHEMA).is_err());
    assert_eq!(instructor.read(friday, SCHEMA)?.record, post);

    let source = home.directory.placement(notes.subject, notes.collection)?;
    let destination = Locator {
        ids: home.replacement.credential(),
        access_point: "replacement".into(),
    };
    let package = home
        .client(&next, &home.ids)?
        .export(notes, &source, Some(destination))?;
    home.directory
        .permit_lookup(&home.admin, Id::new()?, notes, home.replacement.id(), true)?;
    let new_ids = Collections::new(&root, &home.replacement, home.admin.credential());
    let handoff = new_ids.import(package, |q| {
        home.directory
            .answer_for(&home.admin, home.replacement.credential(), q)
    })?;
    assert!(
        workshop
            .directory
            .switch(&workshop.admin, handoff.clone())
            .is_err()
    );
    home.directory.switch(&home.admin, handoff)?;
    let moved = home.directory.placement(notes.subject, notes.collection)?;
    assert_eq!(moved.revision, 2);
    let backup = home
        .client(&next, &home.replacement)?
        .export(notes, &moved, None)?;
    assert_eq!(backup.records.len(), 1);
    assert_eq!(backup.records[0].record, book);
    assert_eq!(student.poll(target, class_cursor)?.cursor, class_cursor);
    assert_eq!(student.read(friday, SCHEMA)?.record, post);
    std::fs::remove_dir_all(&root)?;
    Ok(())
}
