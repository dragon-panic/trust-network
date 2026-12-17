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
