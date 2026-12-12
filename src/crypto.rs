//! A concrete lab profile. Signing credentials can change independently of GUIDs.
use anyhow::{Context, Result, anyhow, ensure};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fmt, sync::OnceLock};

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::getrandom(&mut bytes).map_err(|e| anyhow!("OS randomness: {e}"))?;
    Ok(bytes)
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Id([u8; 16]);
impl Id {
    pub(crate) fn for_obligation(reference: Address) -> Self {
        let mut bytes = [0; 16];
        bytes.copy_from_slice(&reference.as_bytes()[..16]);
        Self(bytes)
    }
    pub fn new() -> Result<Self> {
        let mut id: [u8; 16] = random()?;
        id[6] = (id[6] & 0x0f) | 0x40;
        id[8] = (id[8] & 0x3f) | 0x80;
        Ok(Self(id))
    }
}
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, b) in self.0.iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                write!(f, "-")?;
            }
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Address([u8; 32]);
impl Address {
    pub fn from_bytes(raw: [u8; 32]) -> Self {
        Self(raw)
    }
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
}
impl std::str::FromStr for Address {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        ensure!(
            s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()),
            "expected a 64-digit SHA-256 address"
        );
        let mut bytes = [0; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&s[2 * i..2 * i + 2], 16)?;
        }
        Ok(Self(bytes))
    }
}
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credential {
    pub id: Id,
    pub key: [u8; 32],
}

/// Private local wallet. Only public credentials belong in provider streams.
#[derive(Serialize, Deserialize)]
pub struct Wallet {
    id: Id,
    seed: [u8; 32],
}

impl Wallet {
    pub fn new() -> Result<Self> {
        Self::for_id(Id::new()?)
    }
    pub fn for_id(id: Id) -> Result<Self> {
        Ok(Self {
            id,
            seed: random()?,
        })
    }
    pub fn id(&self) -> Id {
        self.id
    }
    fn key(&self) -> SigningKey {
        SigningKey::from_bytes(&self.seed)
    }
    pub fn credential(&self) -> Credential {
        Credential {
            id: self.id,
            key: self.key().verifying_key().to_bytes(),
        }
    }
    pub fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        let issuer = self.credential();
        let signature = self
            .key()
            .sign(&signing_bytes(issuer, &body)?)
            .to_bytes()
            .to_vec();
        Ok(Signed {
            issuer,
            body,
            signature,
        })
    }
}

pub trait Statement: Serialize {
    const SCHEMA: &'static str;
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed<T> {
    pub issuer: Credential,
    pub body: T,
    pub signature: Vec<u8>,
}

fn signing_bytes<T: Statement>(issuer: Credential, body: &T) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        "trust-internet-lab/1",
        T::SCHEMA,
        issuer,
        body,
    ))?)
}
impl<T: Statement> Signed<T> {
    pub fn verify(&self, expected: Credential) -> Result<()> {
        ensure!(
            expected == self.issuer,
            "unrecognized signer for {}",
            T::SCHEMA
        );
        let key = VerifyingKey::from_bytes(&expected.key)?;
        key.verify_strict(
            &signing_bytes(expected, &self.body)?,
            &Signature::from_slice(&self.signature)?,
        )
        .context("invalid claim signature")
    }
    pub fn reference(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }
}

#[link(name = "sodium")]
unsafe extern "C" {
    fn sodium_init() -> i32;
    fn crypto_secretbox_easy(c: *mut u8, m: *const u8, len: u64, n: *const u8, k: *const u8)
    -> i32;
    fn crypto_secretbox_open_easy(
        m: *mut u8,
        c: *const u8,
        len: u64,
        n: *const u8,
        k: *const u8,
    ) -> i32;
}
pub(crate) fn sodium() -> Result<()> {
    static INIT: OnceLock<bool> = OnceLock::new();
    // SAFETY: sodium_init takes no pointers and may be called more than once.
    ensure!(
        *INIT.get_or_init(|| unsafe { sodium_init() } >= 0),
        "libsodium initialization failed"
    );
    Ok(())
}

