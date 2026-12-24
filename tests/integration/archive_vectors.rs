use anyhow::Result;
use serde::Deserialize;
use trust_tests::{
    archive::{DeliveryQuote, Inventory, Supply},
    circuit::Connect,
    crypto::{Address, Credential, Signed},
};

#[derive(Deserialize)]
struct Vectors {
    actor: Credential,
    host: Credential,
    introduction: Signed<Connect>,
    introduction_reference: Address,
    delivery: Signed<DeliveryQuote>,
    delivery_reference: Address,
    inventory: Signed<Inventory>,
    inventory_reference: Address,
}

#[test]
fn python_and_rust_agree_on_signed_fields_and_references() -> Result<()> {
    let mut v: Vectors = serde_json::from_str(include_str!("../../interop/vectors.json"))?;
    v.introduction.verify(v.actor)?;
    v.inventory.verify(v.host)?;
    assert_eq!(
        v.introduction.body.service_profile,
        trust_network::profiles::ARCHIVE
    );
    v.delivery.verify(v.host)?;
    assert_eq!(v.delivery.reference()?, v.delivery_reference);
    assert_eq!(v.delivery.body.supply, Supply::OnDemand);
    v.delivery.body.supply = Supply::Stock;
    assert!(v.delivery.verify(v.host).is_err());
    assert_eq!(v.introduction.body.service, v.host);
    assert_eq!(v.inventory.body.inventory.customer, v.actor.id);
    assert_eq!(v.introduction.reference()?, v.introduction_reference);
    v.introduction.body.network.key[0] ^= 1;
    assert!(v.introduction.verify(v.actor).is_err());
    assert_eq!(v.inventory.reference()?, v.inventory_reference);
    v.inventory.body.bytes += 1;
    assert!(v.inventory.verify(v.host).is_err());
    Ok(())
}

#[test]
fn group_addresses_and_mask_order_match_python() -> Result<()> {
    use trust_network::archive::{Coverage, Group};
    #[derive(Deserialize)]
    struct Case {
        width: u8,
        positions: Vec<u8>,
        held: Vec<u8>,
        key: String,
        mask: Vec<u8>,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!("../../interop/archive_groups.json"))?;
    for case in cases {
        let hashes = case
            .positions
            .iter()
            .map(|&i| Address::of(&[i]))
            .collect::<Vec<_>>();
        let mut group = Group::new(case.width, &hashes)?;
        assert_eq!(group.id.to_string(), case.key);
        let mut ad = Coverage::new(&group, Address::of(b"terms"), |h| {
            case.held.iter().any(|&i| Address::of(&[i]) == h)
        })?;
        assert_eq!(ad.mask, case.mask);
        if hashes.len() < usize::from(case.width) {
            ad.mask[0] |= 8;
            assert!(ad.check(&group).is_err());
        }
        ad.mask.pop();
        assert!(ad.check(&group).is_err());
        group.hashes.swap(0, 1);
        assert!(group.check().is_err());
        assert!(Group::new(case.width, &[]).is_err());
        assert!(Group::new(case.width, &vec![hashes[0]; usize::from(case.width) + 1]).is_err());
        assert!(Group::new(31, &hashes).is_err());
    }
    Ok(())
}

#[test]
fn python_payment_chain_binds_both_parties_and_every_reference() -> Result<()> {
    use trust_network::archive::paid::{Accounts, Claim, Settlement};
    let (pins, mut claim, mut settlement): (Accounts, Claim, Settlement) =
        serde_json::from_str(include_str!("../../interop/archive_trade.json"))?;
    settlement.check(pins, &claim)?;
    let original = claim.clone();
    claim.ack.body.item.bytes += 1;
    assert!(settlement.check(pins, &claim).is_err());
    claim = original.clone();
    claim.dispatch.body.order = claim.funded.request.body.session;
    assert!(settlement.check(pins, &claim).is_err());
    settlement.posting.body.paid += 1;
    assert!(settlement.check(pins, &original).is_err());
    Ok(())
}

