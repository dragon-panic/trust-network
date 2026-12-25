//! Import-free guest helpers for the graphics experiment.
use core::cell::UnsafeCell;

// One worker, one synchronous turn, no imports or shared memory.
struct Output(UnsafeCell<[u8; 8 + 16384 + 65536]>);
unsafe impl Sync for Output {}
static OUTPUT: Output = Output(UnsafeCell::new([0; 8 + 16384 + 65536]));

#[unsafe(no_mangle)]
pub extern "C" fn buffer() -> *mut u8 {
    OUTPUT.0.get().cast()
}

pub fn restored<const N: usize>(len: u32) -> [u8; N] {
    assert!(len as usize == N && N <= 16384);
    unsafe { core::slice::from_raw_parts(buffer(), N).try_into().unwrap() }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

pub struct Canvas {
    cursor: usize,
    start: usize,
}
impl Canvas {
    pub fn begin(state: &[u8], background: u32) -> Self {
        assert!(state.len() <= 16384);
        let mut out = Self {
            cursor: 0,
            start: 8 + state.len(),
        };
        out.put(&(state.len() as u32).to_le_bytes());
        out.put(&[0; 4]);
        out.put(state);
        out.put(b"GFX1");
        out.put(&[0; 5]);
        out.put(&background.to_be_bytes());
        out
    }
    fn put(&mut self, bytes: &[u8]) {
        let end = self.cursor + bytes.len();
        assert!(end <= self.start + 65536);
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer().add(self.cursor), bytes.len());
        }
        self.cursor = end;
    }
    fn coords(&mut self, op: u8, b: [i32; 4]) {
        self.put(&[op]);
        for n in b {
            self.put(&(n as f32).to_le_bytes());
        }
    }
    pub fn rect(&mut self, b: [i32; 4], rgba: u32) {
        self.coords(1, b);
        self.put(&rgba.to_be_bytes());
    }
    pub fn sprite(&mut self, id: u32, b: [i32; 4], flip: bool) {
        self.coords(2, b);
        self.put(&id.to_le_bytes());
        self.put(&[flip as u8]);
    }
    pub fn clip(&mut self, b: [i32; 4]) {
        self.coords(3, b);
    }
    pub fn pop(&mut self) {
        self.put(&[4]);
    }
    pub fn line(&mut self, b: [i32; 4], rgba: u32) {
        self.coords(5, b);
        self.put(&rgba.to_be_bytes());
    }
    pub fn finish(mut self) -> *mut u8 {
        let size = (self.cursor - self.start) as u32;
        self.cursor = 4;
        self.put(&size.to_le_bytes());
        self.cursor = self.start + 4;
        self.put(&(size - 8).to_le_bytes());
        buffer()
    }
}
