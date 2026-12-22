//! Private, single-host trial. One approved instruction per signed IDS item.
//! A restart can reconcile an already dispatched operation without the guest.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use trust_network::{
    Address, Credential, Id, Signed, Statement,
    resources::{Collection, Content, Item, Record},
};

pub const SCHEMA: &str = "trial/parts-operation/1";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Action {
    Stock,
    Reserve,
    Cancel,
    Buy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub operation: Id,
    pub session: Id,
    pub provider: Credential,
    pub persona: Credential,
    pub action: Action,
    pub part: u32,
    pub price: u64,
    pub ceiling: u64,
    pub through: u64,
    pub hold: Option<Id>,
}
impl Request {
    pub fn item(&self) -> Result<Item> {
        let key = Address::of(&serde_json::to_vec(&self.operation)?);
        Ok(Collection::named(self.persona.id, "orders").item(key))
    }
    pub fn review(&self) -> String {
        format!(
            "{:?} part {} · provider {} · payer {} · price {} · limit {} credits · through {} · hold {} · operation {}",
            self.action,
            self.part,
            self.provider.id,
            self.persona.id,
            self.price,
            self.ceiling,
            self.through,
            self.hold
                .map_or_else(|| "none".to_owned(), |id| id.to_string()),
            self.operation
        )
    }
    pub fn verify(&self, claim: &Signed<Record>) -> Result<()> {
        Record::verify(claim, self.persona, self.item()?, SCHEMA)?;
        ensure!(
            claim.body.revision == 1
                && claim.body.content == Content::Value(serde_json::to_vec(self)?),
            "approval mismatch"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ResultCode {
    Stock,
    Reserved,
    Cancelled,
    Purchased,
    Expired,
    Rejected,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub request: Address,
    pub result: ResultCode,
    pub charged: u64,
    pub available: Option<u32>,
    pub unit: Option<u64>,
    pub until: Option<u64>,
}
impl Statement for Receipt {
    const SCHEMA: &'static str = "trial/parts-receipt/1";
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Denied,
    Unavailable,
    Pending,
    Failed(ResultCode),
    Completed(Signed<Receipt>),
    Uncertain,
}
impl Outcome {
    pub fn stock(&self) -> Option<u32> {
        match self {
            Self::Completed(r) if r.body.result == ResultCode::Stock => r.body.available,
            _ => None,
        }
    }
}

fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap();
    let tmp = parent.join(Id::new()?.to_string());
    let mut f = fs::OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    let linked = fs::hard_link(&tmp, path);
    fs::remove_file(tmp)?;
    linked?;
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

pub struct Host {
    home: PathBuf,
    persona: Credential,
    provider: Credential,
    session: Id,
}

impl Host {
    pub fn open(home: &Path, persona: Credential, provider: Credential) -> Result<Self> {
        fs::create_dir_all(home)?;
        Ok(Self {
            home: home.into(),
            persona,
            provider,
            session: Id::new()?,
        })
    }
    pub fn offer(
        &self,
        action: Action,
        part: u32,
        price: u64,
        ceiling: u64,
        through: u64,
        hold: Option<Id>,
    ) -> Result<Request> {
        ensure!(
            price <= ceiling && matches!(action, Action::Buy | Action::Cancel) == hold.is_some(),
            "invalid terms"
        );
        Ok(Request {
            operation: Id::new()?,
            session: self.session,
            provider: self.provider,
            persona: self.persona,
            action,
            part,
            price,
            ceiling,
            through,
            hold,
        })
    }
    fn path(&self, id: Id, kind: &str) -> PathBuf {
        self.home.join(format!("{id}.{kind}"))
    }

    /// The trusted confirmation receives exactly the request that will be signed.
    /// Declining and a known disconnection have no remote effect.
    pub fn approve(
        &self,
        r: &Request,
        now: u64,
        connected: bool,
        confirm: impl FnOnce(&str) -> bool,
        sign: impl FnOnce(&Path) -> Result<Signed<Record>>,
    ) -> Result<Outcome> {
        ensure!(
            r.session == self.session
                && r.persona == self.persona
                && r.provider == self.provider
                && r.price <= r.ceiling
                && now <= r.through,
            "wrong scope or expired review"
        );
        if !connected {
            return Ok(Outcome::Unavailable);
        }
        if !confirm(&r.review()) {
            return Ok(Outcome::Denied);
        }
        let path = self.path(r.operation, "request");
        save(&path, &serde_json::to_vec(r)?)?;
        let claim = sign(&path)?;
        r.verify(&claim)?;
        save(
            &self.path(r.operation, "approval"),
            &serde_json::to_vec(&claim)?,
        )?;
        Ok(Outcome::Pending)
    }

    fn load(&self, id: Id) -> Result<(Request, Signed<Record>)> {
        let r: Request = serde_json::from_slice(&fs::read(self.path(id, "request"))?)?;
        let approval = serde_json::from_slice(&fs::read(self.path(id, "approval"))?)?;
        ensure!(
            r.operation == id && r.provider == self.provider && r.persona == self.persona,
            "different account"
        );
        r.verify(&approval)?;
        Ok((r, approval))
    }
    /// Never submit a second command from a redraw or to resolve a timeout.
    pub fn dispatch(
        &self,
        id: Id,
        now: u64,
        send: impl FnOnce(&Signed<Record>) -> Result<Option<Signed<Receipt>>>,
    ) -> Result<Outcome> {
        let (r, approval) = self.load(id)?;
        ensure!(
            r.session == self.session && now <= r.through,
            "stale session"
        );
        save(&self.path(id, "sent"), &[])?;
        match send(&approval) {
            Ok(Some(receipt)) => self.accept(&r, &approval, receipt),
            _ => Ok(Outcome::Pending),
        }
    }

    pub fn reconcile(
        &self,
        id: Id,
        status: impl FnOnce(Address) -> Result<Option<Signed<Receipt>>>,
    ) -> Result<Outcome> {
        let (r, approval) = self.load(id)?;
        let file = self.path(id, "receipt");
        if file.try_exists()? {
            let receipt = serde_json::from_slice(&fs::read(file)?)?;
            Self::check(&r, &approval, &receipt)?;
            return Ok(Self::outcome(receipt));
        }
        if !self.path(id, "sent").try_exists()? {
            return Ok(Outcome::Denied);
        }
        match status(approval.reference()?) {
            Ok(Some(receipt)) => self.accept(&r, &approval, receipt),
            _ => Ok(Outcome::Uncertain),
        }
    }
    fn check(r: &Request, claim: &Signed<Record>, signed: &Signed<Receipt>) -> Result<()> {
        signed.verify(r.provider)?;
        let a = &signed.body;
        ensure!(
            a.request == claim.reference()? && a.charged <= r.ceiling,
            "unrelated or excessive receipt"
        );
        use ResultCode::*;
        let success = matches!(
            (r.action, a.result),
            (Action::Stock, Stock)
                | (Action::Reserve, Reserved)
                | (Action::Cancel, Cancelled)
                | (Action::Buy, Purchased)
        );
        ensure!(
            (success && a.charged == r.price)
                || (matches!(a.result, Rejected | Expired) && a.charged == 0),
            "unexpected disposition"
        );
        ensure!(
            a.available.is_some() == (a.result == Stock)
                && a.unit.is_some() == (a.result == Stock)
                && a.until.is_some() == (a.result == Reserved),
            "invalid result fields"
        );
        Ok(())
    }
    fn accept(
        &self,
        r: &Request,
        approval: &Signed<Record>,
        receipt: Signed<Receipt>,
    ) -> Result<Outcome> {
        Self::check(r, approval, &receipt)?;
        save(
            &self.path(r.operation, "receipt"),
            &serde_json::to_vec(&receipt)?,
        )?;
        Ok(Self::outcome(receipt))
    }
    fn outcome(receipt: Signed<Receipt>) -> Outcome {
        match receipt.body.result {
            ResultCode::Rejected | ResultCode::Expired => Outcome::Failed(receipt.body.result),
            _ => Outcome::Completed(receipt),
        }
    }
}
