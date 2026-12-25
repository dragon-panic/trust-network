#![no_std]
#[path = "../kit/media.rs"]
mod media;

#[allow(dead_code)]
#[path = "../kit/draw.rs"]
mod draw;
#[path = "../kit/resource.rs"]
mod resource;
use resource::{Event, Request};

const INITIAL: [u8; 5] = [1, 0, 0, 0, 80];
const CELLS: usize = 50 * 30;
const COLORS: [u32; 7] = [
    0xaaca8eff, 0x819d61ff, 0xdab961ff, 0xe2d49aff, 0x42869bff, 0x9e7152ff, 0x276a51ff,
];

struct Valley {
    mills: [[i32; 2]; 2],
    tiles: [u8; CELLS],
}

impl Valley {
    fn load(&mut self, bytes: &[u8]) -> Option<()> {
        let (header, tiles) = bytes.split_at_checked(12)?;
        for (mill, pos) in self.mills.iter_mut().zip(header[4..].chunks_exact(4)) {
            let x = u16::from_le_bytes([pos[0], pos[1]]);
            let y = u16::from_le_bytes([pos[2], pos[3]]);
            if x > 752 || y > 402 {
                return None;
            }
            *mill = [x.into(), y.into()];
        }
        #[cfg(not(alternate))]
        {
            if &header[..4] != b"MAP1" {
                return None;
            }
            self.tiles = tiles.try_into().ok()?;
        }
        #[cfg(alternate)]
        {
            if &header[..4] != b"RLE1" || tiles.len() % 2 != 0 {
                return None;
            }
            let mut rest = self.tiles.as_mut_slice();
            for &[count, tile] in tiles.as_chunks::<2>().0 {
                if count == 0 {
                    return None;
                }
                let (run, next) = rest.split_at_mut_checked(count as usize)?;
                run.fill(tile);
                rest = next;
            }
            if !rest.is_empty() {
                return None;
            }
        }
        self.tiles
            .iter()
            .all(|&t| (t as usize) < COLORS.len())
            .then_some(())
    }
}

struct Download {
    source: [u8; 512],
    len: usize,
    bytes: [u8; 12 + 2 * CELLS],
    used: usize,
}

impl Download {
    const EMPTY: Self = Self {
        source: [0; 512],
        len: 0,
        bytes: [0; 12 + 2 * CELLS],
        used: 0,
    };

    fn read(&self) -> Request<'_> {
        let name = core::str::from_utf8(&self.source[..self.len]).unwrap();
        Request::Read(name, self.used as u32)
    }
}

enum Phase {
    Stopped,
    Reading,
    Texture,
    Playing(u32),
}

struct Game {
    phase: Phase,
    download: Download,
    valley: Valley,
    state: [u8; 5],
}

static mut GAME: Game = Game {
    phase: Phase::Stopped,
    download: Download::EMPTY,
    valley: Valley {
        mills: [[0; 2]; 2],
        tiles: [0; CELLS],
    },
    state: INITIAL,
};

fn turn(event: Event<'_>) -> Request<'_> {
    // Single-threaded Wasm, no imports. The kit copies each reply before reentry.
    let game = unsafe { &mut *(&raw mut GAME) };
    let d = &mut game.download;
    match event {
        Event::Start(address) if address.len() <= d.source.len() => {
            let source = if address.is_empty() {
                "maps/valley.bin"
            } else {
                address
            };
            d.source[..source.len()].copy_from_slice(source.as_bytes());
            d.len = source.len();
            d.used = 0;
            game.phase = Phase::Reading;
            return d.read();
        }
        Event::Data(chunk, last) if matches!(game.phase, Phase::Reading) => {
            if !chunk.is_empty() && chunk.len() <= d.bytes.len() - d.used {
                d.bytes[d.used..d.used + chunk.len()].copy_from_slice(chunk);
                d.used += chunk.len();
                if !last {
                    return d.read();
                }
                if game.valley.load(&d.bytes[..d.used]).is_some() {
                    *d = Download::EMPTY;
                    game.phase = Phase::Texture;
                    return Request::Texture("images/mill.rgba");
                }
            }
        }
        Event::Handle(id) if id != 0 && matches!(game.phase, Phase::Texture) => {
            game.phase = Phase::Playing(id);
            return Request::Ready;
        }
        _ => {}
    }
    game.phase = Phase::Stopped;
    *d = Download::EMPTY;
    Request::Failed
}

#[unsafe(no_mangle)]
pub extern "C" fn resource(len: u32) -> *mut u8 {
    resource::turn(len, turn)
}

#[unsafe(no_mangle)]
pub extern "C" fn restore(len: u32) {
    let state = draw::restored::<5>(len);
    assert!(matches!(state, [1, 0..=2, 0..=239, 0..=1, 0..=160]));
    unsafe { GAME.state = state };
}

#[unsafe(no_mangle)]
pub extern "C" fn step(kind: u32, a: i32, b: i32, _handle: u32) -> *mut u8 {
    let game = unsafe { &mut *(&raw mut GAME) };
    let Phase::Playing(handle) = game.phase else {
        panic!()
    };
    let valley = &game.valley;
    let [_, selected, ticks, paused, camera] = &mut game.state;
    match kind {
        0 => game.state = INITIAL,
        1 if *paused == 0 => *ticks = (*ticks + a.clamp(0, 4) as u8) % 240,
        2 => *camera = (*camera as i32 + a.clamp(-80, 80)).clamp(0, 160) as u8,
        3 => {
            for (i, &[x, y]) in valley.mills.iter().enumerate() {
                let left = x + 80 - *camera as i32;
                if (left..left + 48).contains(&a) && (y..y + 48).contains(&b) {
                    *selected = i as u8 + 1;
                }
            }
        }
        4 if (1..=2).contains(&a) => *selected = a as u8,
        5 => *paused ^= 1,
        _ => {}
    }
    let [_, selected, ticks, _, camera] = game.state;
    let pan = camera as i32 - 80;
    let mut canvas = draw::Canvas::begin(&game.state, COLORS[0]);
    for (i, &tile) in valley.tiles.iter().enumerate() {
        if tile != 0 {
            let x = (i % 50) as i32 * 16 - pan;
            let y = (i / 50) as i32 * 15;
            canvas.rect([x, y, 16, 15], COLORS[tile as usize]);
        }
    }
    for (i, &[x, y]) in valley.mills.iter().enumerate() {
        let x = x - pan;
        if selected as usize == i + 1 {
            canvas.rect([x - 4, y - 4, 56, 56], 0xffef86ff);
        }
        canvas.sprite(handle, [x, y, 48, 48], i == 1);
        let (dx, dy) = [(16, 0), (14, 6), (11, 11), (6, 14)][(ticks / 5 % 4) as usize];
        for (u, v) in [(dx, dy), (-dy, dx)] {
            canvas.line([x + 24 - u, y + 18 - v, x + 24 + u, y + 18 + v], 0xfff6daff);
        }
    }
    canvas.finish()
}
