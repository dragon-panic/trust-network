//! The producer uses Python and libsodium. Rust verifies the same signed bytes
//! as a reader who knows the workshop and the two accepting providers.
use serde::{Deserialize, Serialize};
use trust_network::{
    Address, Credential, Id, Result, Signed, Wallet,
    archive::Receipt,
    channel::{Definition, EVENT, Event, Kind, Secrets},
    channels::screening::{Consent, Release, Screening},
    group::{Action, Change},
    resources::{Content, Stored},
};

#[derive(Deserialize, Serialize)]
struct Vector {
    network: Credential,
    mira_ids: Credential,
    jo_ids: Credential,
    address: Address,
    definition: Signed<Definition>,
    secrets: Secrets,
    post: Stored,
    reply: Stored,
    withdrawal: Stored,
    attachment: Vec<u8>,
    classroom: Credential,
    nest: Signed<Change>,
    nested: Signed<Definition>,
    consent: Signed<Consent>,
    edition: Signed<trust_network::resources::Record>,
    receipt: Signed<Receipt>,
    material: Vec<u8>,
    objects: Vec<Vec<u8>>,
}

#[test]
fn screening_checks_the_author_term_material_graph_and_receipt() -> Result<()> {
    let v = example()?;
    let channel = v.definition.body.channel;
    let screening = Screening {
        release: Release {
            consent: v.consent,
            post: v.reply,
            edition: v.edition,
        },
        receipt: v.receipt,
    };
    let mut objects: std::collections::BTreeMap<_, _> = v
        .objects
        .into_iter()
        .map(|bytes| (Address::of(&bytes), bytes))
        .collect();
    let verify = |s: &Screening, at, material: &[u8], objects: &_| {
        s.verify_copy(channel, at, material, objects)
    };
    assert_eq!(
        verify(&screening, 199, &v.material, &objects)?,
        b"\x1a\x45\xdf\xa3binary probe"
    );
    assert!(verify(&screening, 200, &v.material, &objects).is_err());
    assert!(verify(&screening, 199, &v.attachment, &objects).is_err());
    let mut changed = screening.clone();
    changed.receipt.body.inventory.blocks.pop();
    assert!(verify(&changed, 199, &v.material, &objects).is_err());
    changed = screening.clone();
    changed.release.post = v.post;
    assert!(verify(&changed, 199, &v.material, &objects).is_err());
    changed = screening.clone();
    changed.release.edition.body.revision += 1;
    assert!(verify(&changed, 199, &v.material, &objects).is_err());
    changed = screening.clone();
    changed.release.consent.body.through += 1;
    assert!(verify(&changed, 199, &v.material, &objects).is_err());
    objects.insert(Address::of(&v.attachment), v.attachment);
    assert!(verify(&screening, 199, &v.material, &objects).is_err());
    objects.remove(&screening.receipt.body.inventory.blocks[0].hash);
    assert!(verify(&screening, 199, &v.material, &objects).is_err());
    Ok(())
}

#[test]
fn only_channel_readers_can_opt_in_to_local_group_paths() -> Result<()> {
    let v = example()?;
    v.nest.verify(v.classroom)?;
    let b = &v.nest.body;
    assert_eq!(b.group, v.classroom.id);
    assert_eq!(b.actor, b.group);
    assert_eq!(b.network, v.network);
    assert_eq!(b.provider, v.definition.body.provider);
    assert_eq!(
        b.action,
        Action::Nest {
            group: Id::from_bytes([16; 16]),
            enabled: true
        }
    );
    v.nested.verify(v.network)?;
    let before = &v.definition.body;
    let d = &v.nested.body;
    assert!(!before.readers.groups[0].nested);
    assert!(d.readers.groups[0].nested);
    assert_eq!(d.readers.groups[0].id, b.group);
    d.validate(Some(before))?;
    let mut other = d.clone();
    other.writers = d.readers.clone();
    assert!(other.validate(Some(before)).is_err());
    other = d.clone();
    other.observers = d.readers.clone();
    assert!(other.validate(Some(before)).is_err());
    other = d.clone();
    other.readers.groups[0].provider = v.jo_ids;
    assert!(other.validate(Some(before)).is_err());
    Ok(())
}

fn example() -> Result<Vector> {
    let bytes = include_bytes!("../../../interop/channels.json");
    let v: Vector = serde_json::from_slice(bytes)?;
    assert_eq!(serde_json::to_vec(&v)?, bytes.strip_suffix(b"\n").unwrap());
    Ok(v)
}

