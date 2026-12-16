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
