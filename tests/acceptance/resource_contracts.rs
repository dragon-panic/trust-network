use super::World;
use anyhow::Result;
use cucumber::{given, then, when};
use serde::Deserialize;
use trust_network::{
    Address, Credential, Inventory, Signed, Statement,
    authorization::{Scope, ServiceProfile},
    resources::{Content, Item, Record},
};

#[derive(Deserialize)]
struct Examples {
    owner: Credential,
    host: Credential,
    printer: Credential,
    profile: Signed<ServiceProfile>,
    proof_scope: Scope,
    proof_item_scope: Scope,
    filing: Signed<Record>,
}

#[derive(Default)]
pub struct Case {
    examples: Option<Examples>,
    proof: Option<(Scope, Item)>,
    inventory: Option<Signed<Inventory>>,
}

#[given("the printer profile derives proof keys from raw bytes")]
fn printer(w: &mut World) -> Result<()> {
    let examples: Examples =
        serde_json::from_slice(include_bytes!("../../interop/identity_resources.json"))?;
    examples.profile.verify(examples.printer)?;
    examples.profile.body.validate()?;
    w.contracts.examples = Some(examples);
    Ok(())
}

#[when(expr = "the SDK and an independent client address the eleven bytes of {string}")]
fn address(w: &mut World, input: String) -> Result<()> {
    assert_eq!(input.len(), 11);
    let output = std::process::Command::new("python3")
        .args(["interop/identity_resources.py", &input])
        .output()?;
    assert!(output.status.success());
    let python: Examples = serde_json::from_slice(&output.stdout)?;
    let examples = w.contracts.examples.as_ref().unwrap();
    let scope = examples.profile.body.resources[0].raw_scope(input.as_bytes())?;
    let Scope::Reference(_, key) = &scope else {
        unreachable!()
    };
    let item = examples.filing.body.item.collection.item(*key);
    w.contracts.proof = Some((scope, item));
    assert_eq!(examples.profile, python.profile);
    w.contracts.examples = Some(python);
    Ok(())
}

#[then("both derive the same key and item scope")]
fn agree(w: &mut World) -> Result<()> {
    let (scope, item) = w.contracts.proof.as_ref().unwrap();
    let python = w.contracts.examples.as_ref().unwrap();
    assert_eq!(scope, &python.proof_scope);
    assert_eq!(item.scope()?, python.proof_item_scope);
    Ok(())
}

#[then("a key derived from the quoted JSON string falls outside that scope")]
fn quoted(w: &mut World) -> Result<()> {
    let (scope, item) = w.contracts.proof.as_ref().unwrap();
    let quoted = Address::of(&serde_json::to_vec("first proof")?);
    assert_ne!(scope, &Scope::Reference("Proof".into(), quoted));
    assert_ne!(item.scope()?, item.collection.item(quoted).scope()?);
    Ok(())
}

#[given("an archive signed an inventory and Mira signed a record containing it")]
fn filed(w: &mut World) -> Result<()> {
    w.contracts.examples = Some(serde_json::from_slice(include_bytes!(
        "../../interop/identity_resources.json"
    ))?);
    Ok(())
}

#[when("a reader opens the record at its signed address")]
fn open(w: &mut World) -> Result<()> {
    let e = w.contracts.examples.as_ref().unwrap();
    Record::verify(&e.filing, e.owner, e.filing.body.item, Inventory::SCHEMA)?;
    let Content::Value(bytes) = &e.filing.body.content else {
        panic!("expected an inventory")
    };
    w.contracts.inventory = Some(serde_json::from_slice(bytes)?);
    Ok(())
}

#[then("the reader verifies Mira's filing and the archive's inventory separately")]
fn issuers(w: &mut World) -> Result<()> {
    let e = w.contracts.examples.as_ref().unwrap();
    let receipt = w.contracts.inventory.as_ref().unwrap();
    receipt.verify(e.host)?;
    assert_eq!(receipt.body.inventory.customer, e.owner.id);
    assert_eq!(receipt.reference()?, e.filing.body.item.key);
    assert!(receipt.verify(e.owner).is_err());
    assert!(e.filing.verify(e.host).is_err());
    Ok(())
}

#[then("changing the record key or schema invalidates Mira's signature")]
fn altered(w: &mut World) {
    let e = w.contracts.examples.as_ref().unwrap();
    let mut wrong_key = e.filing.clone();
    wrong_key.body.item.key = Address::of(b"unrelated");
    assert!(wrong_key.verify(e.owner).is_err());
    let mut wrong_schema = e.filing.clone();
    wrong_schema.body.schema = "cas/retention/2".into();
    assert!(wrong_schema.verify(e.owner).is_err());
}
