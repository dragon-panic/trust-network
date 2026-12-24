//! Additional local operators. Only public pins and setup progress live in
//! the participant home. The sibling programs own both kinds of wallet.
use super::{result, sibling};
use crate::{
    Response, Summary,
    invitation::prepare_offer,
    local::{Home, label, load, private_dir, save},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Authority, Credential, Id, Signed, Signer,
    agent::AgentSigner,
    invitation::{Invitation, Offer, Status, offer},
    local_operator::enroll,
};

#[derive(clap::Args)]
pub struct Create {
    network: String,
    /// New local persona to create and enroll.
    #[arg(long)]
    founder: String,
    /// Private parent for the named operator (default $TN_HOME/nodes).
    #[arg(long)]
    at: Option<PathBuf>,
    /// Label for a one-hour single-use invitation file. Repeat for each guest.
    #[arg(long)]
    invite: Vec<String>,
    #[arg(long, hide = true)]
    console_stdin: bool,
}

#[derive(Serialize, Deserialize)]
struct Setup {
    installation: Id,
    alias: String,
    operator: PathBuf,
    founder: String,
    invitations: BTreeMap<String, Id>,
}

#[derive(Deserialize, Serialize)]
struct Pins {
    alias: String,
    network: Authority,
    ids: Credential,
}

fn directory(home: &Home, alias: &str) -> Result<PathBuf> {
    Ok(home.path("setups").join(label(alias)?))
}

fn node(operator: &Path) -> Result<Command> {
    let mut command = sibling("tn-node")?;
    command.arg("--home").arg(operator);
    Ok(command)
}

fn launch(operator: &Path, console_stdin: bool) -> Result<Command> {
    let mut cmd = node(operator)?;
    cmd.arg("start");
    if console_stdin {
        cmd.arg("--console-stdin");
    }
    Ok(cmd)
}

fn check(operator: &Path, pins: &Pins) -> Result<Value> {
    let view = result(node(operator)?.arg("status"))?;
    let found: Pins = serde_json::from_value(view.clone())?;
    ensure!(
        found.alias == pins.alias && found.network.same_pin(&pins.network) && found.ids == pins.ids,
        "different operator credentials"
    );
    Ok(view)
}

fn local(home: &Home, alias: &str) -> Result<(PathBuf, Value)> {
    let dir = directory(home, alias)?;
    let setup: Setup = load(&dir.join("intent"))?;
    let pins: Pins = load(&dir.join("pins"))?;
    ensure!(
        setup.alias == alias && pins.alias == alias,
        "different operator"
    );
    let view = check(&setup.operator, &pins)?;
    Ok((setup.operator, view))
}

pub fn start(home: &Home, alias: &str, console_stdin: bool, records: bool) -> Result<Value> {
    let (operator, _) = local(home, alias)?;
    let mut command = launch(&operator, console_stdin)?;
    if records {
        command.arg("--records");
    }
    Err(command.exec()).context("starting named tn-node")
}

pub fn status(home: &Home, alias: &str, stop: bool) -> Result<Value> {
    let (operator, view) = local(home, alias)?;
    if stop {
        result(node(&operator)?.arg("stop"))
    } else {
        Ok(view)
    }
}

impl Create {
    fn prepare(&self, home: &Home, dir: &Path) -> Result<Setup> {
        label(&self.founder)?;
        let mut names = BTreeSet::new();
        for name in &self.invite {
            ensure!(names.insert(label(name)?), "duplicate invitation label");
        }
        let base = self.at.clone().unwrap_or_else(|| home.path("nodes"));
        private_dir(&base)?;
        let parent = base.canonicalize()?.join(&self.network);
        let operator = parent.join("operator");
        ensure!(
            operator.join("directory/apply").as_os_str().len() <= 107,
            "choose a shorter operator path with --at"
        );
        let intent = dir.join("intent");
        if intent.try_exists()? {
            let saved: Setup = load(&intent)?;
            ensure!(
                saved.alias == self.network
                    && saved.founder == self.founder
                    && saved.operator == operator
                    && saved.invitations.keys().map(String::as_str).eq(names),
                "different setup already requested for this network"
            );
            return Ok(saved);
        }
        ensure!(
            !home.network(&self.network)?.try_exists()?,
            "network name already attached"
        );
        ensure!(
            !home.identities()?.contains(&self.founder),
            "choose a new founder persona"
        );
        ensure!(
            !parent.try_exists()?,
            "named operator directory already exists"
        );
        let mut invitations = BTreeMap::new();
        for name in names {
            invitations.insert(name.into(), Id::new()?);
        }
        let setup = Setup {
            installation: Id::new()?,
            alias: self.network.clone(),
            operator,
            founder: self.founder.clone(),
            invitations,
        };
        save(&intent, &setup, false)?;
        Ok(setup)
    }
}

