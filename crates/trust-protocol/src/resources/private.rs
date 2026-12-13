//! Private values use the same addresses, signatures and receipts as ordinary records.
//! Verify placement and acceptance with Stored::verify_at before decrypting.
use super::{Content, Item, MAX_VALUE_BYTES, Record, versioned};
use anyhow::{Context, Result, ensure};
use crypto::aead;

pub const SCHEMA: &str = "tn/private/1";
pub const OVERHEAD: usize = 45;

fn context(item: Item, expected: u64, version: u32) -> Result<Vec<u8>> {
    ensure!(version > 0, "zero key version");
    Ok(serde_json::to_vec(&(SCHEMA, item, expected, version))?)
}

/// Prepare a value for owner signature. Generate a fresh key per collection version.
pub fn encrypt(
    key: &[u8; 32],
    version: u32,
    item: Item,
    expected: u64,
    schema: &str,
    value: &[u8],
) -> Result<Record> {
    ensure!(versioned(schema), "invalid inner schema");
    ensure!(
        value.len() <= MAX_VALUE_BYTES - OVERHEAD - schema.len(),
        "private value too large"
    );
    let revision = expected.checked_add(1).context("revision exhausted")?;
    let ad = context(item, expected, version)?;
    let mut message = Vec::with_capacity(1 + schema.len() + value.len());
    message.push(schema.len() as u8);
    message.extend_from_slice(schema.as_bytes());
    message.extend_from_slice(value);
    let mut bytes = version.to_be_bytes().to_vec();
    let sealed = aead::seal(key, &ad, &message);
    crypto::wipe(&mut message);
    bytes.extend_from_slice(&sealed?);
    Ok(Record {
        item,
        schema: SCHEMA.into(),
        revision,
        content: Content::Value(bytes),
    })
}

fn envelope(record: &Record) -> Result<&[u8]> {
    let Content::Value(bytes) = &record.content else {
        anyhow::bail!("expected private value")
    };
    ensure!(
        record.schema == SCHEMA
            && (OVERHEAD..=MAX_VALUE_BYTES).contains(&bytes.len())
            && record.revision > 0,
        "invalid private value"
    );
    Ok(bytes)
}
/// Unauthenticated header used only to select the candidate key.
pub fn version(record: &Record) -> Result<u32> {
    let v = u32::from_be_bytes(envelope(record)?[..4].try_into()?);
    ensure!(v != 0, "zero key version");
    Ok(v)
}

/// Authenticate the inner schema and all stable address fields. The caller
/// must validate the payload under that schema and check revision freshness.
pub fn decrypt(key: &[u8; 32], record: &Record, schema: &str) -> Result<Vec<u8>> {
    ensure!(versioned(schema), "invalid inner schema");
    let bytes = envelope(record)?;
    let ad = context(record.item, record.revision - 1, version(record)?)?;
    let mut msg = aead::open(key, &ad, &bytes[4..])?;
    let value = if msg[0] as usize == schema.len() && msg[1..].starts_with(schema.as_bytes()) {
        Some(msg[1 + schema.len()..].to_vec())
    } else {
        None
    };
    crypto::wipe(&mut msg);
    value.context("wrong private schema")
}

/// Rebind a live value to a fresh collection and key without exposing its
/// private schema to the client. The caller verifies the source evidence.
pub fn copy_value(
    source: &[u8; 32],
    record: &Record,
    target: &[u8; 32],
    item: Item,
    schema: Option<&str>,
) -> Result<Record> {
    ensure!(
        item.key == record.item.key && item.collection != record.item.collection,
        "expected a replacement collection"
    );
    let bytes = envelope(record)?;
    let ad = context(record.item, record.revision - 1, version(record)?)?;
    let mut msg = aead::open(source, &ad, &bytes[4..])?;
    let result = (|| {
        let end = 1 + msg[0] as usize;
        let inner = std::str::from_utf8(msg.get(1..end).context("invalid schema length")?)?;
        ensure!(
            versioned(inner) && schema.is_none_or(|s| s == inner),
            "wrong private schema"
        );
        encrypt(target, 1, item, 0, inner, &msg[end..])
    })();
    crypto::wipe(&mut msg);
    result
}
