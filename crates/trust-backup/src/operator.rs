//! Owner-local export between the quiescent node and the trusted terminal.
use super::*;
use std::collections::BTreeMap;
pub type Files = BTreeMap<String, String>;
#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Cutoff {
    pub network: Credential,
    pub ids: Credential,
    pub retired: bool,
    pub directory: Address,
    pub histories: Address,
    pub streams: BTreeMap<String, u64>,
    pub definitions: Files,
}
impl Statement for Cutoff {
    const SCHEMA: &'static str = "tn/operator-cutoff/1";
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operator {
    pub network: Signed<Cutoff>,
    pub ids: Signed<Cutoff>,
    pub directory: Files,
}
impl Operator {
    pub fn verify(&self, bulk: Option<&Files>) -> Result<()> {
        let c = &self.network.body;
        self.network.verify(c.network)?;
        self.ids.verify(c.ids)?;
        ensure!(
            c == &self.ids.body && c.directory == digest(&self.directory)?,
            "inconsistent operator cutoff"
        );
        if let Some(bytes) = bulk {
            ensure!(
                digest(bytes)? == c.histories,
                "IDS archive differs from cutoff"
            );
        }
        Ok(())
    }
}
pub fn digest(files: &Files) -> Result<Address> {
    Ok(Address::of(&serde_json::to_vec(files)?))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub id: Id,
    pub label: String,
    pub credential: Credential,
    pub sealed: Vec<u8>,
}
impl Package {
    fn ad(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(&(
            "tn/ed25519-recipient/1",
            "software signing key",
            self.id,
            &self.label,
            self.credential,
        ))?)
    }
    pub fn wrap(label: String, wallet: &Wallet, recipient: &[u8; 32]) -> Result<Self> {
        let mut p = Self {
            id: Id::new()?,
            label,
            credential: wallet.credential(),
            sealed: vec![],
        };
        let mut raw = Zeroizing::new(Vec::with_capacity(512));
        serde_json::to_writer(&mut *raw, wallet)?;
        p.sealed = seal(recipient, &p.ad()?, &raw)?;
        Ok(p)
    }
    pub fn wallet(&self, recipient: &EphemeralKey) -> Result<Wallet> {
        let wallet = Wallet::from_json(&open(recipient, &self.ad()?, &self.sealed)?)?;
        ensure!(wallet.credential() == self.credential, "wrong key package");
        Ok(wallet)
    }
}
#[derive(Serialize, Deserialize)]
pub struct Export {
    pub operator: Operator,
    pub keys: Vec<Package>,
    pub bulk: Files,
}

/// Binary values share the cutoff's canonical string map with JSON histories.
pub fn encode_payload(input: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(input.len() * 2);
    for &b in input {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}
pub fn decode_payload(input: &str) -> Result<Vec<u8>> {
    ensure!(
        input.is_ascii() && input.len().is_multiple_of(2),
        "invalid encoded payload"
    );
    (0..input.len())
        .step_by(2)
        .map(|i| Ok(u8::from_str_radix(&input[i..i + 2], 16)?))
        .collect()
}
