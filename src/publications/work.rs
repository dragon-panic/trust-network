//! Individually addressed works. The schema selects a rendition, while
//! revision identity and byte verification use the ordinary resource record.
use super::*;

pub const COLLECTION: &str = "tn-works";
pub const POST: &str = "tn/work/post/1";
pub const MARKDOWN: &str = "tn/work/markdown/1";
pub const JPEG: &str = "tn/work/jpeg/1";
pub const PNG: &str = "tn/work/png/1";
pub const WEBM: &str = "tn/work/webm/1";
pub const FILE: &str = "tn/work/file/1";
pub const SCHEMAS: &[&str] = &[POST, MARKDOWN, JPEG, PNG, WEBM, FILE];

pub fn item(selection: Item, entry: &str, name: &str) -> Result<Item> {
    ensure!(
        relation_name(entry) && relation_name(name),
        "invalid entry or reference"
    );
    let key = Address::of(&serde_json::to_vec(&("tn/work/1", selection, entry, name))?);
    Ok(Collection::named(selection.collection.subject, COLLECTION).item(key))
}

pub fn prepare(item: Item, expected: u64, schema: &str, bytes: Vec<u8>) -> Result<Draft> {
    check_bytes(schema, &bytes)?;
    let revision = expected.checked_add(1).context("work revision overflow")?;
    let (content, stream) = if schema == POST {
        (Content::Value(bytes), None)
    } else {
        (Content::Data(Payload::of(&bytes)), Some(bytes))
    };
    Ok(Draft {
        record: Record {
            item,
            revision,
            schema: schema.into(),
            content,
        },
        stream,
    })
}

pub(super) fn check_bytes(schema: &str, bytes: &[u8]) -> Result<()> {
    ensure!(SCHEMAS.contains(&schema), "unknown work type");
    if matches!(schema, POST | MARKDOWN) {
        if schema == POST {
            ensure!(bytes.len() <= MAX_VALUE_BYTES, "post too large");
        }
        ensure!(!std::str::from_utf8(bytes)?.trim().is_empty(), "empty text");
    }
    Ok(())
}

/// Return the committed size before requesting any public blocks.
pub fn size(record: &Record) -> Result<u64> {
    match (&record.content, record.schema.as_str()) {
        (Content::Value(bytes), POST) => {
            check_bytes(POST, bytes)?;
            Ok(bytes.len() as u64)
        }
        (Content::MerkleV1 { payload, .. }, schema)
            if schema != POST && SCHEMAS.contains(&schema) =>
        {
            Ok(payload.length)
        }
        _ => anyhow::bail!("wrong work encoding"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_selected_slot_and_publication_determine_the_work_address() -> Result<()> {
        let collection = Collection::named(Id::new()?, HOME);
        let feed = collection.item(Address::of(b"home"));
        let work = item(feed, "doors", "notice")?;
        assert_eq!(
            work.collection,
            Collection::named(collection.subject, COLLECTION)
        );
        let other = Collection::named(collection.subject, "playlist").item(feed.key);
        assert_ne!(item(other, "doors", "notice")?, work);
        let first = prepare(work, 0, POST, b"north".to_vec())?;
        let corrected = prepare(work, 1, POST, b"south".to_vec())?;
        assert_eq!(first.record.item, corrected.record.item);
        assert_eq!(corrected.record.revision, 2);
        assert_ne!(item(feed, "doors", "photo")?, work);
        assert_ne!(item(feed, "doors-2", "notice")?, work);
        assert_ne!(
            item(collection.item(Address::of(b"other")), "doors", "notice")?,
            work
        );
        assert!(item(feed, "doors", "").is_err());
        assert!(prepare(work, 0, POST, vec![0xff]).is_err());
        assert!(prepare(work, 0, POST, vec![b'a'; MAX_VALUE_BYTES + 1]).is_err());
        assert!(prepare(work, 0, MARKDOWN, vec![0xff]).is_err());
        assert_eq!(prepare(work, 0, FILE, vec![0xff])?.stream.unwrap(), [0xff]);
        Ok(())
    }
}