#[test]
fn scoped_tracker_records_and_notices_match_python() -> Result<()> {
    use trust_network::{
        Id,
        archive::availability_key,
        directory::{Busy, Record, tracker_key},
    };
    let (listing, notice): (Signed<Record>, Signed<Busy>) =
        serde_json::from_str(include_str!("../../interop/archive_trackers.json"))?;
    let hash = availability_key(Address::of(b"ciphertext"));
    let key = tracker_key(notice.issuer.id, hash);
    let network = listing.body.network;
    Record::verify(&listing, network, key, listing.issuer, 12)?;
    assert_eq!(listing.body.id, Id::for_obligation(key));
    let check = |scope, now| Busy::check(&notice, notice.issuer, network, scope, now);
    check(Some(key), 12)?;
    assert!(check(None, 13).is_err());
    assert!(check(Some(key), 22).is_err());
    assert!(check(Some(tracker_key(listing.issuer.id, hash)), 13).is_err());
    assert!(Busy::check(&notice, listing.issuer, network, Some(key), 13).is_err());
    Ok(())
}

#[test]
fn signed_resource_masks_match_independent_range_boundaries() -> Result<()> {
    use trust_network::{
        Id,
        archive::{ResourceMask, resource_key},
        directory::{Record, tracker_key},
    };
    let cases: Vec<Signed<Record>> =
        serde_json::from_str(include_str!("../../interop/archive_resources.json"))?;
    let primary: Id = "11111111-1111-1111-1111-111111111111".parse()?;
    let key = tracker_key(primary, resource_key(Address::of(b"ciphertext root")));
    for record in cases {
        Record::verify(&record, record.body.network, key, record.issuer, 11)?;
        let mask: ResourceMask = serde_json::from_slice(record.body.value.as_ref().unwrap())?;
        let held = (0..mask.layout.blocks).filter(|i| i % 5 != 2 || *i < 128);
        let actual = ResourceMask::new(mask.layout, Address::of(b"offer"), held)?.unwrap();
        assert_eq!(mask, actual);
        assert_eq!(record.body.value, Some(serde_json::to_vec(&actual)?));
    }
    Ok(())
}

#[test]
fn python_merkle_editions_verify_offline_with_repeated_pages_and_leaves() -> Result<()> {
    use std::collections::BTreeMap;
    use trust_network::{
        cas::merkle::Node,
        data::Edition,
        resources::{Content, Record},
    };
    #[derive(Deserialize)]
    struct Case {
        record: Signed<Record>,
        reference: Address,
    }
    #[derive(Deserialize)]
    struct Fixture {
        objects: BTreeMap<String, String>,
        cases: Vec<Case>,
        listing: Signed<trust_network::directory::Record>,
        joined: serde_json::Value,
    }
    let fixture: Fixture = serde_json::from_str(include_str!("../../interop/merkle.json"))?;
    let mut objects = BTreeMap::new();
    for (key, hex) in fixture.objects {
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
            .collect::<Result<Vec<_>, _>>()?;
        let hash = Address::of(&bytes);
        assert_eq!(hash.to_string(), key);
        objects.insert(hash, bytes);
    }
    let grant: trust_network::cas::merkle::Material =
        serde_json::from_value(fixture.joined.clone())?;
    let length = 4051 * 62 + 3;
    let mut tail = Vec::new();
    grant.read(
        length,
        length - 3..length,
        |h| Ok(objects[&h].clone()),
        &mut tail,
    )?;
    assert_eq!(tail, b".!!");
    let mut changed = fixture.joined;
    let spans = &mut changed["boundaries"][0]["lengths"];
    spans[0] = 2.into();
    spans[1] = (length - 3).into();
    let bad: trust_network::cas::merkle::Material = serde_json::from_value(changed)?;
    assert!(
        bad.read(
            length,
            1..2,
            |h| {
                assert_eq!(h, grant.root);
                Ok(objects[&h].clone())
            },
            std::io::sink()
        )
        .is_err()
    );
    let counts = [0, 1, 63, 64, 65, 4095, 4096, 4097];
    assert_eq!(fixture.cases.len(), counts.len());
    let mut prior = None;
    let owner = fixture.cases[0].record.issuer;
    for (count, case) in counts.into_iter().zip(fixture.cases) {
        let mut record = case.record;
        let pin = Record::verify(&record, owner, record.body.item, "sample/data/1")?;
        assert_eq!(pin.digest, case.reference);
        let Content::MerkleV1 {
            root,
            payload,
            previous,
        } = record.body.content
        else {
            panic!()
        };
        assert_eq!(previous, prior);
        prior = Some(case.reference);
        let node = Node::root(root, &objects[&root])?;
        assert_eq!(node.positions(), count);
        if count == 4097 {
            use trust_network::{
                Id,
                archive::{RootOffer, merkle_key},
                directory,
            };
            let primary: Id = "11111111-1111-1111-1111-111111111111".parse()?;
            let lookup = directory::tracker_key(primary, merkle_key(root));
            let listing = &fixture.listing;
            directory::Record::verify(listing, listing.body.network, lookup, listing.issuer, 12)?;
            assert_eq!(listing.body.id, Id::for_obligation(lookup));
            let value = listing.body.value.as_ref().unwrap();
            let offer: RootOffer = serde_json::from_slice(value)?;
            assert_eq!(serde_json::to_vec(&offer)?, *value);
            let RootOffer::MerkleV1(mask) = offer;
            assert_eq!(mask.offer, Address::of(b"offer"));
            assert!(mask.entire(&node)?);
        }
        assert_eq!(node.encode(), objects[&root]);
        let material = serde_json::to_vec(
            &serde_json::json!({"root":root,"key":(0..32).collect::<Vec<_>>()}),
        )?;
        let mut edition = Edition::open(&pin, &record, owner, &material)?;
        let fetch = |hash| Ok(objects[&hash].clone());
        let stats = edition.copy(fetch, std::io::sink())?;
        assert!(edition.verified());
        assert_eq!(stats.data_blocks, u64::from(count));
        assert_eq!(edition.progress(), payload.length);
        if count > 1 {
            let mut tail = vec![];
            edition.range(payload.length - 2..payload.length, fetch, &mut tail)?;
            assert_eq!(tail, b".!");
            assert!(!edition.verified());
        }
        if let Content::MerkleV1 { root, .. } = &mut record.body.content {
            *root = Address::of(b"another root");
        }
        assert!(record.verify(owner).is_err());
        assert!(Edition::open(&pin, &record, owner, &material).is_err());
    }
    Ok(())
}

