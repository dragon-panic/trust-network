//! Public attachment data with an independently compared fingerprint.
use super::{Authority, ConnectionMethod};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "tn/invitation/1";
const PREFIX: &str = "tn:join:1:";
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub id: Id,
    pub expires: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invitation {
    pub format: String,
    pub issuer: Credential,
    pub bootstrap: ConnectionMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enrollment: Option<Reference>,
}
impl Invitation {
    pub fn new(authority: &Authority) -> Result<Self> {
        Ok(Self {
            format: FORMAT.into(),
            issuer: authority.issuer,
            bootstrap: authority.connection_method()?,
            enrollment: None,
        })
    }
    pub fn fingerprint(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }
    pub fn link(&self) -> Result<String> {
        use std::fmt::Write;
        let mut output = String::from(PREFIX);
        for byte in serde_json::to_vec(self)? {
            write!(output, "{byte:02x}")?;
        }
        Ok(output)
    }
    pub fn parse(input: &str) -> Result<Self> {
        ensure!(input.len() <= 16384, "oversize invitation");
        let text = input.trim();
        let value: Self = if let Some(hex) = text.strip_prefix(PREFIX) {
            ensure!(
                hex.len() % 2 == 0 && hex.bytes().all(|c| c.is_ascii_hexdigit()),
                "invalid invitation link"
            );
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()?;
            serde_json::from_slice(&bytes)?
        } else {
            serde_json::from_str(text)?
        };
        ensure!(value.format == FORMAT, "unsupported invitation format");
        Ok(value)
    }
    /// Call only after the participant compares the expected digest independently.
    pub fn verify(&self, expected: Address) -> Result<Authority> {
        ensure!(
            self.format == FORMAT && self.fingerprint()? == expected,
            "invitation fingerprint mismatch"
        );
        let authority = Authority::bootstrap(self.issuer, &self.bootstrap)?;
        ensure!(
            authority.resolve(self.issuer.id)?.credential == self.issuer,
            "unconfirmed network pin"
        );
        Ok(authority)
    }
}
