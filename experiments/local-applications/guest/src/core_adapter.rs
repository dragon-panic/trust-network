//! Comparison only. One fixed exchange buffer per fresh core instance.
use super::{Event, Guest, List, View};
use std::cell::RefCell;

const LIMIT: usize = 256 * 1024;
thread_local!(static FRAME: RefCell<Vec<u8>> = RefCell::new(vec![0; LIMIT]));

#[unsafe(no_mangle)]
pub extern "C" fn buffer() -> *mut u8 {
    FRAME.with_borrow_mut(|data| data.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn step(length: usize) -> usize {
    FRAME.with_borrow_mut(|data| {
        let Some(bytes) = data.get(..length) else {
            return 0;
        };
        let Ok((previous, event)) = serde_json::from_slice::<(Option<View>, Event)>(bytes) else {
            return 0;
        };
        let mut dest = data.as_mut_slice();
        match serde_json::to_writer(&mut dest, &List::step(previous, event).ok()) {
            Ok(()) => LIMIT - dest.len(),
            Err(_) => 0,
        }
    })
}
