use super::*;
use serde_json::Value;
#[test]
fn kit_and_envelope_match_an_independent_implementation() -> Result<()> {
    let v: Value = serde_json::from_str(include_str!("../../../interop/kit.json"))?;
    let input = v["words"].as_str().unwrap();
    let entropy = decode(input.as_bytes())?;
    assert_eq!(&*encode(&entropy)?, input);
    assert!(decode(&input.as_bytes()[5..]).is_err());
    let card: Card = serde_json::from_value(v["card"].clone())?;
    let kit = card.unlock(&entropy)?;
    let p = &card.body.providers[0];
    let proof = kit.authority(p.route.body.service, p.agreement)?;
    assert_eq!(serde_json::to_value(proof.credential())?, v["credential"]);
    assert_ne!(
        kit.authority(p.route.body.service, Id::new()?)?
            .credential(),
        proof.credential()
    );
    let recipient = kit.recipient()?;
    assert_eq!(serde_json::to_value(recipient.public)?, v["public"]);
    let mut wire: Vec<u8> = serde_json::from_value(v["sealed"].clone())?;
    let aad = binding(p.route.body.service, p.agreement, 1, None)?;
    assert_eq!(&*open(&recipient, &aad, &wire)?, b"synthetic");
    assert!(open(&recipient, b"wrong", &wire).is_err());
    wire[90] ^= 1;
    assert!(open(&recipient, &aad, &wire).is_err());
    let mut bad = card.clone();
    bad.body.providers[0]
        .route
        .body
        .connection
        .endpoint
        .push('x');
    assert!(bad.unlock(&entropy).is_err());
    assert!(card.unlock(&[12; 24]).is_err());
    Ok(())
}
#[test]
fn ancestry_requires_a_contiguous_prefix_and_an_authenticated_floor() -> Result<()> {
    let signer = Wallet::new()?;
    let first = Bundle::build(&signer, vec![], vec![("a".into(), vec![1])])?;
    let floor = first.checkpoint(&signer)?;
    let second = Bundle::build(&signer, first.history()?, vec![("a".into(), vec![2])])?;
    let fork = Bundle::build(&signer, first.history()?, vec![("a".into(), vec![3])])?;
    let last = Bundle::build(&signer, second.history()?, vec![("a".into(), vec![4])])?;
    last.verify(&floor)?;
    assert!(first.verify(&last.checkpoint(&signer)?).is_err());
    assert!(last.verify(&fork.checkpoint(&signer)?).is_err());
    assert!(compatible(&last, &fork).is_err());
    compatible(&first, &last)?;
    let mut damaged = last;
    damaged.parts[0].1.push(10);
    assert!(damaged.verify(&floor).is_err());
    Ok(())
}
