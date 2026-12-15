//! One random key per message. Authenticate before decompressing and cap
//! the result independently of any advertised plaintext length.
use anyhow::{Result, ensure};
use crypto::{EphemeralKey, aead};
use std::ffi::c_ulong;
use zeroize::Zeroizing;
const MAX: usize = 16 * 1024 * 1024;
/// A separate owner archive can hold a full Files batch as encoded ciphertext.
pub const MAX_HISTORY: usize = 320 * 1024 * 1024;
pub const MAX_HISTORY_ENVELOPE: u64 = (MAX_HISTORY + 1024 * 1024) as u64;
#[link(name = "sodium")]
unsafe extern "C" {
    fn crypto_auth_hmacsha256(out: *mut u8, m: *const u8, n: u64, key: *const u8) -> i32;
    fn crypto_auth_hmacsha256_verify(tag: *const u8, m: *const u8, n: u64, key: *const u8) -> i32;
}
#[link(name = "z")]
unsafe extern "C" {
    fn compressBound(n: c_ulong) -> c_ulong;
    fn compress2(out: *mut u8, n: *mut c_ulong, input: *const u8, len: c_ulong, level: i32) -> i32;
    fn uncompress(out: *mut u8, n: *mut c_ulong, input: *const u8, len: c_ulong) -> i32;
}
pub fn hmac(key: &[u8; 32], bytes: &[u8]) -> Result<[u8; 32]> {
    crypto::sodium()?;
    let mut tag = [0; 32];
    // SAFETY: Both fixed buffers are 32 bytes. The full input slice is readable.
    ensure!(
        unsafe {
            crypto_auth_hmacsha256(
                tag.as_mut_ptr(),
                bytes.as_ptr(),
                bytes.len() as u64,
                key.as_ptr(),
            )
        } == 0,
        "HMAC failure"
    );
    Ok(tag)
}
pub fn verify_tag(key: &[u8; 32], bytes: &[u8], tag: &[u8; 32]) -> Result<()> {
    crypto::sodium()?;
    // SAFETY: Both fixed buffers are 32 bytes. The full input slice is readable.
    ensure!(
        unsafe {
            crypto_auth_hmacsha256_verify(
                tag.as_ptr(),
                bytes.as_ptr(),
                bytes.len() as u64,
                key.as_ptr(),
            )
        } == 0,
        "wrong words or damaged card"
    );
    Ok(())
}
pub fn seal(public: &[u8; 32], ad: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    seal_bounded(public, ad, data, MAX)
}
pub fn seal_history(public: &[u8; 32], ad: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    seal_bounded(public, ad, data, MAX_HISTORY)
}
fn seal_bounded(public: &[u8; 32], ad: &[u8], data: &[u8], limit: usize) -> Result<Vec<u8>> {
    ensure!(
        (1..=limit).contains(&data.len()),
        "invalid component length"
    );
    let key = Zeroizing::new(crypto::random()?);
    let mut bytes = crypto::deliver_key(public, &key)?;
    // SAFETY: bounded input, result specifies the required output capacity.
    let mut len = unsafe { compressBound(data.len() as c_ulong) };
    let mut packed = Zeroizing::new(vec![0; 4 + len as usize]);
    packed[..4].copy_from_slice(&(data.len() as u32).to_be_bytes());
    // SAFETY: zlib has exactly len writable bytes following the prefix.
    ensure!(
        unsafe {
            compress2(
                packed[4..].as_mut_ptr(),
                &mut len,
                data.as_ptr(),
                data.len() as c_ulong,
                6,
            )
        } == 0,
        "compression failed"
    );
    bytes.extend(aead::seal(&key, ad, &packed[..4 + len as usize])?);
    Ok(bytes)
}
pub fn open(recipient: &EphemeralKey, ad: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    open_bounded(recipient, ad, data, MAX)
}
pub fn open_history(
    recipient: &EphemeralKey,
    ad: &[u8],
    data: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    open_bounded(recipient, ad, data, MAX_HISTORY)
}
fn open_bounded(
    recipient: &EphemeralKey,
    ad: &[u8],
    data: &[u8],
    limit: usize,
) -> Result<Zeroizing<Vec<u8>>> {
    // Include the sealed key, authenticated length and AEAD overhead.
    // SAFETY: limit is a small constant within zlib's supported range.
    let bound = unsafe { compressBound(limit as c_ulong) } as usize + 124;
    ensure!(
        (124..=bound).contains(&data.len()),
        "invalid envelope length"
    );
    let key = Zeroizing::new(recipient.receive(&data[..80])?);
    let packed = Zeroizing::new(aead::open(&key, ad, &data[80..])?);
    let size = u32::from_be_bytes(packed[..4].try_into()?) as usize;
    ensure!((1..=limit).contains(&size), "invalid plaintext size");
    let mut output = Zeroizing::new(vec![0; size]);
    let mut len = size as c_ulong;
    // SAFETY: bounded output allocation and authenticated input slice.
    ensure!(
        unsafe {
            uncompress(
                output.as_mut_ptr(),
                &mut len,
                packed[4..].as_ptr(),
                (packed.len() - 4) as c_ulong,
            )
        } == 0
            && len as usize == size,
        "bad compression"
    );
    Ok(output)
}
