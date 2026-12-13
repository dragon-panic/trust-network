use serde::Deserialize;
use trust_network::{
    Address, Id, Result, Signed, Wallet,
    resources::{
        Collection, Content, MAX_VALUE_BYTES, Record,
        private::{self, SCHEMA},
    },
};

#[derive(Deserialize)]
struct Example {
    key: [u8; 32],
    record: Signed<Record>,
}

#[test]
fn python_signature_and_private_plaintext_verify() -> Result<()> {
    let Example { key, record } =
        serde_json::from_str(include_str!("../../interop/private_envelope.json"))?;
    let item = record.body.item;
    Record::verify(&record, record.issuer, item, SCHEMA)?;
    assert_eq!(private::version(&record.body)?, 7);
    let opened = private::decrypt(&key, &record.body, "personal/note/1")?;
    assert_eq!(opened, b"apricot");
    assert!(private::decrypt(&key, &record.body, "different/1").is_err());
    Ok(())
}

#[test]
fn context_key_and_ciphertext_are_authenticated_even_if_resigned() -> Result<()> {
    let owner = Wallet::new()?;
    let item = Collection {
        subject: owner.id(),
        collection: Id::new()?,
    }
    .item(Address::of(b"opaque"));
    let key = [91; 32];
    let create = || private::encrypt(&key, 3, item, 7, "note/1", b"last weekend");
    let original = create()?;
    assert_ne!(original, create()?);
    assert_eq!(original.content.links().count(), 0);
    assert!(private::decrypt(&[1; 32], &original, "note/1").is_err());
    for change in 0..9 {
        let mut r = original.clone();
        let Content::Value(v) = &mut r.content else {
            panic!()
        };
        match change {
            0 => r.item.key = Address::of(b"other"),
            1 => r.item.collection.collection = Id::new()?,
            2 => r.revision += 1,
            3 => v[3] += 1,
            4 => v[6] ^= 1,
            5 => v[30] ^= 1,
            6 => v.truncate(v.len() - 1),
            7 => r.schema = "tn/private/2".into(),
            _ => r.item.collection.subject = Id::new()?,
        }
        assert!(private::decrypt(&key, &r, "note/1").is_err());
    }
    let exact = vec![0; MAX_VALUE_BYTES - 45 - "note/1".len()];
    let encrypt = |data: &[u8]| private::encrypt(&key, 3, item, 0, "note/1", data);
    let record = encrypt(&exact)?;
    assert_eq!(private::decrypt(&key, &record, "note/1")?, exact);
    assert!(encrypt(&vec![0; exact.len() + 1]).is_err());
    assert!(private::encrypt(&key, 0, item, 0, "note/1", b"").is_err());
    assert!(private::encrypt(&key, 1, item, u64::MAX, "note/1", b"").is_err());
    Ok(())
}

#[test]
fn rollover_authenticates_the_source_and_rebinds_the_live_value() -> Result<()> {
    let old = Collection {
        subject: Id::new()?,
        collection: Id::new()?,
    };
    let new = Collection {
        collection: Id::new()?,
        ..old
    };
    let id = Address::of(b"opaque item");
    let record = private::encrypt(&[28; 32], 2, old.item(id), 7, "note/1", b"orchard")?;
    let copy = |source, item, schema| private::copy_value(source, &record, &[99; 32], item, schema);
    assert!(copy(&[27; 32], new.item(id), None).is_err());
    assert!(copy(&[28; 32], old.item(id), None).is_err());
    assert!(copy(&[28; 32], new.item(id), Some("tn/password/1")).is_err());
    assert!(copy(&[28; 32], new.item(Address::of(b"substitute")), None).is_err());
    let next = copy(&[28; 32], new.item(id), None)?;
    assert_eq!(next.revision, 1);
    assert_eq!(private::version(&next)?, 1);
    assert_eq!(private::decrypt(&[99; 32], &next, "note/1")?, b"orchard");
    assert!(private::decrypt(&[28; 32], &next, "note/1").is_err());
    Ok(())
}
