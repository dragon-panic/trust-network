#![no_std]

#[allow(dead_code)]
#[path = "../kit/draw.rs"]
mod draw;

use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

// Monday through Sunday, in the same order as the companion actions.
const CRATES: [i32; 7] = [9, 14, 12, 21, 17, 25, 15];
const BASE: i32 = 380;
const UNIT: i32 = 12;
const VERSION: u8 = 1;
static SELECTED: AtomicU8 = AtomicU8::new(0); // Zero means no selection.

#[unsafe(no_mangle)]
pub extern "C" fn restore(len: u32) {
    let [version, day] = draw::restored(len);
    assert!(version == VERSION && day as usize <= CRATES.len());
    SELECTED.store(day, Relaxed);
}

fn bar(index: usize) -> [i32; 4] {
    let height = CRATES[index] * UNIT;
    [68 + 100 * index as i32, BASE - height, 64, height]
}

#[unsafe(no_mangle)]
pub extern "C" fn step(kind: u32, a: i32, b: i32, _handle: u32) -> *mut u8 {
    let day = match kind {
        0 => 0,
        3 => (0..CRATES.len())
            .find(|&i| {
                let [x, y, width, height] = bar(i);
                (x..x + width).contains(&a) && (y..y + height).contains(&b)
            })
            .map_or_else(|| SELECTED.load(Relaxed), |i| i as u8 + 1),
        4 if (1..=CRATES.len() as i32).contains(&a) => a as u8,
        _ => SELECTED.load(Relaxed),
    };
    SELECTED.store(day, Relaxed);

    let mut canvas = draw::Canvas::begin(&[VERSION, day], 0x122035ff);
    for crates in (5..=25).step_by(5) {
        canvas.rect([44, BASE - crates * UNIT, 712, 2], 0x2a4056ff);
    }
    canvas.rect([44, BASE, 712, 3], 0x9db3c5ff);
    for i in 0..CRATES.len() {
        let bounds @ [x, y, width, _] = bar(i);
        let selected = day as usize == i + 1;
        canvas.rect(bounds, if selected { 0xffaf54ff } else { 0x36b4a3ff });
        canvas.rect(
            [x, y, width, 6],
            if selected { 0xffecbcff } else { 0x86e2ceff },
        );
        if selected {
            canvas.rect([x, BASE + 14, width, 7], 0xffecbcff);
        }
    }
    canvas.finish()
}
