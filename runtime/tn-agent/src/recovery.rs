//! Offline owner operations. There is deliberately no recovery RPC on the
//! application socket. The agent owns its vault and the node owns its journals.
mod providers;
mod restore;
mod snapshot;
use super::{Console, Vault};
use ::backup::{
    Bundle, Card, Checkpoint, Kit, Pin,
    operator::{Export, Files, Operator, Package},
};
use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use crypto::{Address, Credential, Id, Signed, Wallet};
use providers::Destination;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use trust_network::{
    agent::{Key, private::Domain},
    recovery::{self as service, Provider as _},
};
use zeroize::Zeroizing;

#[derive(Args)]
pub struct Selection {
    /// One IDENTITY/KEY per option. Unselected keys stay absent.
    #[arg(long)]
    key: Vec<String>,
    /// Include all current key versions of this collection GUID.
    #[arg(long)]
    collection: Vec<Id>,
    /// Include contextual preferences and bookmarks.
    #[arg(long)]
    preferences: bool,
}
#[derive(Subcommand)]
pub enum Action {
    /// Create a new kit with one or more trusted signed provider attachments.
    Setup {
        #[arg(long, required = true)]
        provider: Vec<PathBuf>,
        #[arg(long)]
        card: PathBuf,
        #[arg(long)]
        archive: Option<PathBuf>,
        #[arg(long,value_parser=["network","ids"])]
        operator_key: Vec<String>,
        #[arg(long)]
        policy: Option<PathBuf>,
        #[command(flatten)]
        selection: Selection,
    },
    Status {
        #[arg(long)]
        retired: Option<Id>,
    },
    /// Write the next generation using only the saved public recipient and approved inclusions.
    Backup {
        #[arg(long)]
        archive: Option<PathBuf>,
        #[arg(long, requires = "archive")]
        final_cutoff: bool,
    },
    /// Retry undelivered commands without generating another snapshot.
    Retry {
        #[arg(long)]
        retired: Option<Id>,
    },
    /// Enroll another provider under the current kit.
    Enroll { provider: PathBuf },
    /// Revoke a named provider's recovery credential.
    Revoke {
        name: String,
        #[arg(long)]
        retired: Option<Id>,
    },
    /// Close a provider agreement.
    Terminate {
        name: String,
        #[arg(long)]
        retired: Option<Id>,
    },
    /// Reissue the authenticated card with the current minimum.
    Checkpoint {
        #[arg(long)]
        card: PathBuf,
        #[arg(long)]
        replace: Option<PathBuf>,
    },
    /// Check an independent retrieval without activating a writer.
    Test {
        #[arg(long)]
        card: PathBuf,
        #[arg(long)]
        archive: Option<PathBuf>,
    },
    /// Retain old delivery evidence and clear the active policy for a new kit.
    Retire,
}
#[derive(Args)]
pub struct Restore {
    #[arg(long)]
    card: Option<PathBuf>,
    #[arg(long, requires = "card")]
    archive: Option<PathBuf>,
    #[command(subcommand)]
    action: Option<Install>,
}
#[derive(Subcommand)]
enum Install {
    Inspect,
    /// Require a retired operator, both signing keys and the separate final archive.
    Activate {
        /// Prepare and verify a resumable installation without publishing it.
        #[arg(long)]
        prepare: bool,
        #[command(flatten)]
        selection: Selection,
    },
    /// Preview a new network. Apply creates it without carrying admission across.
    Rebuild {
        #[arg(long)]
        network: String,
        /// Create a fresh local reader key with no enrollment or grants.
        #[arg(long)]
        reader: Option<String>,
        #[arg(long)]
        apply: bool,
        #[command(flatten)]
        selection: Selection,
    },
}
#[derive(Serialize, Deserialize)]
struct CollectionKey {
    domain: Domain,
    protected: bool,
    versions: Vec<u32>,
    sealed: Vec<u8>,
}
#[derive(Serialize, Deserialize)]
struct Inventory {
    keys: Vec<Key>,
    external: Vec<Key>,
    packages: Vec<Package>,
    collections: Vec<CollectionKey>,
    preferences: bool,
    vault_digest: Address,
}
#[derive(Serialize, Deserialize)]
struct Plan {
    signer: Wallet,
    salt: [u8; 32],
    public: [u8; 32],
    providers: Vec<Destination>,
    inventory: Inventory,
    history: Vec<Address>,
    tested: Option<(u64, u64)>,
    final_cutoff: bool,
    archive_approved: bool,
}
#[derive(Serialize, Deserialize)]
struct Archive {
    bulk: Files,
    collections: Files,
}
#[derive(Serialize, Deserialize)]
struct Contents {
    operator: Operator,
    inventory: Inventory,
    client: Files,
    archive: Option<Address>,
}
fn timestamp() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}
fn approve(tty: &mut Console, message: &str) -> Result<()> {
    tty.approve(message, Instant::now() + Duration::from_secs(180))
}
fn node(path: &Path) -> Result<Command> {
    let mut cmd = Command::new(std::env::current_exe()?.with_file_name("tn-node"));
    cmd.arg("--home").arg(path);
    Ok(cmd)
}
fn private(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(path)?;
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_dir() && m.permissions().mode() & 0o077 == 0,
        "expected private directory at {}",
        path.display()
    );
    Ok(())
}
fn read(path: &Path, limit: u64) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(Vec::new());
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "file exceeds limit");
    Ok(bytes)
}
fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&read(path, 64 * 1024 * 1024)?).context("invalid recovery file")
}
fn write(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    let path = std::path::absolute(path)?;
    let dir = path.parent().context("invalid destination")?;
    private(dir)?;
    let temp = dir.join(format!(".{}", Id::new()?));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        if replace {
            fs::rename(&temp, &path)?;
        } else {
            fs::hard_link(&temp, &path).context("destination already exists or unavailable")?;
        }
        File::open(dir)?.sync_all()?;
        Ok(())
    })();
    let _ = fs::remove_file(temp);
    result
}
fn save(path: &Path, value: &impl Serialize, replace: bool) -> Result<()> {
    write(path, &Zeroizing::new(serde_json::to_vec(value)?), replace)
}
fn unlock(tty: &mut Console, salt: [u8; 32], public: [u8; 32]) -> Result<Kit> {
    let entropy = ::backup::decode(&tty.password("Recovery words > ")?)?;
    let kit = Kit::derive(&entropy, salt)?;
    ensure!(kit.recipient()?.public == public, "wrong kit");
    Ok(kit)
}
fn issue(kit: &Kit, plan: &Plan, card: &Path) -> Result<()> {
    ensure!(
        plan.public == kit.recipient()?.public,
        "incorrect recovery recipient"
    );
    let pins = plan
        .providers
        .iter()
        .filter(|p| p.active())
        .map(|p| p.pin.clone())
        .collect::<Vec<_>>();
    ensure!(
        !pins.is_empty()
            && plan
                .providers
                .iter()
                .filter(|p| p.active())
                .all(|p| p.confirmed == plan.history.len() as u64),
        "finish current deliveries before issuing a card"
    );
    let minimum = plan.signer.sign(Checkpoint {
        generation: plan.history.len() as u64,
        manifest: *plan.history.last().context("missing backup")?,
    })?;
    let signed = kit.card(minimum, pins)?;
    write(card, &serde_json::to_vec_pretty(&signed)?, false)
}
fn status(home: &Path, plan: &Plan) -> Result<Value> {
    let missing = snapshot::missing(&plan.inventory);
    let changed = Address::of(&read(&home.join("vault.json"), 64 * 1024 * 1024)?)
        != plan.inventory.vault_digest;
    Ok(
        json!({"policy":plan.signer.id().to_string(),"generation":plan.history.len(),"manifest":plan.history.last().map(ToString::to_string),"final_cutoff":plan.final_cutoff,
        "vault_changed":changed,"missing_roles":snapshot::missing_roles(&plan.inventory),
        "collections":plan.inventory.collections.iter().map(|k|k.domain.collection.collection.to_string()).collect::<Vec<_>>(),"missing_keys":missing,"preferences":plan.inventory.preferences,"tested":plan.tested.is_some_and(|(g,_)|g==plan.history.len() as u64),"last_test":plan.tested,
        "providers":plan.providers.iter().map(Destination::status).collect::<Vec<_>>() }),
    )
}
pub fn run(home: &Path, tty: &mut Console, action: Action) -> Result<()> {
    let archived = match &action {
        Action::Status { retired }
        | Action::Retry { retired }
        | Action::Revoke { retired, .. }
        | Action::Terminate { retired, .. } => *retired,
        _ => None,
    };
    let path =
        home.join(archived.map_or_else(|| "recovery-policy".into(), |id| format!("retired-{id}")));
    let result = match action {
        Action::Setup {
            provider,
            card,
            archive,
            operator_key,
            policy,
            selection,
        } => {
            ensure!(
                !path.try_exists()?
                    && !card.try_exists()?
                    && archive.as_ref().is_none_or(|a| !a.exists() && a != &card),
                "existing policy or card"
            );
            let vault = Vault::unlock(home.join("vault.json"), &tty.password("Passphrase > ")?)?;
            let entropy = Zeroizing::new(crypto::random()?);
            let salt = crypto::random()?;
            let kit = Kit::derive(&entropy, salt)?;
            let public = kit.recipient()?.public;
            let words = ::backup::encode(&entropy)?;
            tty.reveal(&[("Record offline", words.as_bytes())])?;
            ensure!(
                *::backup::decode(&tty.password("Confirm words > ")?)? == *entropy,
                "words differ"
            );
            if archive.is_some() {
                approve(
                    tty,
                    "Allow a separate encrypted archive of all local IDS history and selected local private states under this policy?",
                )?;
            }
            let mut inventory =
                snapshot::select(home, tty, &vault, selection, public, policy.as_deref())?;
            let captured = snapshot::capture(home, &inventory)?;
            let export = snapshot::export(home, &public, &operator_key, false)?;
            inventory.packages.extend(export.keys);
            let mut plan = Plan {
                signer: Wallet::new()?,
                salt,
                public,
                providers: vec![],
                inventory,
                history: vec![],
                tested: None,
                final_cutoff: false,
                archive_approved: archive.is_some(),
            };
            for file in provider {
                providers::add(&mut plan, &kit, tty, &file)?;
            }
            save(&path, &plan, false)?;
            providers::deliver(&mut plan, &path)?;
            snapshot::publish(
                captured,
                &mut plan,
                &path,
                export.operator,
                export.bulk,
                archive,
            )?;
            issue(&kit, &plan, &card)?;
            status(home, &plan)?
        }
        Action::Test { card, archive } => {
            let recovered = restore::fetch(tty, &card, archive.as_deref())?;
            let plan: Option<Plan> = if path.try_exists()? {
                Some(load(&path)?)
            } else {
                None
            };
            recovered.check_test(plan.as_ref())?;
            if let Some(mut plan) = plan {
                plan.tested = Some((plan.history.len() as u64, timestamp()?));
                save(&path, &plan, true)?;
            }
            json!({"verified":true,"copies":recovered.copies(),"manifest":recovered.manifest.to_string(),"bulk":recovered.archive.is_some()})
        }
        other => {
            let mut plan: Plan = load(&path)?;
            match other {
                Action::Status { .. } => {}
                Action::Backup {
                    archive,
                    final_cutoff,
                } => {
                    ensure!(!plan.final_cutoff, "already retired");
                    if let Some(file) = &archive {
                        ensure!(plan.archive_approved, "archive not approved at setup");
                        ensure!(!file.try_exists()?, "use a new archive file");
                        let absolute = std::path::absolute(file)?;
                        private(absolute.parent().context("missing parent")?)?;
                    }
                    if final_cutoff {
                        ensure!(
                            plan.providers
                                .iter()
                                .filter(|p| p.active())
                                .all(|p| p.confirmed == plan.history.len() as u64)
                                && plan.providers.iter().any(|p| p.active()),
                            "resolve prior deliveries before retiring"
                        );
                        ensure!(
                            plan.tested.is_some(),
                            "test a successful restore before retiring"
                        );
                        ensure!(
                            snapshot::continuity(&plan.inventory),
                            "select both operator keys before retirement"
                        );
                    }
                    // A pending local edit may need the original operator to commit.
                    // Inspect the selection before asking the node to retire it.
                    let captured = snapshot::capture(home, &plan.inventory)?;
                    if final_cutoff {
                        // Validate the actual archive size before fencing the only writer.
                        let trial = snapshot::export(home, &plan.public, &[], false)?;
                        let bytes = Zeroizing::new(serde_json::to_vec(&Archive {
                            bulk: trial.bulk,
                            collections: captured.1.clone(),
                        })?);
                        ensure!(
                            bytes.len() <= ::backup::MAX_HISTORY,
                            "operator archive exceeds history limit"
                        );
                    }
                    let export = snapshot::export(home, &plan.public, &[], final_cutoff)?;
                    snapshot::publish(
                        captured,
                        &mut plan,
                        &path,
                        export.operator,
                        export.bulk,
                        archive,
                    )?;
                }
                Action::Retry { .. } => providers::deliver(&mut plan, &path)?,
                Action::Enroll { provider } => {
                    let kit = unlock(tty, plan.salt, plan.public)?;
                    providers::add(&mut plan, &kit, tty, &provider)?;
                    save(&path, &plan, true)?;
                    providers::deliver(&mut plan, &path)?;
                }
                Action::Revoke { name, .. } => providers::end(&mut plan, &path, tty, &name, false)?,
                Action::Terminate { name, .. } => {
                    providers::end(&mut plan, &path, tty, &name, true)?
                }
                Action::Checkpoint { card, replace } => {
                    let kit = unlock(tty, plan.salt, plan.public)?;
                    if let Some(route) = replace {
                        providers::relocate(&mut plan, tty, &route)?;
                        save(&path, &plan, true)?;
                    }
                    issue(&kit, &plan, &card)?;
                }
                Action::Retire => {
                    approve(
                        tty,
                        "Retire this policy and keep its local evidence. Keep old cards until a new kit works.",
                    )?;
                    fs::rename(&path, home.join(format!("retired-{}", plan.signer.id())))?;
                }
                _ => unreachable!(),
            }
            status(home, &plan)?
        }
    };
    println!("{result}");
    Ok(())
}
pub fn restore(home: &Path, tty: &mut Console, args: Restore) -> Result<()> {
    println!("{}", restore::run(home, tty, args)?);
    Ok(())
}
