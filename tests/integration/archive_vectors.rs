use anyhow::Result;
use serde::Deserialize;
use trust_tests::{
    archive::Inventory,
    circuit::Connect,
    crypto::{Address, Credential, Signed},
};

#[derive(Deserialize)]
struct Vectors {
    actor: Credential,
    host: Credential,
    introduction: Signed<Connect>,
    introduction_reference: Address,
    inventory: Signed<Inventory>,
    inventory_reference: Address,
}

#[test]
fn python_and_rust_agree_on_signed_fields_and_references() -> Result<()> {
    let mut v: Vectors = serde_json::from_str(include_str!("../../interop/vectors.json"))?;
    v.introduction.verify(v.actor)?;
    v.inventory.verify(v.host)?;
    assert_eq!(v.introduction.body.service, v.host);
    assert_eq!(v.inventory.body.inventory.customer, v.actor.id);
    assert_eq!(v.introduction.reference()?, v.introduction_reference);
    assert_eq!(v.inventory.reference()?, v.inventory_reference);
    v.inventory.body.bytes += 1;
    assert!(v.inventory.verify(v.host).is_err());
    Ok(())
}
