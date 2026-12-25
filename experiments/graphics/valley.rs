#![no_std]
#[path = "kit/draw.rs"]
#[allow(dead_code)]
mod draw;
use draw::Canvas;

// Version, ticks, camera, selected mill, paused, population, seed.
static mut WORLD: [i32; 7] = [1, 0, 0, 0, 0, 0, 0];
#[unsafe(no_mangle)]
pub extern "C" fn restore(len: u32) {
    let bytes = draw::restored::<28>(len);
    let state: [i32; 7] =
        core::array::from_fn(|i| i32::from_le_bytes(bytes[i * 4..][..4].try_into().unwrap()));
    assert!(state[0] == 1 && (0..=1000).contains(&state[5]));
    unsafe {
        WORLD = state;
    }
}

const MILLS: [(i32, i32); 2] = [(180, 100), (460, 278)];
const INK: u32 = 0x25394aff;
#[unsafe(no_mangle)]
pub extern "C" fn step(kind: u32, a: i32, b: i32, handle: u32) -> *mut u8 {
    let mut w = unsafe { WORLD };
    match kind {
        0 => w = [1, 0, 0, 0, 0, a.clamp(0, 1000), b],
        1 if w[4] == 0 => w[1] = (w[1] + a.clamp(0, 4)) % 48000,
        2 => w[2] = (w[2] + a.clamp(-80, 80)).clamp(-80, 80),
        3 => {
            for (i, (x, y)) in MILLS.iter().enumerate() {
                if (x - w[2]..x - w[2] + 48).contains(&a) && (*y..y + 48).contains(&b) {
                    w[3] = i as i32 + 1;
                }
            }
        }
        4 if (1..=2).contains(&a) => w[3] = a,
        5 => w[4] ^= 1,
        _ => {}
    }
    unsafe {
        WORLD = w;
    }
    let mut state = [0u8; 28];
    for (i, n) in w.iter().enumerate() {
        state[i * 4..][..4].copy_from_slice(&n.to_le_bytes());
    }
    let mut c = Canvas::begin(&state, 0xa4bf89ff);
    let [_, ticks, pan, selected, paused, count, seed] = w;
    let mut rand = seed as u32;
    let mut next = || {
        rand = rand.wrapping_mul(1664525).wrapping_add(1013904223);
        (rand >> 8) as i32
    };
    for row in 0..12 {
        let bank = 320 + 20 * [0, 1, 2, 3, 4, 4, 3, 3, 4, 5, 4, 3][row as usize] - pan;
        for col in -2..22 {
            let x = col * 40 - pan;
            let y = row * 40;
            let color = [0x98bb80ff, 0xb8c984ff, 0xa4bf89ff][next() as usize % 3];
            c.rect([x, y, 40, 40], color);
            if next() % 6 == 0 {
                c.rect([x + 15, y + 15, 4, 13], INK);
                c.rect([x + 9, y + 7, 16, 16], 0x306752ff);
                c.rect([x + 11, y + 5, 9, 8], 0x56915aff);
            }
        }
        c.rect([bank - 10, row * 40, 80, 40], 0xe2d49aff);
        c.rect([bank, row * 40, 60, 40], 0x42869bff);
        c.rect([bank + 12, row * 40 + 5, 26, 3], 0x85c6ceff);
    }
    for i in 0..count {
        let x = (next() % 960 + ticks * (1 + i % 3)) % 960 - 80 - pan;
        let y = next() % 440;
        c.rect([x, y, 6, 10], INK);
        c.rect([x, y, 6, 4], 0xffc878ff);
    }
    for (i, (x, y)) in MILLS.iter().copied().enumerate() {
        let x = x - pan;
        if i as i32 + 1 == selected {
            c.rect([x - 5, y - 5, 58, 58], 0xffda56ff);
        }
        c.sprite(handle, [x, y, 48, 48], i == 1);
        let (dx, dy) = [(12, 0), (10, 5), (8, 8), (5, 10)][(ticks / 5 % 4) as usize];
        for (u, v) in [(dx, dy), (-dy, dx), (-dx, -dy), (dy, -dx)] {
            c.rect([x + 20 + u, y + 16 + v, 7, 7], 0xfff6daff);
        }
    }
    if paused == 1 {
        for x in [20, 32] {
            c.rect([x, 20, 7, 21], INK);
        }
    }
    c.finish()
}
