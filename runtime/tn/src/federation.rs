//! Local names and delivery tracking. Authority comes from the two directories.
use crate::{
    Session,
    local::{Home, Pin, label, load, names, private_dir, save},
    private::save_transfer,
};
use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::File,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Authority, Id, Signed,
    federation::{self, Agreement, Decision, Receipt, Terms},
    local_operator,
};

#[derive(Subcommand)]
pub enum Action {
    /// Compare a local attachment with the operator's current peer authority.
    Peer {
        #[arg(required_unless_present = "guid", conflicts_with = "guid")]
        name: Option<String>,
        /// Inspect a peer by network GUID without a participant attachment.
        #[arg(long)]
        guid: Option<Id>,
    },
    /// Ask the local operator to select the attached peer key for future decisions.
    ReplacePeer {
        name: String,
        /// Expected operator peer revision reported by federation peer.
        #[arg(long)]
        revision: u64,
        /// SHA-256 fingerprint of the operator's previous peer key.
        #[arg(long)]
        previous: Address,
        /// Independently verified SHA-256 fingerprint of the attached key.
        #[arg(long)]
        next: Address,
    },
    /// Ask the local operator to sign one record, valid for a day by default.
    Offer {
        peer: String,
        #[arg(long, required_unless_present = "subject", conflicts_with = "subject")]
        identity: Option<String>,
        #[arg(long)]
        subject: Option<Id>,
        #[arg(long)]
        collection: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        through: Option<u64>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Verify without accepting.
    Inspect {
        file: PathBuf,
        #[arg(long)]
        peer: String,
    },
    /// Accept an offer, renewal or withdrawal and issue a receipt.
    Accept {
        file: PathBuf,
        #[arg(long)]
        peer: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Record the recipient's signed decision.
    Ack {
        name: String,
        receipt: PathBuf,
    },
    List,
    /// Reissue the last exchange file without changing any decision.
    Show {
        name: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Send a fresh revision of an outbound agreement.
    Refresh {
        name: String,
        #[arg(long)]
        through: Option<u64>,
        #[arg(long)]
        out: PathBuf,
    },
    /// End an outbound agreement or stop relying on an inbound record.
    Withdraw {
        name: String,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Serialize, Deserialize)]
struct Entry {
    peer: String,
    outgoing: bool,
    agreement: Signed<Agreement>,
    receipt: Option<Signed<Receipt>>,
}
fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
impl Entry {
    fn view(&self, name: &str) -> Result<Value> {
        let a = &self.agreement;
        let b = &a.body;
        let expired = !b.withdraw && now()? > b.through;
        Ok(
            json!({"name":name,"outgoing":self.outgoing,"peer":self.peer,"source":a.issuer.id.to_string(),"source_pin":Address::of(&a.issuer.key).to_string(),
        "recipient":b.recipient.id.to_string(),"recipient_pin":Address::of(&b.recipient.key).to_string(),
        "subject":b.subject.to_string(),"kind":if b.collection.is_some(){"placement"}else{"credential"},
        "collection":b.collection.map(|id|id.to_string()),"revision":b.revision,"through":b.through,
        "expired":expired,"withdrawn":b.withdraw,"pending":self.outgoing&&self.receipt.is_none(),
        "accepted":self.receipt.as_ref().map(|r|r.body.relied),"disclosure":b.record}),
        )
    }
    fn same_scope(&self, other: &Self) -> bool {
        self.agreement.issuer == other.agreement.issuer
            && self.agreement.body.recipient == other.agreement.body.recipient
            && self.agreement.body.subject == other.agreement.body.subject
            && self.agreement.body.collection == other.agreement.body.collection
    }
    fn export(&self, file: PathBuf) -> Result<()> {
        if self.outgoing {
            save_transfer(file, &self.agreement)
        } else {
            save_transfer(file, self.receipt.as_ref().context("missing decision")?)
        }
    }
}
fn local(home: &Home) -> Result<Authority> {
    Ok(serde_json::from_value(
        crate::node::status(home, false)?["network"].clone(),
    )?)
}

fn publish(dir: &Path, name: &str, entry: Entry, out: Option<PathBuf>) -> Result<Value> {
    save(&dir.join(label(name)?), &entry, true)?;
    if let Some(file) = out {
        entry.export(file)?;
    }
    entry.view(name)
}

fn issue(
    home: &Home,
    dir: &Path,
    name: &str,
    peer: String,
    mut terms: Terms,
    through: Option<u64>,
    out: PathBuf,
) -> Result<Value> {
    let local = local(home)?;
    ensure!(
        terms.recipient == home.authority(&peer)?.issuer,
        "peer pin changed"
    );
    // Retain the exact deadline across a lost operator response.
    let intent = dir.join(format!(".issue-{}", label(name)?));
    if !terms.withdraw {
        terms.through = through.unwrap_or(now()? + 86400);
        if through.is_none() && intent.try_exists()? {
            let prior: Terms = load(&intent)?;
            let retry = Terms {
                through: prior.through,
                ..terms.clone()
            };
            if retry == prior && prior.through >= now()? {
                terms = prior;
            }
        }
    }
    for other in names(dir)? {
        let entry: Entry = load(&dir.join(&other))?;
        let old = &entry.agreement.body;
        if entry.outgoing
            && old.recipient == terms.recipient
            && old.subject == terms.subject
            && old.collection == terms.collection
        {
            ensure!(other == name, "existing agreement named {other}");
        }
    }
    save(&intent, &terms, true)?;
    let agreement = federation::offer(&local, terms)?;
    let result = publish(
        dir,
        name,
        Entry {
            peer,
            outgoing: true,
            agreement,
            receipt: None,
        },
        Some(out),
    )?;
    std::fs::remove_file(intent)?;
    Ok(result)
}
fn inspect(home: &Home, file: &Path, peer: String) -> Result<Entry> {
    let agreement = load(file)?;
    Agreement::verify(
        &agreement,
        home.authority(&peer)?.issuer,
        local(home)?.issuer,
    )?;
    Ok(Entry {
        peer,
        outgoing: false,
        agreement,
        receipt: None,
    })
}
fn decide(
    home: &Home,
    dir: &Path,
    name: &str,
    mut entry: Entry,
    stop: bool,
    out: PathBuf,
) -> Result<Value> {
    let peer = home.authority(&entry.peer)?.issuer;
    let decision = federation::consider(&local(home)?, peer, entry.agreement.clone(), stop)?;
    entry.receipt = Some(decision.receipt);
    publish(dir, name, entry, Some(out))
}
pub fn run(home: &Home, ctx: Option<&Pin>, action: Action) -> Result<Value> {
    let dir = home.path("federation");
    private_dir(&dir)?;
    let lock = File::open(&dir)?;
    lock.lock()?;
    let read = |name: &str| -> Result<Entry> { load(&dir.join(label(name)?)) };
    match action {
        Action::Peer { name, guid } => {
            let attached = name
                .as_deref()
                .map(|alias| home.issuer(alias))
                .transpose()?;
            let peer = guid
                .or_else(|| attached.map(|pin| pin.id))
                .context("missing peer")?;
            let operator = local(home)?;
            let (revision, installed) = local_operator::peer_authority(&operator, peer)?;
            Ok(json!({
                "network": operator.issuer.id.to_string(), "peer":peer.to_string(),
                "revision":revision,
                "installed":installed.map(|pin| Address::of(&pin.key).to_string()),
                "attached":attached.map(|pin| Address::of(&pin.key).to_string()),
            }))
        }
        Action::ReplacePeer {
            name,
            revision,
            previous,
            next,
        } => {
            let attached = home.issuer(&name)?;
            ensure!(
                Address::of(&attached.key) == next,
                "attached peer fingerprint mismatch"
            );
            let operator = local(home)?;
            let updated = local_operator::replace_peer(&operator, previous, attached, revision)?;
            Ok(json!({
                "network":operator.issuer.id.to_string(),"peer":attached.id.to_string(),
                "revision":updated, "previous":previous.to_string(), "installed":next.to_string(),
            }))
        }
        Action::List => Ok(Value::Array(
            names(&dir)?
                .into_iter()
                .map(|n| read(&n)?.view(&n))
                .collect::<Result<_>>()?,
        )),
        Action::Show { name, out } => {
            let entry = read(&name)?;
            if let Some(file) = out {
                entry.export(file)?;
            }
            entry.view(&name)
        }
        Action::Offer {
            peer,
            identity,
            subject,
            collection,
            name,
            through,
            out,
        } => {
            let name = name.unwrap_or_else(|| peer.clone());
            ensure!(
                !dir.join(label(&name)?).try_exists()?,
                "name in use, use show --out to retry delivery"
            );
            let subject = match identity {
                Some(id) => home.subject(&id)?,
                None => subject.context("missing subject")?,
            };
            let collection = collection
                .map(|c| -> Result<Id> {
                    if let Ok(id) = c.parse() {
                        return Ok(id);
                    }
                    let s = Session::open(home, ctx)?;
                    let owned = s.collection(&c)?;
                    ensure!(
                        s.network.issuer == local(home)?.issuer && owned.subject == subject,
                        "wrong context"
                    );
                    Ok(owned.collection)
                })
                .transpose()?;
            let terms = Terms {
                recipient: home.authority(&peer)?.issuer,
                subject,
                collection,
                revision: 1,
                through: 0,
                withdraw: false,
            };
            issue(home, &dir, &name, peer, terms, through, out)
        }
        Action::Inspect { file, peer } => inspect(home, &file, peer)?.view(""),
        Action::Accept {
            file,
            peer,
            name,
            out,
        } => {
            let name = name.unwrap_or_else(|| peer.clone());
            label(&name)?;
            let entry = inspect(home, &file, peer)?;
            for n in names(&dir)? {
                let previous = read(&n)?;
                ensure!(
                    (n == name) == entry.same_scope(&previous),
                    "different scope or name in use"
                );
                if n == name {
                    // Never replace a later local decision with an earlier receipt.
                    ensure!(
                        previous.agreement.body.revision < entry.agreement.body.revision
                            || (previous.agreement == entry.agreement
                                && (entry.agreement.body.withdraw
                                    || previous.receipt.is_none_or(|r| r.body.relied))),
                        "stale or stopped agreement"
                    );
                }
            }
            decide(home, &dir, &name, entry, false, out)
        }
        Action::Ack { name, receipt } => {
            let mut entry = read(&name)?;
            ensure!(entry.outgoing, "expected outbound agreement");
            let proof = Decision {
                agreement: entry.agreement.clone(),
                receipt: load(&receipt)?,
            };
            proof.verify(local(home)?.issuer, home.authority(&entry.peer)?.issuer)?;
            ensure!(
                !proof.receipt.body.relied || entry.receipt.as_ref().is_none_or(|r| r.body.relied),
                "recipient already stopped"
            );
            entry.receipt = Some(proof.receipt);
            publish(&dir, &name, entry, None)
        }
        Action::Refresh { name, through, out } => {
            let entry = read(&name)?;
            let mut terms = entry.agreement.body.terms;
            ensure!(
                entry.outgoing && !terms.withdraw,
                "cannot renew this decision"
            );
            terms.revision = terms
                .revision
                .checked_add(1)
                .context("revision exhausted")?;
            issue(home, &dir, &name, entry.peer, terms, through, out)
        }
        Action::Withdraw { name, out } => {
            let entry = read(&name)?;
            if !entry.outgoing {
                return decide(home, &dir, &name, entry, true, out);
            }
            if entry.agreement.body.withdraw {
                entry.export(out)?;
                return entry.view(&name);
            }
            let mut terms = entry.agreement.body.terms;
            terms.withdraw = true;
            terms.revision = terms
                .revision
                .checked_add(1)
                .context("revision exhausted")?;
            issue(home, &dir, &name, entry.peer, terms, None, out)
        }
    }
}
