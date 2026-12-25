//! A repeatable synthetic world. The host owns the 28-byte checkpoint.
//! Only the resident trial can count on keeping WORLD across turns.
include!("../../../guest-kit/bindings.rs");
sandbox!(Tiles, "../../guest-kit/wit-host");
use std::cell::RefCell;
thread_local!(static WORLD: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) });

struct Tiles;

fn generate(page: &mut [u8], start: usize) {
    for (i, byte) in page.iter_mut().enumerate() {
        *byte = ((start + i).wrapping_mul(73) + 42) as u8;
    }
}

impl Guest for Tiles {
    fn step(mut state: Vec<u8>, event: Event) -> Result<Frame, String> {
        let Event::Change((mode, request)) = event else {
            return Err("change only".into());
        };
        let (offset, count) = request.split_once(',').ok_or("page")?;
        let offset = offset.parse::<usize>().map_err(|_| "offset")?;
        let count = count.parse::<usize>().map_err(|_| "count")?;
        assert!(count <= 4096 && offset + count <= 16 << 20);
        assert!((28..=4124).contains(&state.len()));
        WORLD.with_borrow_mut(|world| {
            if mode == 0 {
                // Populate resident data over multiple bounded turns.
                assert_eq!(offset, world.len());
                if offset == 0 {
                    let size = u32::from_le_bytes(state[..4].try_into().unwrap()) as usize;
                    world.reserve_exact(size);
                }
                world.resize(offset + count, 0);
                generate(&mut world[offset..], offset);
                return;
            }
            let (header, input) = state.split_at_mut(28);
            let mut generated = [0; 4096];
            let page = match mode {
                1 => {
                    let page = &mut generated[..count];
                    generate(page, offset);
                    // Reapply committed edits to this page.
                    for edit in header[8..20].chunks_exact(4) {
                        let at = u32::from_le_bytes(edit.try_into().unwrap()) as usize;
                        if let Some(byte) = page.get_mut(at.wrapping_sub(offset)) {
                            *byte ^= 255;
                        }
                    }
                    page
                }
                2 => {
                    assert_eq!(input.len(), count);
                    input
                }
                3 => &mut world[offset..offset + count],
                _ => panic!("mode"),
            };
            let at = u32::from_le_bytes(header[20..24].try_into().unwrap());
            if at != u32::MAX {
                page[at as usize - offset] ^= 255;
                let slot = header[24] as usize;
                assert!(slot < 3);
                header[8 + slot * 4..12 + slot * 4].copy_from_slice(&at.to_le_bytes());
                header[24] += 1;
                header[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
            }
            let sum = page.iter().map(|&byte| u32::from(byte)).sum::<u32>();
            header[4..8].copy_from_slice(&sum.to_le_bytes());
            if mode != 2 || at == u32::MAX {
                state.truncate(28);
            }
        });
        Ok(Frame {
            state,
            controls: vec![],
            bindings: vec![],
            messages: vec![],
            proposal: None,
        })
    }
}