/// Layout: 24-byte random nonce followed by the authenticated ciphertext.
pub fn seal(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    sodium()?;
    let nonce: [u8; 24] = random()?;
    let mut out = vec![
        0;
        plaintext
            .len()
            .checked_add(40)
            .context("message too large")?
    ];
    out[..24].copy_from_slice(&nonce);
    // SAFETY: the ciphertext buffer has plaintext length + 16 writable bytes;
    // the nonce and key arrays have the sizes required by crypto_secretbox.
    let code = unsafe {
        crypto_secretbox_easy(
            out[24..].as_mut_ptr(),
            plaintext.as_ptr(),
            plaintext.len() as u64,
            nonce.as_ptr(),
            key.as_ptr(),
        )
    };
    ensure!(code == 0, "encryption failed");
    Ok(out)
}
pub fn open(key: &[u8; 32], ciphertext: &[u8]) -> Result<Vec<u8>> {
    sodium()?;
    ensure!(ciphertext.len() >= 40, "truncated ciphertext");
    let mut out = vec![0; ciphertext.len() - 40];
    // SAFETY: the first 24 bytes supply the nonce, the rest include a 16-byte
    // authenticator. The output buffer fits exactly the recovered plaintext.
    let code = unsafe {
        crypto_secretbox_open_easy(
            out.as_mut_ptr(),
            ciphertext[24..].as_ptr(),
            (ciphertext.len() - 24) as u64,
            ciphertext.as_ptr(),
            key.as_ptr(),
        )
    };
    ensure!(code == 0, "ciphertext authentication failed");
    Ok(out)
}

#[link(name = "sodium")]
unsafe extern "C" {
    fn crypto_box_keypair(pk: *mut u8, sk: *mut u8) -> i32;
    fn crypto_box_seal(c: *mut u8, m: *const u8, len: u64, pk: *const u8) -> i32;
    fn crypto_box_seal_open(
        m: *mut u8,
        c: *const u8,
        len: u64,
        pk: *const u8,
        sk: *const u8,
    ) -> i32;
}
/// A disposable recipient for the symmetric key of a single circuit.
pub struct EphemeralKey {
    pub public: [u8; 32],
    private: [u8; 32],
}
impl EphemeralKey {
    pub fn generate() -> Result<Self> {
        sodium()?;
        let mut key = Self {
            public: [0; 32],
            private: [0; 32],
        };
        // SAFETY: both output arrays have crypto_box key length.
        ensure!(
            unsafe { crypto_box_keypair(key.public.as_mut_ptr(), key.private.as_mut_ptr()) } == 0,
            "ephemeral key generation failed"
        );
        Ok(key)
    }
    pub fn receive(&self, sealed: &[u8]) -> Result<[u8; 32]> {
        ensure!(sealed.len() == 80, "invalid sealed session key");
        let mut key = [0; 32];
        // SAFETY: 80 sealed bytes open into 32 output bytes with this keypair.
        ensure!(
            unsafe {
                crypto_box_seal_open(
                    key.as_mut_ptr(),
                    sealed.as_ptr(),
                    80,
                    self.public.as_ptr(),
                    self.private.as_ptr(),
                )
            } == 0,
            "session key authentication failed"
        );
        Ok(key)
    }
}
pub fn deliver_key(public: &[u8; 32], key: &[u8; 32]) -> Result<Vec<u8>> {
    sodium()?;
    let mut sealed = vec![0; 80];
    // SAFETY: crypto_box_seal adds 48 bytes to the 32-byte message.
    ensure!(
        unsafe { crypto_box_seal(sealed.as_mut_ptr(), key.as_ptr(), 32, public.as_ptr()) } == 0,
        "session key delivery failed"
    );
    Ok(sealed)
}
