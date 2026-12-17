use super::*;
use std::{collections::BTreeMap, io};

fn build(bytes: &[u8], mode: Mode) -> Result<(Share, BTreeMap<Address, Vec<u8>>)> {
    let mut objects = BTreeMap::new();
    let (share, stats) = pack(bytes, bytes.len() as u64, mode, |hash, object| {
        assert_eq!(hash, Address::of(object));
        objects.insert(hash, object.to_vec());
        Ok(())
    })?;
    assert_eq!(stats.spooled_index_bytes, 0);
    assert_eq!(
        stats.data_blocks,
        bytes.len().div_ceil(mode.capacity()) as u64
    );
    assert_eq!(stats.index_blocks + stats.data_blocks, objects.len() as u64);
    Ok((share, objects))
}

#[test]
fn left_packed_levels_and_boundary_reads() -> Result<()> {
    for (count, height, nodes) in [
        (0, 0, 1),
        (1, 0, 1),
        (63, 0, 1),
        (64, 0, 1),
        (65, 1, 3),
        (4095, 1, 65),
        (4096, 1, 65),
        (4097, 2, 68),
    ] {
        let mode = Mode::Small;
        let size = mode.capacity();
        let len = (count * size).saturating_sub(size - 1);
        let bytes = (0..251u8).cycle().take(len).collect::<Vec<_>>();
        let (share, objects) = build(&bytes, mode)?;
        let root = Node::root(share.root, &objects[&share.root])?;
        assert_eq!((root.positions() as usize, root.height()), (count, height));
        if count == 4097 {
            assert_eq!(root.children()[0].positions, 4096);
            assert_eq!(root.children()[1].positions, 1);
        }
        if count == 1 {
            assert_eq!(objects[&share.root].len(), 44);
            assert_eq!(objects[&root.children()[0].hash].len(), 4096);
        }
        let fetch = |hash| Ok(objects[&hash].clone());
        let mut full = Vec::new();
        let stats = read(&share, len as u64, 0..len as u64, fetch, &mut full)?;
        assert_eq!(stats.index_blocks, nodes);
        assert_eq!(full, bytes);
        for cut in [0, size, size * 64, size * 4096, len] {
            if cut > len {
                continue;
            }
            let range = cut.saturating_sub(1)..len.min(cut + 1);
            let mut part = Vec::new();
            read(
                &share,
                len as u64,
                range.start as u64..range.end as u64,
                fetch,
                &mut part,
            )?;
            assert_eq!(part, bytes[range]);
        }
    }
    Ok(())
}

#[test]
fn large_blocks_short_tail_wrong_key_and_corruption() -> Result<()> {
    let mode = Mode::Large;
    let length = mode.capacity() as u64 + 2;
    let bytes = vec![18; length as usize];
    let (mut share, mut objects) = build(&bytes, mode)?;
    let root = Node::root(share.root, &objects[&share.root])?;
    let fetch = |h| Ok(objects[&h].clone());
    let mut tail = vec![];
    read(&share, length, length - 3..length, fetch, &mut tail)?;
    assert_eq!(tail, [18; 3]);
    assert!(read(&share, length + 1, 0..length, fetch, io::sink()).is_err());
    share.key[0] ^= 1;
    assert!(read(&share, length, 0..1, fetch, io::sink()).is_err());
    share.key[0] ^= 1;
    let first = root.children()[0].hash;
    objects.get_mut(&first).unwrap()[34] ^= 1;
    assert!(
        read(
            &share,
            length,
            0..1,
            |h| Ok(objects[&h].clone()),
            io::sink()
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn validate_before_descent() -> Result<()> {
    let bytes = vec![1; Mode::Small.capacity() * 65];
    let (share, objects) = build(&bytes, Mode::Small)?;
    let root = Node::root(share.root, &objects[&share.root])?;
    let mut changed = root.encode();
    changed[HEADER..].rotate_left(ENTRY);
    assert!(Node::root(share.root, &changed).is_err());
    assert!(Node::root(Address::of(&changed), &changed).is_err());
    for (offset, value) in [(0, 0), (4, 2), (5, 4), (6, 65), (7, 1), (11, 63), (47, 0)] {
        let mut bad = root.encode();
        bad[offset] = value;
        assert!(Node::root(Address::of(&bad), &bad).is_err());
    }
    let branch = root.children()[0].hash;
    let mut calls = vec![];
    assert!(
        read(
            &share,
            bytes.len() as u64,
            0..1,
            |h| {
                calls.push(h);
                let mut data = objects[&h].clone();
                if h == branch {
                    data.pop();
                }
                Ok(data)
            },
            io::sink()
        )
        .is_err()
    );
    assert_eq!(calls, [share.root, branch]);
    let mut parent = root;
    parent.children[0].hash = parent.children[1].hash;
    assert!(
        parent
            .branch(0, &objects[&parent.children[1].hash])
            .is_err()
    );
    assert!(pack(io::empty(), u64::MAX, Mode::Large, |_, _| panic!()).is_err());
    assert!(pack(io::empty(), 1, Mode::Small, |_, _| panic!()).is_err());
    assert!(pack(&b"x"[..], 0, Mode::Small, |_, _| Ok(())).is_err());
    Ok(())
}

#[test]
fn nested_short_streams_require_only_keys_on_the_requested_path() -> Result<()> {
    let (a, mut objects) = build(b"hello", Mode::Small)?;
    let (b, rest) = build(b"sky", Mode::Small)?;
    objects.extend(rest);
    let mut created = vec![];
    let inner = join(
        &[(a.root, 5), (b.root, 3)],
        |h| Ok(objects[&h].clone()),
        |h, bytes| {
            created.push((h, bytes.to_vec()));
            Ok(())
        },
    )?;
    objects.extend(created.drain(..));
    let outer = join(
        &[(inner.root, 8), (a.root, 5), (inner.root, 8)],
        |h| Ok(objects[&h].clone()),
        |h, bytes| {
            created.push((h, bytes.to_vec()));
            Ok(())
        },
    )?;
    objects.extend(created);
    let mut grant = Material {
        root: outer.root,
        boundaries: vec![outer.clone(), inner.clone()],
        streams: vec![a.clone()],
    };
    let get = |h| Ok(objects[&h].clone());
    let mut out = vec![];
    let mut fetched = vec![];
    let stats = grant.read(
        21,
        11..16,
        |h| {
            fetched.push(h);
            get(h)
        },
        &mut out,
    )?;
    assert_eq!(out, b"lohel");
    assert_eq!((stats.index_blocks, stats.data_blocks), (4, 2));
    assert!(!fetched.contains(&b.root));
    assert!(grant.read(21, 5..6, get, io::sink()).is_err());
    grant.streams.push(b);
    out.clear();
    grant.read(21, 0..21, get, &mut out)?;
    assert_eq!(out, b"helloskyhellohellosky");
    assert!(grant.read(22, 0..1, get, io::sink()).is_err());
    let mut fake = Node::root(outer.root, &objects[&outer.root])?;
    fake.height = 4;
    assert!(fake.branch(0, &objects[&inner.root]).is_err());
    fake.height = 8;
    let bad = fake.encode();
    assert!(Node::root(Address::of(&bad), &bad).is_err());
    grant.boundaries.pop();
    assert!(grant.read(21, 0..1, get, io::sink()).is_err());
    grant.read(21, 8..13, get, io::sink())?;
    Ok(())
}

mod measure;
