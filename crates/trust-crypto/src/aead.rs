//! XChaCha20-Poly1305-IETF combined mode, prefixed by a random nonce.
use anyhow::{Context, Result, ensure};
use std::ptr::{null, null_mut};
#[link(name = "sodium")]
unsafe extern "C" {
    fn crypto_aead_xchacha20poly1305_ietf_encrypt(
        c: *mut u8,
        clen: *mut u64,
        m: *const u8,
        mlen: u64,
        ad: *const u8,
        adlen: u64,
        nsec: *const u8,
        nonce: *const u8,
        key: *const u8,
    ) -> i32;
    fn crypto_aead_xchacha20poly1305_ietf_decrypt(
        m: *mut u8,
        mlen: *mut u64,
        nsec: *mut u8,
        c: *const u8,
        clen: u64,
        ad: *const u8,
        adlen: u64,
        nonce: *const u8,
        key: *const u8,
    ) -> i32;
}
pub fn seal(key: &[u8; 32], ad: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    super::sodium()?;
    let nonce = super::random::<24>()?;
    let mut out = vec![0; message.len().checked_add(40).context("oversize message")?];
    out[..24].copy_from_slice(&nonce);
    // SAFETY: output after the prefix has room for the message and a 16 byte tag.
    // Key and nonce have the required lengths, nsec and length output are unused.
    let result = unsafe {
        crypto_aead_xchacha20poly1305_ietf_encrypt(
            out[24..].as_mut_ptr(),
            null_mut(),
            message.as_ptr(),
            message.len() as u64,
            ad.as_ptr(),
            ad.len() as u64,
            null(),
            nonce.as_ptr(),
            key.as_ptr(),
        )
    };
    ensure!(result == 0, "encryption failed");
    Ok(out)
}
pub fn open(key: &[u8; 32], ad: &[u8], bytes: &[u8]) -> Result<Vec<u8>> {
    super::sodium()?;
    ensure!(bytes.len() >= 40, "truncated ciphertext");
    let mut out = vec![0; bytes.len() - 40];
    // SAFETY: input holds a 24 byte nonce, ciphertext and 16 byte tag.
    // Output fits the entire plaintext and all pointers remain live during the call.
    let result = unsafe {
        crypto_aead_xchacha20poly1305_ietf_decrypt(
            out.as_mut_ptr(),
            null_mut(),
            null_mut(),
            bytes[24..].as_ptr(),
            (bytes.len() - 24) as u64,
            ad.as_ptr(),
            ad.len() as u64,
            bytes.as_ptr(),
            key.as_ptr(),
        )
    };
    ensure!(result == 0, "private value authentication failed");
    Ok(out)
}
