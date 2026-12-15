//! Participant backup and authenticated recovery card. Only trusted local
//! tools need this format. Providers never parse the plaintext.
mod envelope;
pub mod operator;
#[cfg(test)]
mod tests;
use anyhow::{Result, ensure};
use client::recovery::{Route, Terms};
use crypto::{Address, Credential, EphemeralKey, Id, Signed, Statement, Wallet};
pub use envelope::{
    MAX_HISTORY, MAX_HISTORY_ENVELOPE, hmac, open, open_history, seal, seal_history, verify_tag,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const FORMAT: &str = "tn/kit/1";
const WORDS: &str = include_str!("words.txt");
pub type Entropy = [u8; 24];

pub fn encode(bytes: &Entropy) -> Result<Zeroizing<String>> {
    let words: Vec<_> = WORDS.split_ascii_whitespace().collect();
    let mut text = Zeroizing::new(String::with_capacity(512));
    for byte in bytes.iter().chain(&Address::of(bytes).as_bytes()[..2]) {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(words[*byte as usize]);
    }
    Ok(text)
}
pub fn decode(text: &[u8]) -> Result<Zeroizing<Entropy>> {
    let words: Vec<_> = WORDS.split_ascii_whitespace().collect();
    let mut input = std::str::from_utf8(text)?.split_ascii_whitespace();
    let mut bytes = Zeroizing::new([0; 26]);
    for b in bytes.iter_mut() {
        let word = input.next().unwrap_or_default();
        *b = words
            .iter()
            .position(|w| w.eq_ignore_ascii_case(word))
            .ok_or_else(|| anyhow::anyhow!("invalid words"))? as u8;
    }
    ensure!(
        input.next().is_none() && bytes[24..] == Address::of(&bytes[..24]).as_bytes()[..2],
        "invalid word checksum"
    );
    Ok(Zeroizing::new(bytes[..24].try_into()?))
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub route: Route,
    pub agreement: Id,
    pub terms: Terms,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardBody {
    pub format: String,
    pub salt: [u8; 32],
    pub signer: Credential,
    pub minimum: Signed<Checkpoint>,
    pub providers: Vec<Pin>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub body: CardBody,
    pub tag: [u8; 32],
}
pub struct Kit {
    prk: Zeroizing<[u8; 32]>,
    salt: [u8; 32],
}
impl Kit {
    pub fn derive(entropy: &Entropy, salt: [u8; 32]) -> Result<Self> {
        Ok(Self {
            prk: Zeroizing::new(hmac(&salt, entropy)?),
            salt,
        })
    }
    fn expand(&self, info: &impl Serialize) -> Result<Zeroizing<[u8; 32]>> {
        let mut data = serde_json::to_vec(info)?;
        data.push(1);
        Ok(Zeroizing::new(hmac(&self.prk, &data)?))
    }
    pub fn authority(&self, provider: Credential, id: Id) -> Result<Wallet> {
        let identity = self.expand(&(FORMAT, "identity", provider, id))?;
        let seed = self.expand(&(FORMAT, "possession", provider, id))?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(256));
        #[derive(Serialize)]
        struct Parts<'a> {
            id: &'a [u8],
            seed: &'a [u8],
        }
        serde_json::to_writer(
            &mut *bytes,
            &Parts {
                id: &identity[..16],
                seed: &seed[..],
            },
        )?;
        Wallet::from_json(&bytes)
    }
    pub fn recipient(&self) -> Result<EphemeralKey> {
        let seed = self.expand(&(FORMAT, "recipient"))?;
        EphemeralKey::from_seed(&seed)
    }
    pub fn card(&self, minimum: Signed<Checkpoint>, providers: Vec<Pin>) -> Result<Card> {
        let body = CardBody {
            format: FORMAT.into(),
            salt: self.salt,
            signer: minimum.issuer,
            minimum,
            providers,
        };
        let key = self.expand(&(FORMAT, "card"))?;
        let tag = hmac(&key, &serde_json::to_vec(&body)?)?;
        Ok(Card { body, tag })
    }
}
impl Card {
    pub fn unlock(&self, entropy: &Entropy) -> Result<Kit> {
        let body = &self.body;
        let kit = Kit::derive(entropy, body.salt)?;
        let key = kit.expand(&(FORMAT, "card"))?;
        verify_tag(&key, &serde_json::to_vec(body)?, &self.tag)?;
        ensure!(
            body.format == FORMAT
                && (1..=8).contains(&body.providers.len())
                && body.minimum.body.generation > 0,
            "unsupported recovery card"
        );
        body.minimum.verify(body.signer)?;
        for (i, p) in body.providers.iter().enumerate() {
            p.route.verify(p.route.issuer)?;
            p.terms.unattended()?;
            ensure!(
                !body.providers[..i]
                    .iter()
                    .any(|old| old.route.body.service.id == p.route.body.service.id
                        || old.agreement == p.agreement),
                "duplicate provider or agreement"
            );
        }
        Ok(kit)
    }
}