#[test]
fn independent_workshop_and_two_authors_agree_on_the_exact_post() -> Result<()> {
    let v = example()?;
    let d = &v.definition.body;
    v.definition.verify(v.network)?;
    d.validate(None)?;
    assert_eq!(d.channel.network, v.network);
    assert_eq!(d.channel.address()?, v.address);
    v.secrets.check(d)?;
    let key = &v.secrets.key;
    let mira = Id::from_bytes([4; 16]);
    let jo = Id::from_bytes([5; 16]);
    let post = Event::pin(&v.post.record)?;
    for (stored, provider, author, sequence, text) in [
        (&v.post, v.mira_ids, mira, 1, "Agua en la cocina."),
        (&v.reply, v.jo_ids, jo, 1, "¿Sigue lloviendo?"),
        (&v.withdrawal, v.mira_ids, mira, 2, ""),
    ] {
        let event = Event::decode(&stored.record)?;
        let h = event.header;
        assert_eq!(
            (h.channel, h.author, h.sequence),
            (d.channel, author, sequence)
        );
        assert_eq!(h.terms, v.definition.reference()?);
        assert_eq!(h.key, d.key);
        let exact = stored.verify(v.network, provider, h.item()?, EVENT)?;
        assert_eq!(exact.digest, Event::pin(&stored.record)?.digest);
        assert_eq!(event.open(key)?, text);
    }
    let original = Event::decode(&v.post.record)?;
    assert_eq!(original.attachment(key, &v.attachment)?, b"water\x00\xff");
    assert_eq!(
        original.header.kind,
        Kind::Post {
            work: Id::from_bytes([10; 16]),
            revision: 1,
            reply: None,
        }
    );
    let reply = Event::decode(&v.reply.record)?;
    assert_eq!(
        reply.header.kind,
        Kind::Post {
            work: Id::from_bytes([11; 16]),
            revision: 1,
            reply: Some(post),
        }
    );
    let withdrawal = Event::decode(&v.withdrawal.record)?;
    assert_eq!(withdrawal.header.kind, Kind::Withdraw(post));
    assert!(reply.header.attachment.is_none() && withdrawal.header.attachment.is_none());
    Ok(())
}

#[test]
fn independent_evidence_cannot_move_between_networks_sources_or_operations() -> Result<()> {
    let v = example()?;
    let other = Wallet::for_id(v.network.id)?.credential();
    let item = v.post.record.body.item;
    assert!(v.definition.verify(other).is_err());
    assert!(v.post.verify(other, v.mira_ids, item, EVENT).is_err());
    assert!(v.post.verify(v.network, v.jo_ids, item, EVENT).is_err());
    let mut changed = v.definition.clone();
    changed.body.writers.identities.push(v.jo_ids.id);
    assert!(changed.verify(v.network).is_err());
    let mut wrong = v.post.clone();
    wrong.receipt = v.withdrawal.receipt.clone();
    assert!(wrong.verify(v.network, v.mira_ids, item, EVENT).is_err());
    wrong = v.post.clone();
    wrong.lookup.nonce = v.withdrawal.lookup.nonce;
    assert!(wrong.verify(v.network, v.mira_ids, item, EVENT).is_err());
    let mut misplaced = v.post.record.clone();
    misplaced.body.item = v.withdrawal.record.body.item;
    assert!(Event::decode(&misplaced).is_err());
    let mut bytes = serde_json::to_value(&v.post.record)?;
    bytes["body"]["inline"]["length"] = 1.into();
    assert!(serde_json::from_value::<Signed<trust_network::resources::Record>>(bytes).is_err());
    Ok(())
}

#[test]
fn authenticated_bytes_bind_the_header_and_attachment_to_the_original_operation() -> Result<()> {
    let mut v = example()?;
    let key = &v.secrets.key;
    let original = Event::decode(&v.post.record)?;
    assert!(original.open(&[0; 32]).is_err());
    let mut forged = original.clone();
    forged.header.sequence += 1;
    assert!(forged.open(key).is_err());
    forged = original.clone();
    forged.header.operation = Event::pin(&v.reply.record)?.operation;
    assert!(forged.attachment(key, &v.attachment).is_err());
    forged = original.clone();
    forged.ciphertext[24] ^= 1;
    assert!(forged.open(key).is_err());
    v.attachment[24] ^= 1;
    assert!(original.attachment(key, &v.attachment).is_err());
    let mut withdrawal = Event::decode(&v.withdrawal.record)?;
    withdrawal.header.kind = Kind::Withdraw(Event::pin(&v.reply.record)?);
    let mut record = v.withdrawal.record;
    record.body.content = Content::Value(serde_json::to_vec(&withdrawal)?);
    assert!(Event::decode(&record).is_err());
    assert!(record.verify(record.issuer).is_err());
    Ok(())
}
