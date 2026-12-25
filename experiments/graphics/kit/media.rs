//! Example guest policy. The host alone can start playback or open a review.
#[derive(Clone, Copy)]
enum Slot {
    Empty,
    Waiting,
    Active(u32),
}
static mut SLOTS: [Slot; 4] = [Slot::Empty; 4];

#[unsafe(no_mangle)]
pub extern "C" fn media(event: u32, slot: u32, handle: u32) -> u32 {
    #[cfg(programme)]
    if (event, slot, handle) == (8, 0, 0) {
        return 3;
    }
    // Import-free single-threaded guest. Never saved in game state.
    let slots = unsafe { &mut *(&raw mut SLOTS) };
    let Some(state) = slots.get_mut(slot.wrapping_sub(1) as usize) else {
        return 255;
    };
    match (*state, event, handle) {
        (Slot::Empty, 0, 0) => {
            *state = Slot::Waiting;
            1
        }
        (Slot::Waiting, 1, 1..) => {
            *state = Slot::Active(handle);
            2
        }
        (Slot::Waiting, 2, 0) => {
            *state = Slot::Empty;
            0
        }
        (Slot::Active(id), 3..=7, h) if h == id => {
            if event >= 5 {
                *state = Slot::Empty;
            }
            0
        }
        _ => 255,
    }
}
