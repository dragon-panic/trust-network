#[path = "archive_range/retries.rs"]
mod retries;
#[path = "archive_range/seed.rs"]
mod seed;
use anyhow::Result;
use std::collections::BTreeMap;
use trust_tests::{
    crypto::Address,
    objects::{BLOCK, MAX_FILE, ObjectReader, pack},
};

#[test]
fn range_plan_matches_fetches_after_seeking_back_across_the_cached_chunk() -> Result<()> {
    let source: Vec<_> = (0..3 * BLOCK).map(|i| (i % 251) as u8).collect();
    let (share, parcel) = pack(&source)?;
    let blocks: BTreeMap<_, _> = parcel
        .blocks
        .into_iter()
        .map(|b| (Address::of(&b), b))
        .collect();
    let mut reader = ObjectReader::open(&share, MAX_FILE, |addr| Ok(blocks[&addr].clone()))?;
    for range in [
        BLOCK..BLOCK + 1,
        0..2 * BLOCK,
        2 * BLOCK - 1..3 * BLOCK,
        33..33,
    ] {
        let planned = reader.needed(range.clone())?;
        let mut fetched = vec![];
        let bytes = reader.read(range.clone(), |addr| {
            fetched.push(addr);
            Ok(blocks[&addr].clone())
        })?;
        assert_eq!(fetched, planned);
        assert_eq!(bytes, source[range]);
    }
    assert!(reader.needed(0..source.len() + 1).is_err());
    Ok(())
}
