//! Import-free, one outstanding request. See the resource wire format in README.md.
use crate::draw::buffer;

pub enum Event<'a> {
    Start(&'a str),
    Data(&'a [u8], bool),
    Handle(u32),
    Refused,
    Cancelled,
}

pub enum Request<'a> {
    Read(&'a str, u32),
    Texture(&'a str),
    Ready,
    Failed,
}

/// A callback can borrow the supplied address for this turn. Copy the reply
/// first so a request that reuses it never aliases the output buffer.
pub fn turn(len: u32, next: for<'a> fn(Event<'a>) -> Request<'a>) -> *mut u8 {
    let mut reply = [0; 1025];
    let input = &mut reply[..len as usize];
    unsafe { core::ptr::copy_nonoverlapping(buffer(), input.as_mut_ptr(), input.len()) }
    let event = match &*input {
        [0, address @ ..] => Event::Start(core::str::from_utf8(address).unwrap()),
        [1 | 2, bytes @ ..] => Event::Data(bytes, input[0] == 2),
        [3, a, b, c, d] => Event::Handle(u32::from_le_bytes([*a, *b, *c, *d])),
        [4] => Event::Refused,
        [5] => Event::Cancelled,
        _ => panic!(),
    };
    let (tag, offset, name) = match next(event) {
        Request::Read(name, offset) => (1, offset, name),
        Request::Texture(name) => (2, 0, name),
        Request::Ready => (3, 0, ""),
        Request::Failed => (4, 0, ""),
    };
    assert!(name.len() <= 512);
    // The kit allocates at least 8 + 16 KiB, with no reentry.
    let out = unsafe { core::slice::from_raw_parts_mut(buffer(), 9 + name.len()) };
    out[..4].copy_from_slice(&(5 + name.len() as u32).to_le_bytes());
    out[4] = tag;
    out[5..9].copy_from_slice(&offset.to_le_bytes());
    out[9..].copy_from_slice(name.as_bytes());
    buffer()
}
