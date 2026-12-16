//! Wallets sign typed statements and verify them against independently selected credentials.
//! The encryption helpers seal data and deliver session keys.
pub mod aead;
use anyhow::{Context, Result, ensure};
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
pub use types::{Address, Credential, Id, random};

/// Private local wallet. Only public credentials belong in provider streams.
#[derive(Serialize, Deserialize)]
pub struct Wallet {
    id: Id,
    seed: [u8; 32],
}

impl Wallet {
    /// Decode your own private wallet from a trusted source.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }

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
        cost::count("sign", T::SCHEMA, 1);
        Ok(Signed {
            issuer,
            body,
            signature,
        })
    }
}

/// A signing capability. A client can use a credential without owning the seed.
pub trait Signer {
    fn credential(&self) -> Credential;
    fn id(&self) -> Id {
        self.credential().id
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>>;
}

impl Signer for Wallet {
    fn credential(&self) -> Credential {
        Wallet::credential(self)
    }
    fn id(&self) -> Id {
        Wallet::id(self)
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        Wallet::sign(self, body)
    }
}

impl Drop for Wallet {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.seed);
    }
}

pub trait Statement: Serialize {
    const SCHEMA: &'static str;
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signed<T> {
    pub issuer: Credential,
    pub body: T,
    pub signature: Vec<u8>,
}

pub fn signing_bytes<T: Statement>(issuer: Credential, body: &T) -> Result<Vec<u8>> {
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
pub fn sodium() -> Result<()> {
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
    fn crypto_box_seed_keypair(pk: *mut u8, sk: *mut u8, seed: *const u8) -> i32;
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
impl Drop for EphemeralKey {
    fn drop(&mut self) {
        wipe(&mut self.private)
    }
}
impl EphemeralKey {
    /// Reconstruct a recipient from an independently generated 32-byte random seed.
    pub fn from_seed(seed: &[u8; 32]) -> Result<Self> {
        sodium()?;
        let mut key = Self {
            public: [0; 32],
            private: [0; 32],
        };
        // SAFETY: both outputs and the immutable random seed are 32-byte arrays.
        ensure!(
            unsafe {
                crypto_box_seed_keypair(
                    key.public.as_mut_ptr(),
                    key.private.as_mut_ptr(),
                    seed.as_ptr(),
                )
            } == 0,
            "recipient generation failed"
        );
        Ok(key)
    }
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

/// Erase temporary plaintext after use.
pub fn wipe(bytes: &mut [u8]) {
    zeroize::Zeroize::zeroize(bytes);
}
