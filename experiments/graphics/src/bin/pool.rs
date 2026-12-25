//! Replay pressure on a paused valley. One host owns a scaled byte arena.
//! All grants are in synthetic MiB. Only the state and image bytes are real.
use serde_json::{Value, json};
use tn_graphics::{
    batch::Frame,
    engine::Guest,
    package::{Admission, DISPLAY, Installed, digest, install},
};

const CAPACITY: usize = 768;
const WORLD: usize = 192;
const CACHE: usize = 256;
const FULL: usize = 512;
const SMALL: usize = 448;
const SCALE: usize = 800 * 450 * 4 / CACHE;
const STATE: usize = 28;

struct Pool {
    // World first, then a prefix of the cached picture. Editor grows from the end.
    arena: Vec<u8>,
    cached: usize,
    editor: usize,
}

impl Pool {
    fn new(capacity: usize, state: &[u8], pixels: &[u8]) -> Self {
        assert!(capacity >= WORLD + CACHE);
        assert_eq!(state.len(), STATE);
        let mut pool = Self {
            arena: vec![0; capacity * SCALE],
            cached: 0,
            editor: 0,
        };
        pool.arena[..STATE].copy_from_slice(state);
        pool.rebuild(pixels);
        pool
    }

    fn free(&self) -> usize {
        self.arena.len() / SCALE - WORLD - self.cached - self.editor
    }

    fn cache(&self) -> &[u8] {
        &self.arena[WORLD * SCALE..(WORLD + self.cached) * SCALE]
    }

    fn rebuild(&mut self, pixels: &[u8]) {
        assert_eq!(pixels.len(), CACHE * SCALE);
        assert!(CACHE - self.cached <= self.free());
        let missing = &pixels[self.cached * SCALE..];
        self.arena[(WORLD + self.cached) * SCALE..(WORLD + CACHE) * SCALE].copy_from_slice(missing);
        self.cached = CACHE;
    }

    fn request(&mut self, evictable: usize, accepts_small: bool) {
        assert_eq!(self.editor, 0);
        let needed = FULL.saturating_sub(self.free());
        let release = needed.min(evictable).min(self.cached);
        let end = (WORLD + self.cached) * SCALE;
        self.arena[end - release * SCALE..end].fill(0);
        self.cached -= release;

        // Decide from the space actually vacated. Never hold a partial grant.
        let grant = if FULL <= self.free() {
            FULL
        } else if accepts_small && SMALL <= self.free() {
            SMALL
        } else {
            return;
        };
        let start = self.arena.len() - grant * SCALE;
        assert!(start >= WORLD * SCALE + self.cache().len());
        self.arena[start..].fill(0xed);
        self.editor = grant;
    }

    fn close_editor(&mut self) {
        let start = self.arena.len() - self.editor * SCALE;
        self.arena[start..].fill(0);
        self.editor = 0;
    }
}

type Event = (u32, i32, i32);

fn draw(app: &Installed, guest: &mut Guest, (kind, a, b): Event) -> (Vec<u8>, Vec<u8>) {
    let (state, batch) = guest.step(kind, a, b, 1).unwrap();
    let [width, height] = app.area.size;
    let pixels = Frame::decode(&batch, width, height, &app.image)
        .unwrap()
        .paint();
    (state, pixels)
}

fn replay() -> Value {
    let Admission::Graphics(app) =
        install(include_bytes!("../../fixtures/valley.pkg"), DISPLAY, 1).unwrap()
    else {
        panic!("valley requires drawing")
    };
    let events: Vec<Event> = serde_json::from_str(include_str!("../../trace.json")).unwrap();
    let pause = events.iter().position(|e| e.0 == 5).unwrap();
    let mut guest = app.program.start().unwrap();
    let mut frames = events.iter().map(|&event| draw(&app, &mut guest, event));
    let (state, pixels) = frames.nth(pause).unwrap();
    let selected = i32::from_le_bytes(state[12..16].try_into().unwrap());
    assert_eq!(selected, 2);
    assert_eq!(state[16..20], 1_i32.to_le_bytes());
    let baseline: Vec<_> = frames
        .map(|(state, image)| (state, digest(&image)))
        .collect();
    assert_eq!(
        baseline.last().unwrap().1,
        include_str!("../../fixtures/valley.sha256").trim()
    );
    drop(guest);

    let mut cases = Vec::new();
    for (limit, accepts_small, returned, grant) in [
        (256, true, 192, 512),
        (128, true, 128, 448),
        (128, false, 128, 0),
        (0, true, 0, 0),
    ] {
        let mut pool = Pool::new(CAPACITY, &state, &pixels);
        let initial_free = pool.free();
        pool.request(limit, accepts_small);
        assert_eq!(CACHE - pool.cached, returned);
        assert_eq!(pool.editor, grant);
        assert_eq!(pool.free() + grant, initial_free + returned);

        // A fresh instance must redraw from the protected state while the
        // editor owns the reclaimed bytes. Check every remaining cache byte.
        let mut resumed = app.program.start().unwrap();
        resumed.restore(&pool.arena[..STATE]).unwrap();
        let (restored, regenerated) = draw(&app, &mut resumed, (6, 0, 0));
        assert_eq!(restored, state);
        assert_eq!(digest(&regenerated), digest(&pixels));
        assert!(regenerated.starts_with(pool.cache()));
        cases.push(json!({
            "evictable_mib":limit, "accepts_small":accepts_small,
            "returned_mib":CACHE - pool.cached, "editor_mib":pool.editor,
            "cache_mib":pool.cached, "free_mib":pool.free(),
            "cache_refill_bytes":regenerated.len() - pool.cache().len()
        }));
        pool.close_editor();
        pool.rebuild(&regenerated);
        assert_eq!(pool.free(), initial_free);
        assert_eq!(digest(pool.cache()), digest(&pixels));
        assert_eq!(&pool.arena[..STATE], state);
        for (&event, expected) in events[pause + 1..].iter().zip(&baseline) {
            let (state, image) = draw(&app, &mut resumed, event);
            assert_eq!(&(state, digest(&image)), expected);
        }
    }
    json!({
        "package_sha256":app.release, "resumed_events":baseline.len(),
        "paused":{"selection":selected, "state_sha256":digest(&state), "rgba_sha256":digest(&pixels)},
        "synthetic_mib":{"pool":CAPACITY,"world":WORLD,"cache":CACHE,"full":FULL,"small":SMALL},
        "bytes_per_mib":SCALE,"state_bytes":STATE,"cases":cases
    })
}

fn main() {
    println!("{}", serde_json::to_string_pretty(&replay()).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_watermill_through_pressure_and_rebuild() {
        replay();
    }

    #[test]
    fn only_complete_modes_fit() {
        let pixels = vec![0x55; CACHE * SCALE];
        for (capacity, limit, expected) in [
            (768, 127, 0),
            (768, 191, SMALL),
            (768, 192, FULL),
            (WORLD + CACHE, CACHE, 0),
            (WORLD + CACHE + FULL, 0, FULL),
        ] {
            let mut pool = Pool::new(capacity, &[1; STATE], &pixels);
            pool.request(limit, true);
            assert_eq!(pool.editor, expected);
            assert_eq!(&pool.arena[..STATE], &[1; STATE]);
            assert!(pool.cache().iter().all(|&b| b == 0x55));
            pool.close_editor();
            pool.rebuild(&pixels);
            assert_eq!(pool.cache(), pixels);
            assert_eq!(pool.free(), capacity - WORLD - CACHE);
        }
    }
}