impl Setup {
    // Two participant homes can request the same --at directory. Only one
    // may finish its initial setup, even if the winner loses the init reply.
    fn reserve(&self) -> Result<()> {
        let parent = self.operator.parent().context("missing operator parent")?;
        private_dir(parent)?;
        let marker = parent.join(".installation");
        if marker.try_exists()? {
            ensure!(
                load::<Id>(&marker)? == self.installation,
                "another installation owns this operator directory"
            );
        } else {
            ensure!(
                fs::read_dir(parent)?.next().is_none(),
                "occupied operator directory"
            );
            save(&marker, &self.installation, false)?;
        }
        Ok(())
    }

    fn initialize(&self, home: &Home, dir: &Path) -> Result<Pins> {
        let path = dir.join("pins");
        let pin = home.network(&self.alias)?;
        let pins: Pins = if path.try_exists()? {
            load(&path)?
        } else {
            ensure!(!pin.try_exists()?, "network name already attached");
            self.reserve()?;
            let view = result(node(&self.operator)?.arg("init").arg(&self.alias))?;
            let pins: Pins = serde_json::from_value(view)?;
            save(&path, &pins, false)?;
            pins
        };
        ensure!(
            pins.alias == self.alias
                && pins.network.endpoint.local_path()? == self.operator.join("directory"),
            "different operator"
        );
        if !pin.try_exists()? {
            save(&pin, &pins.network, false)?;
        }
        ensure!(
            home.issuer(&self.alias)? == pins.network.issuer && pins.network.same_pin(&load(&pin)?),
            "conflicting network attachment"
        );
        Ok(pins)
    }
}

// Save a random subject before requesting the key. Even if creation succeeds
// and the reply is lost, a different credential cannot be selected by name.
pub fn fresh(
    home: &Home,
    issuer: Credential,
    offer: Option<Id>,
    name: &str,
) -> Result<AgentSigner> {
    let dir = home
        .path("enrollments")
        .join(issuer.storage_key().to_string())
        .join(offer.map_or_else(|| "founder".into(), |id| id.to_string()));
    let intent = dir.join("intent");
    ensure!(
        !home.path("received").join(label(name)?).try_exists()?,
        "received persona already exists"
    );
    let id = if intent.try_exists()? {
        let (pin, original, id): (Credential, String, Id) = load(&intent)?;
        ensure!(
            pin == issuer && original == name,
            "different enrollment requested"
        );
        id
    } else {
        ensure!(!home.identities()?.contains(name), "choose a new persona");
        let id = Id::new()?;
        save(&intent, &(issuer, name, id), false)?;
        id
    };
    let key = dir.join("credential");
    if key.try_exists()? {
        let signer = home.signer(name, "initial")?;
        ensure!(
            signer.id() == id && signer.credential() == load::<Credential>(&key)?,
            "different enrollment key"
        );
        return Ok(signer);
    }
    let signer = home.agent().create_fresh(name, id)?;
    save(&key, &signer.credential(), false)?;
    Ok(signer)
}

// Never stop a node already running in another terminal.
fn temporary(
    operator: &Path,
    console_stdin: bool,
    action: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let mut child = launch(operator, console_stdin)?
        .stdout(Stdio::piped())
        .spawn()?;
    let ready = (|| -> Result<()> {
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut line)?;
        ensure!(
            serde_json::from_str::<Value>(&line)?["status"] == "ready",
            "startup failed"
        );
        Ok(())
    })();
    if let Err(error) = ready {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error.context("starting named operator"));
    }
    let outcome = action();
    let stop = result(node(operator)?.arg("stop"));
    if stop.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    stop?;
    ensure!(status.success(), "operator exited unexpectedly");
    outcome
}

// Keep evidence of publication separate from the file handed to a guest.
// Restoring a moved file never republishes a redeemed or withdrawn offer.
fn invitation_file(
    dir: &Path,
    net: &Authority,
    name: &str,
    id: Id,
) -> Result<(PathBuf, Address, u64)> {
    let receipt: Signed<Offer> = load(&dir.join("published").join(name))?;
    receipt.verify(net.issuer)?;
    let reference = receipt.body.reference;
    ensure!(
        reference.id == id && receipt.body.status == Status::Available,
        "different offer"
    );
    let expires = reference.expires;
    let mut invitation = Invitation::new(net)?;
    invitation.enrollment = Some(reference);
    let path = dir.join("invitations").join(format!("{name}.json"));
    if path.try_exists()? {
        ensure!(
            fs::read(&path)? == serde_json::to_vec(&invitation)?,
            "different invitation file"
        );
    } else {
        save(&path, &invitation, false)?;
    }
    Ok((path, invitation.fingerprint()?, expires))
}

