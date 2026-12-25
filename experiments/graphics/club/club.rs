#![no_std]
#[path = "../kit/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../kit/media.rs"]
mod media;

static mut SEAT: u8 = 0;

#[unsafe(no_mangle)]
pub extern "C" fn restore(len: u32) {
    let [version, seat] = draw::restored::<2>(len);
    assert!(version == 1 && seat <= 2);
    unsafe { SEAT = seat };
}

#[unsafe(no_mangle)]
pub extern "C" fn step(kind: u32, a: i32, b: i32, _: u32) -> *mut u8 {
    let mut seat = unsafe { SEAT };
    if kind == 0 {
        seat = 0;
    } else if kind == 4 && (1..=2).contains(&a) {
        seat = a as u8;
    }
    let tables = [(230, 1), (450, 2)];
    if kind == 3 {
        for (x, id) in tables {
            if (x..x + 120).contains(&a) && (220..340).contains(&b) {
                seat = id;
            }
        }
    }
    unsafe { SEAT = seat };
    let mut c = draw::Canvas::begin(&[1, seat], 0x192836ff);
    c.rect([120, 0, 560, 110], 0x87443bff);
    c.rect([120, 110, 560, 8], 0xe0af6fff);
    for x in [290, 400, 510] {
        c.rect([x - 14, 35, 28, 40], 0xffdfaeff);
        c.line([x, 75, x, 98], 0xffdfaeff);
    }
    for (x, id) in tables {
        if seat == id {
            c.rect([x - 6, 214, 132, 132], 0xffce69ff);
        }
        c.rect([x, 220, 120, 120], 0x40786fff);
        for n in 0..id {
            c.rect([x + 36 + 32 * n as i32, 265, 16, 30], 0xffffffff);
        }
    }
    c.finish()
}
