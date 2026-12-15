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
    let wire: Vec<u8> = serde_json::from_value(v["sealed"].clone())?;
    let aad = binding(p.route.body.service, p.agreement, 1, None)?;
    let bundle: Bundle = serde_json::from_slice(&open(&recipient, &aad, &wire)?)?;
    bundle.verify(&card.body.minimum)?;
    let cutoff: operator::Operator = serde_json::from_slice(&bundle.parts[0].1)?;
    cutoff.verify(Some(&operator::Files::new()))?;
    let different = binding(card.body.signer, p.agreement, 1, None)?;
    assert!(open(&recipient, &different, &wire).is_err());
    let different = binding(
        p.route.body.service,
        p.agreement,
        2,
        Some(Address::of(&wire)),
    )?;
    assert!(open(&recipient, &different, &wire).is_err());
    assert_ne!(
        kit.authority(card.body.signer, p.agreement)?.credential(),
        proof.credential()
    );
    assert!(open(&recipient, b"wrong", &wire).is_err());
    let wire: Vec<u8> = serde_json::from_value(v["damaged_copy"].clone())?;
    assert!(open(&recipient, &aad, &wire).is_err());
    let bad: Card = serde_json::from_value(v["damaged_card"].clone())?;
    assert!(bad.unlock(&entropy).is_err());
    let missing: Card = serde_json::from_value(v["unavailable"].clone())?;
    missing.unlock(&entropy)?;
    let connection = &missing.body.providers[0].route.body.connection;
    assert!(
        connection
            .local_path()
            .unwrap_err()
            .to_string()
            .contains("unavailable/1")
    );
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

#[test]
fn independent_history_has_room_for_streams_without_enlarging_provider_envelopes()
-> anyhow::Result<()> {
    let key = crypto::EphemeralKey::from_seed(&[81; 32])?;
    let history = vec![0x41; 17 * 1024 * 1024];
    assert!(crate::seal(&key.public, b"copy", &history).is_err());
    let sealed = crate::seal_history(&key.public, b"history", &history)?;
    assert!(crate::open(&key, b"history", &sealed).is_err());
    assert!(crate::open_history(&key, b"wrong", &sealed).is_err());
    assert_eq!(
        crate::open_history(&key, b"history", &sealed)?.as_slice(),
        history
    );
    Ok(())
}