pub fn create(home: &Home, args: Create) -> Result<Response> {
    let dir = directory(home, &args.network)?;
    private_dir(&dir)?;
    let lock = fs::File::open(&dir)?;
    lock.try_lock().context("network setup in progress")?;
    let setup = args.prepare(home, &dir)?;
    let pins = setup.initialize(home, &dir)?;
    let status = check(&setup.operator, &pins)?;
    let net = &pins.network;
    let enrolled = dir.join("enrolled");
    let mut pending = Vec::new();
    let mut summary = Summary::default();
    summary.field("Network", &setup.alias);
    summary.credential("Network", net.issuer);
    summary.credential("IDS", pins.ids);
    summary.field("Operator", setup.operator.display());
    summary.field(
        "Status",
        status["status"].as_str().context("missing status")?,
    );
    let mut invitations = BTreeMap::new();
    for (name, id) in &setup.invitations {
        let path = dir.join("published").join(name);
        if !path.try_exists()? {
            pending.push((name, *id, path));
        }
    }
    if !enrolled.try_exists()? || !pending.is_empty() {
        let publish = || -> Result<()> {
            if !enrolled.try_exists()? {
                let signer = fresh(home, net.issuer, None, &setup.founder)?;
                eprintln!(
                    "Recovery signer for {} is {} key SHA-256 {}. It may approve a replacement credential.",
                    setup.alias,
                    net.issuer.id,
                    Address::of(&net.issuer.key)
                );
                enroll(net, &signer)?;
                save(&enrolled, &signer.credential(), false)?;
            }
            for (name, id, path) in pending {
                let invitation = Invitation::new(net)?;
                let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
                let reference = prepare_offer(
                    &home.path("offers"),
                    id,
                    invitation.fingerprint()?,
                    3600,
                    now,
                )?;
                if reference.expires <= now {
                    continue;
                }
                eprintln!("Invitation for {name} on {}", setup.alias);
                save(&path, &offer(net, reference)?, false)?;
                invitation_file(&dir, net, name, id)?;
            }
            Ok(())
        };
        if status["status"] == "ready" {
            publish()?;
        } else {
            temporary(&setup.operator, args.console_stdin, publish)?;
        }
    }
    let founder: Credential = load(&enrolled)?;
    summary.field("Founder", &setup.founder);
    summary.credential("Founder", founder);
    for (name, id) in &setup.invitations {
        summary.field("Invitation", name);
        summary.field("  Offer", id);
        if dir.join("published").join(name).try_exists()? {
            let (path, fingerprint, expires) = invitation_file(&dir, net, name, *id)?;
            summary.field("  File", path.display());
            summary.field("  SHA-256", fingerprint);
            summary.field("  Expires", expires);
            invitations.insert(
                name,
                json!({"file":path,"fingerprint":fingerprint.to_string(),
                "offer":id.to_string(),"expires":expires}),
            );
        } else {
            summary.field("  Expired", "request a new offer with tn network invite");
            invitations.insert(name, json!({"offer":id.to_string(),"expired":true}));
        }
    }
    Ok(summary.finish(
        json!({"alias":setup.alias,"operator":setup.operator,"network":net,"ids":pins.ids,
        "status":status["status"],"founder":founder,"invitations":invitations}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn fresh_enrollment_requires_an_offer_and_cannot_select_an_existing_key() -> Result<()> {
        let args = [
            "tn",
            "network",
            "enroll",
            "student",
            "--network",
            "workshop",
            "--fresh",
        ];
        assert!(crate::Cli::try_parse_from(args).is_err());
        let id = Id::new()?.to_string();
        let claim = args.into_iter().chain(["--offer", id.as_str()]);
        crate::Cli::try_parse_from(claim.clone())?;
        assert!(crate::Cli::try_parse_from(claim.chain(["--key", "old"])).is_err());
        Ok(())
    }

    #[test]
    fn retry_cannot_take_another_installations_operator_path() -> Result<()> {
        let parent = std::env::temp_dir().join(format!("tn-named-{}", Id::new()?));
        let mut setup = Setup {
            installation: Id::new()?,
            alias: "workshop".into(),
            founder: "mira".into(),
            operator: parent.join("operator"),
            invitations: BTreeMap::new(),
        };
        setup.reserve()?;
        setup.reserve()?;
        setup.installation = Id::new()?;
        assert!(setup.reserve().is_err());
        fs::remove_dir_all(parent)?;
        Ok(())
    }
}
