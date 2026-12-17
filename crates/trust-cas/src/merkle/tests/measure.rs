//! Run each layout in a fresh process via experiments/storage/merkle-layout.py.
//! All three reference the same on-disk ciphertext. The warm cache counts
//! object hits and still reads and authenticates those bytes from disk.
use super::*;
use crate::{block, header, pages, spool};
use std::{collections::HashSet, env, fs, io::Write, path::PathBuf, time::Instant};

const KEY: [u8; 32] = [19; 32];

fn tree(mut edges: Vec<Edge>, mode: Mode, put: &mut Put<'_>) -> Result<Address> {
    let mut h = 0;
    loop {
        let mut next = vec![];
        for part in edges.chunks(64) {
            let positions = part.iter().map(|e| e.positions).sum();
            let bytes = Node {
                mode,
                height: h,
                positions,
                children: part.to_vec(),
                boundaries: None,
            }
            .encode();
            let hash = Address::of(&bytes);
            put(hash, &bytes)?;
            next.push(Edge { hash, positions });
        }
        if next.len() == 1 {
            return Ok(next[0].hash);
        }
        edges = next;
        h += 1;
    }
}

#[test]
#[ignore = "disk and timing experiment"]
fn layouts() -> Result<()> {
    let root = PathBuf::from(env::var("TN_OBJECTS")?);
    let count: usize = env::var("TN_COUNT")?.parse()?;
    let mode = Mode::from_size(env::var("TN_SIZE")?.parse()?)?;
    let layout = env::var("TN_LAYOUT")?;
    let width = mode.capacity();
    let len = (count * width) as u64;
    let start = Instant::now();
    if layout == "prepare" {
        let mut list = fs::File::create_new(root.join("list"))?;
        for p in 0..count {
            let b = block::seal(mode, &KEY, 0, &vec![(p % 251) as u8; width])?;
            let h = Address::of(&b);
            fs::write(root.join(h.to_string()), b)?;
            list.write_all(h.as_bytes())?;
        }
        println!("sample leaves_us {}", start.elapsed().as_micros());
        return Ok(());
    }
    let list = fs::read(root.join("list"))?;
    let mut bytes = 0;
    let mut objects = 0;
    let mut put = |h: Address, b: &[u8]| {
        bytes += b.len();
        objects += 1;
        Ok(fs::write(root.join(h.to_string()), b)?)
    };
    let started = Instant::now();
    let hash = match layout.as_str() {
        "chain" => {
            let mut index = spool()?;
            header(len, &[], &mut index)?;
            index.write_all(&list)?;
            pages(mode, &KEY, 2, index, &mut put, &mut WriteStats::default())?
        }
        "flat" => {
            let hash = Address::of(&list);
            put(hash, &list)?;
            hash
        }
        "tree" => tree(
            list.as_chunks::<32>()
                .0
                .iter()
                .map(|c| Edge {
                    hash: Address::from_bytes(*c),
                    positions: 1,
                })
                .collect(),
            mode,
            &mut put,
        )?,
        _ => unreachable!(),
    };
    let build = started.elapsed().as_micros();
    let share = Share {
        root: hash,
        key: KEY,
    };
    println!("sample index {objects} {bytes} {build}");
    for (name, range) in [("first", 0..1), ("seek", len - 1..len), ("full", 0..len)] {
        let mut cache = HashSet::new();
        for temperature in ["cold", "warm"] {
            let mut transfer = 0;
            let mut hits = 0;
            let mut fetch = |h: Address| {
                let data = fs::read(root.join(h.to_string()))?;
                if cache.insert(h) {
                    transfer += data.len()
                } else {
                    hits += 1
                }
                Ok(data)
            };
            let mut output = Sink {
                width,
                position: range.start as usize,
            };
            let start = Instant::now();
            match layout.as_str() {
                "chain" => {
                    crate::read(&share, Some(range.clone()), &mut fetch, &mut output)?;
                }
                "tree" => {
                    read(&share, len, range.clone(), &mut fetch, &mut output)?;
                }
                _ => {
                    let index = fetch(hash)?;
                    assert_eq!(Address::of(&index), hash);
                    assert_eq!(index.len(), count * 32);
                    for p in range.start as usize / width..(range.end as usize).div_ceil(width) {
                        let h = Address::from_bytes(index[p * 32..p * 32 + 32].try_into()?);
                        let page = block::open(h, &KEY, &fetch(h)?)?;
                        assert_eq!((page.kind, page.mode, page.payload.len()), (0, mode, width));
                        output.write_all(
                            &page.payload[(range.start as usize).saturating_sub(p * width)
                                ..width.min(range.end as usize - p * width)],
                        )?;
                    }
                }
            }
            assert_eq!(output.position, range.end as usize);
            println!(
                "sample {name}_{temperature} {} {transfer} {hits} {}",
                start.elapsed().as_micros(),
                cache.len()
            );
        }
    }
    let status = fs::read_to_string("/proc/self/status")?;
    println!(
        "sample peak_kib {}",
        status
            .lines()
            .find(|s| s.starts_with("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
    );
    Ok(())
}
struct Sink {
    width: usize,
    position: usize,
}
impl Write for Sink {
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        assert!(
            b.iter()
                .all(|&x| x == (self.position / self.width % 251) as u8)
        );
        self.position += b.len();
        Ok(b.len())
    }
}