#[test]
fn authenticated_blocks_do_not_prove_the_signed_payload_digest() -> Result<()> {
    use trust_network::{
        Wallet,
        cas::{Mode, merkle},
        data::{Edition, reader_material},
        resources::{Collection, Content, Payload, Record},
    };
    let publisher = Wallet::new()?;
    let mut objects = std::collections::BTreeMap::new();
    let (share, _) = merkle::pack(&b"abc"[..], 3, Mode::Small, |hash, bytes| {
        objects.insert(hash, bytes.to_vec());
        Ok(())
    })?;
    let item = Collection::named(publisher.id(), "sample").item(Address::of(b"entry"));
    let owner = publisher.credential();
    let record = publisher.sign(Record {
        item,
        schema: "sample/data/1".into(),
        revision: 1,
        content: Content::MerkleV1 {
            payload: Payload::of(b"abd"),
            root: share.root,
            previous: None,
        },
    })?;
    let pin = Record::verify(&record, owner, item, "sample/data/1")?;
    let mut edition = Edition::open(&pin, &record, owner, &reader_material(&share)?)?;
    let fetch = |hash| Ok(objects[&hash].clone());
    let mut prefix = vec![];
    edition.range(0..2, fetch, &mut prefix)?;
    assert_eq!(prefix, b"ab");
    assert!(!edition.verified());
    let error = edition.copy(fetch, std::io::sink()).err().unwrap();
    assert!(error.to_string().contains("payload digest mismatch"));
    assert!(!edition.verified());
    Ok(())
}

#[test]
fn graph_inventory_and_claims_match_independent_signatures() -> Result<()> {
    use trust_network::archive::{
        graph::Claim,
        paid::{Accounts, Settlement},
    };
    let cases: Vec<(Accounts, Claim, Settlement)> =
        serde_json::from_str(include_str!("../../interop/graph_orders.json"))?;
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../interop/merkle.json"))?;
    assert_eq!(cases.len(), 3);
    for (pins, mut claim, settlement) in cases {
        let quote = &claim.funded.approval.body.0.body;
        let verified = quote.request.verify(|h| {
            let hex = fixture["objects"][h.to_string()].as_str().unwrap();
            Ok((0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()?)
        })?;
        assert_eq!(verified.inventory, quote.inventory);
        assert_eq!(verified.inventory.leaves, 2);
        claim.check(pins, &settlement)?;
        claim.funded.approval.body.0.body.request.ceiling += 1;
        assert!(claim.check(pins, &settlement).is_err());
    }
    Ok(())
}
