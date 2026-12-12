//! Kerux CAS Wire v1 stored bytes. The block hash covers nonce, ciphertext and tag.
use super::Mode;
use crate::crypto::{self, Address};
use anyhow::{Result, ensure};
use std::ptr;

const AAD: &[u8] = b"kerux-cas-v1";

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
        npub: *const u8,
        k: *const u8,
    ) -> i32;
    fn crypto_aead_xchacha20poly1305_ietf_decrypt(
        m: *mut u8,
        mlen: *mut u64,
        nsec: *mut u8,
        c: *const u8,
        clen: u64,
        ad: *const u8,
        adlen: u64,
        npub: *const u8,
        k: *const u8,
    ) -> i32;
}

pub(super) fn seal(mode: Mode, key: &[u8; 32], kind: u8, payload: &[u8]) -> Result<Vec<u8>> {
    with_nonce(mode, key, &crypto::random()?, kind, payload)
}

fn with_nonce(
    mode: Mode,
    key: &[u8; 32],
    nonce: &[u8; 24],
    kind: u8,
    payload: &[u8],
) -> Result<Vec<u8>> {
    crypto::sodium()?;
    ensure!(
        payload.len() <= mode.capacity(),
        "CAS payload exceeds block"
    );
    let mut plain = vec![0; mode.size() - 40];
    plain[0] = kind;
    plain[1..5].copy_from_slice(&(payload.len() as u32).to_be_bytes());
    plain[5..5 + payload.len()].copy_from_slice(payload);
    let mut stored = vec![0; mode.size()];
    stored[..24].copy_from_slice(nonce);
    // SAFETY: the output after the nonce fits plaintext plus the 16-byte tag.
    // All inputs live through the call and have the indicated lengths.
    let result = unsafe {
        crypto_aead_xchacha20poly1305_ietf_encrypt(
            stored[24..].as_mut_ptr(),
            ptr::null_mut(),
            plain.as_ptr(),
            plain.len() as u64,
            AAD.as_ptr(),
            AAD.len() as u64,
            ptr::null(),
            nonce.as_ptr(),
            key.as_ptr(),
        )
    };
    ensure!(result == 0, "CAS encryption failed");
    Ok(stored)
}

pub(super) struct Opened {
    pub mode: Mode,
    pub kind: u8,
    pub payload: Vec<u8>,
}

pub(super) fn open(address: Address, key: &[u8; 32], stored: &[u8]) -> Result<Opened> {
    let mode = Mode::from_size(stored.len())?;
    ensure!(Address::of(stored) == address, "wrong CAS block digest");
    crypto::sodium()?;
    let mut plain = vec![0; stored.len() - 40];
    // SAFETY: the validated size includes the 24-byte nonce and the 16-byte tag.
    // The plaintext buffer fits the maximum decrypted length.
    let result = unsafe {
        crypto_aead_xchacha20poly1305_ietf_decrypt(
            plain.as_mut_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            stored[24..].as_ptr(),
            (stored.len() - 24) as u64,
            AAD.as_ptr(),
            AAD.len() as u64,
            stored.as_ptr(),
            key.as_ptr(),
        )
    };
    ensure!(result == 0, "CAS block authentication failed");
    let kind = plain[0];
    let used = u32::from_be_bytes(plain[1..5].try_into()?) as usize;
    ensure!(
        used <= mode.capacity() && plain[5 + used..].iter().all(|b| *b == 0),
        "invalid CAS padding or length"
    );
    plain.copy_within(5..5 + used, 0);
    plain.truncate(used);
    Ok(Opened {
        mode,
        kind,
        payload: plain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_inline_and_composite_vectors() -> Result<()> {
        let key = std::array::from_fn(|i| i as u8);
        let nonce = std::array::from_fn(|i| i as u8);
        let empty = with_nonce(Mode::Small, &key, &nonce, 1, &[0; 16])?;
        assert_eq!(
            Address::of(&empty).to_string(),
            "3c9fb7b67f0b8bd889f3e512c045d11c9e30ba4f0d46f0fbd8565ec683350fd8"
        );
        let mut empty_file = Vec::new();
        let empty_stats = crate::cas::read(
            &crate::cas::Share {
                root: Address::of(&empty),
                key,
            },
            None,
            |_| Ok(empty.clone()),
            &mut empty_file,
        )?;
        assert!(empty_file.is_empty());
        assert_eq!((empty_stats.index_blocks, empty_stats.data_blocks), (1, 0));
        let mut inline = vec![0; 16];
        inline[7] = 2;
        inline.extend(b"ab");
        let child = with_nonce(
            Mode::Small,
            &key,
            &std::array::from_fn(|i| 24 + i as u8),
            1,
            &inline,
        )?;
        let child_root = Address::of(&child);
        assert_eq!(
            child_root.to_string(),
            "2566cc3efc6fe749ba54b04d793a3cd3e6e976f4df9f38457f6c5e71e840ea50"
        );
        let parent_key = std::array::from_fn(|i| 32 + i as u8);
        let mut composite = vec![0; 25];
        composite[8] = 4;
        composite[24] = 2;
        for _ in 0..2 {
            composite.extend(child_root.as_bytes());
            composite.extend(key);
            composite.extend(2u64.to_be_bytes());
        }
        let parent = with_nonce(Mode::Small, &parent_key, &nonce, 4, &composite)?;
        let root = Address::of(&parent);
        assert_eq!(
            root.to_string(),
            "090c2e4d78182f85cbb9aa80c6587a45ca2e37c1ceade56767c3e4721f7e7472"
        );
        let share = crate::cas::Share {
            root,
            key: parent_key,
        };
        let fetch = |address| {
            if address == root {
                Ok(parent.clone())
            } else if address == child_root {
                Ok(child.clone())
            } else {
                anyhow::bail!("unknown address")
            }
        };
        let mut full = Vec::new();
        crate::cas::read(&share, None, fetch, &mut full)?;
        assert_eq!(full, b"abab");
        let mut slice = Vec::new();
        crate::cas::read(&share, Some(1..3), fetch, &mut slice)?;
        assert_eq!(slice, b"ba");
        Ok(())
    }
}
