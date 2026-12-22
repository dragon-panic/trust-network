use super::require;
use std::io::{self, Read, Result, Write};

unsafe extern "C" {
    fn tn_photo(
        png: i32,
        data: *const u8,
        size: usize,
        plane: *mut u8,
        max_w: u32,
        max_h: u32,
        width: *mut u32,
        height: *mut u32,
    ) -> i32;
}

pub fn decode(png: bool, output: &mut impl Write) -> Result<()> {
    const LIMIT: u64 = 32 << 20;
    const WIDTH: u32 = 960;
    const HEIGHT: u32 = 720;
    output.write_all(b"TNI1")?;
    output.flush()?;
    let mut data = Vec::new();
    io::stdin().lock().take(LIMIT + 1).read_to_end(&mut data)?;
    require(!data.is_empty() && data.len() as u64 <= LIMIT)?;
    let mut plane = vec![0u8; (WIDTH * HEIGHT * 3) as usize];
    let (mut width, mut height) = (0, 0);
    // SAFETY: input and RGB plane are independent, live buffers. The wrapper
    // limits the output dimensions to the supplied plane before writing.
    require(
        unsafe {
            tn_photo(
                png.into(),
                data.as_ptr(),
                data.len(),
                plane.as_mut_ptr(),
                WIDTH,
                HEIGHT,
                &mut width,
                &mut height,
            )
        } == 0,
    )?;
    output.write_all(&width.to_le_bytes())?;
    output.write_all(&height.to_le_bytes())?;
    output.write_all(&plane)?;
    output.flush()
}

pub fn encode(output: &mut impl Write) -> Result<()> {
    unsafe extern "C" {
        fn tn_png(rgb: *const u8, w: u32, h: u32, result: *mut u8, capacity: usize) -> usize;
    }
    output.write_all(b"TNE1")?;
    output.flush()?;
    let mut input = io::stdin().lock();
    let mut dimensions = [0; 8];
    input.read_exact(&mut dimensions)?;
    let w = u32::from_le_bytes(dimensions[..4].try_into().unwrap());
    let h = u32::from_le_bytes(dimensions[4..].try_into().unwrap());
    require((1..=960).contains(&w) && (1..=720).contains(&h))?;
    let mut rgb = vec![0; (w * h * 3) as usize];
    input.read_exact(&mut rgb)?;
    require(input.read(&mut [0])? == 0)?;
    let mut png = vec![0; 3 << 20];
    // SAFETY: w*h RGB triplets and the output capacity are checked above.
    let size = unsafe { tn_png(rgb.as_ptr(), w, h, png.as_mut_ptr(), png.len()) };
    require(size > 0 && size <= png.len())?;
    output.write_all(&(size as u32).to_le_bytes())?;
    output.write_all(&png)?;
    output.flush()
}