pub fn binding(
    provider: Credential,
    agreement: Id,
    version: u64,
    previous: Option<Address>,
) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        "tn/copy/1",
        provider,
        agreement,
        version,
        previous,
    ))?)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub generation: u64,
    pub manifest: Address,
}
impl Statement for Checkpoint {
    const SCHEMA: &'static str = "tn/checkpoint/1";
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub generation: u64,
    pub ancestors: Vec<Address>,
    pub components: Vec<(String, u64, Address)>,
}
impl Statement for Manifest {
    const SCHEMA: &'static str = "tn/manifest/1";
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub manifest: Signed<Manifest>,
    pub parts: Vec<(String, Vec<u8>)>,
}
fn describe(parts: &[(String, Vec<u8>)]) -> Result<Vec<(String, u64, Address)>> {
    let mut names = std::collections::BTreeSet::new();
    ensure!((1..=64).contains(&parts.len()), "invalid backup contents");
    parts
        .iter()
        .map(|(name, data)| {
            ensure!(
                names.insert(name) && !name.is_empty(),
                "duplicate component"
            );
            Ok((name.clone(), data.len() as u64, Address::of(data)))
        })
        .collect()
}
impl Bundle {
    pub fn build(
        signer: &Wallet,
        ancestors: Vec<Address>,
        parts: Vec<(String, Vec<u8>)>,
    ) -> Result<Self> {
        let components = describe(&parts)?;
        let manifest = signer.sign(Manifest {
            generation: ancestors.len() as u64 + 1,
            ancestors,
            components,
        })?;
        Ok(Self { manifest, parts })
    }
    pub fn history(&self) -> Result<Vec<Address>> {
        let mut hashes = self.manifest.body.ancestors.clone();
        hashes.push(self.manifest.reference()?);
        Ok(hashes)
    }
    pub fn checkpoint(&self, signer: &Wallet) -> Result<Signed<Checkpoint>> {
        self.manifest.verify(signer.credential())?;
        signer.sign(Checkpoint {
            generation: self.manifest.body.generation,
            manifest: self.manifest.reference()?,
        })
    }
    pub fn verify(&self, floor: &Signed<Checkpoint>) -> Result<()> {
        floor.verify(floor.issuer)?;
        self.manifest.verify(floor.issuer)?;
        let m = &self.manifest.body;
        ensure!(
            m.components == describe(&self.parts)? && m.generation == m.ancestors.len() as u64 + 1,
            "damaged snapshot"
        );
        ensure!(
            m.generation >= floor.body.generation && floor.body.generation > 0,
            "rollback before card checkpoint"
        );
        ensure!(
            self.history()?[floor.body.generation as usize - 1] == floor.body.manifest,
            "conflicting checkpoint"
        );
        Ok(())
    }
}
pub fn compatible(a: &Bundle, b: &Bundle) -> Result<()> {
    let x = a.history()?;
    let y = b.history()?;
    ensure!(
        a.manifest.issuer == b.manifest.issuer && (x.starts_with(&y) || y.starts_with(&x)),
        "conflicting backup histories"
    );
    Ok(())
}
