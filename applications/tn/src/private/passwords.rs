//! The CLI handles opaque references, ciphertext and service evidence only.
use super::*;
use trust_network::agent::secrets::{Operation, Outcome};

#[derive(Subcommand)]
pub enum Vault {
    #[command(flatten)]
    Archive(continuity::Archive),
    #[command(flatten)]
    Sharing(Sharing),
    Create {
        name: String,
        #[arg(long,value_parser=["local"])]
        storage: String,
    },
    List,
    Status {
        name: String,
    },
    Unlock {
        name: String,
        #[arg(long,default_value_t=300,value_parser=clap::value_parser!(u64).range(1..=3600))]
        idle_seconds: u64,
    },
    Lock {
        name: String,
    },
    Passwd {
        name: String,
    },
    Rotate {
        name: String,
        /// Retry the transition from this version, even after a later rotation.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        expected: Option<u32>,
    },
    Sync {
        name: String,
    },
}

#[derive(Args)]
pub struct Password {
    #[arg(long, global = true)]
    vault: Option<String>,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Add,
    /// Save a generated password using the URL-safe 64-character alphabet.
    Generate {
        #[arg(long,default_value_t=32,value_parser=clap::value_parser!(u16).range(16..=128))]
        length: u16,
    },
    List,
    Show {
        item: Address,
    },
    Edit {
        item: Address,
        #[arg(long)]
        expected: Option<u64>,
    },
    Remove {
        item: Address,
        #[arg(long)]
        expected: Option<u64>,
    },
}

fn directory(home: &Home, pin: &Pin) -> Result<(PathBuf, fs::File)> {
    let dir = pin.directory(home)?.join("vaults");
    private_dir(&dir)?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join(".lock"))?;
    lock.lock()?;
    Ok((dir, lock))
}
fn status(home: &Home, pin: &Pin, name: &str, state: &State) -> Result<Value> {
    state.verify(pin)?;
    let Outcome::Status { locked, version } =
        home.agent().secrets(state.domain, Operation::Status)?
    else {
        anyhow::bail!("expected status")
    };
    let mut view = state.view(pin, name);
    view["locked"] = json!(locked);
    view["version"] = json!(version);
    Ok(view)
}

pub fn vault(home: &Home, ctx: Option<&Pin>, action: Vault) -> Result<Value> {
    let pin = home.context(ctx)?.0;
    let (dir, _lock) = directory(home, &pin)?;
    let name = match &action {
        Vault::Archive(a) => return continuity::archive(home, &pin, &dir, a),
        Vault::Sharing(a) => return sharing(home, &pin, &dir, a, true),
        Vault::Create { name, .. } => {
            let node = crate::node::status(home, false)?;
            ensure!(
                node["network"]["issuer"] == json!(pin.issuer),
                "local storage requires the local network context"
            );
            let state = create(home, &pin, &dir.join(label(name)?), false, true)?;
            return status(home, &pin, name, &state);
        }
        Vault::List => {
            let mut rows = Vec::new();
            for name in names(&dir)? {
                rows.push(status(home, &pin, &name, &load(&dir.join(&name))?)?)
            }
            return Ok(json!(rows));
        }
        Vault::Status { name }
        | Vault::Unlock { name, .. }
        | Vault::Lock { name }
        | Vault::Rotate { name, .. }
        | Vault::Sync { name }
        | Vault::Passwd { name } => name.clone(),
    };
    let path = dir.join(label(&name)?);
    let mut state: State = load(&path)?;
    state.verify(&pin)?;
    let op = match action {
        Vault::Archive(_) | Vault::Sharing(_) | Vault::Create { .. } | Vault::List => {
            unreachable!()
        }
        Vault::Unlock { idle_seconds, .. } => Operation::Unlock { idle: idle_seconds },
        Vault::Status { .. } => return status(home, &pin, &name, &state),
        Vault::Lock { .. } => Operation::Lock,
        Vault::Passwd { .. } => Operation::Passwd,
        Vault::Rotate { expected, .. } => {
            state.owner()?;
            ensure!(state.pending.is_empty(), "reconcile pending work first");
            // The saved version is the last acknowledged rotation. In particular,
            // unlocking after an agent restart must not advance this cursor.
            let expected = expected.unwrap_or(state.version);
            let Outcome::Rotated { version } = home
                .agent()
                .secrets(state.domain, Operation::Rotate { expected })
                .with_context(|| format!("retry this rotation with --expected {expected}"))?
            else {
                anyhow::bail!("expected rotation result")
            };
            ensure!(version.checked_sub(1) == Some(expected), "wrong rotation");
            let mut view = status(home, &pin, &name, &state)?;
            view["rotated_to"] = json!(version);
            state.version = state.version.max(version);
            save(&path, &state, true)?;
            return Ok(view);
        }
        Vault::Sync { .. } => {
            home.agent().secrets(state.domain, Operation::List)?;
            state.sync(&Session::open(home, Some(&pin))?, &path)?;
            return status(home, &pin, &name, &state);
        }
    };
    let Outcome::Status { .. } = home.agent().secrets(state.domain, op)? else {
        anyhow::bail!("expected status")
    };
    status(home, &pin, &name, &state)
}

pub fn password(home: &Home, ctx: Option<&Pin>, args: Password) -> Result<Value> {
    let pin = home.context(ctx)?.0;
    let (dir, _lock) = directory(home, &pin)?;
    let path = dir.join(label(&args.vault.context("choose --vault NAME")?)?);
    let mut state: State = load(&path)?;
    state.verify(&pin)?;
    let domain = state.domain;
    let session = Session::open(home, Some(&pin))?;
    let agent = home.agent();
    let records = state.refresh(&session)?;
    save(&path, &state, true)?;
    let current = |item, expected: Option<u64>| -> Result<Box<Stored>> {
        let r = records
            .iter()
            .find(|r| r.record.body.item.key == item)
            .context("entry unavailable")?;
        ensure!(
            expected.is_none_or(|n| n == r.record.body.revision),
            "revision conflict"
        );
        Ok(Box::new(r.clone()))
    };
    let op = match args.command {
        Command::List => {
            agent.secrets(domain, Operation::List)?;
            return Ok(json!(records.iter().map(|s|json!({"item":s.record.body.item.key.to_string(),"revision":s.record.body.revision})).collect::<Vec<_>>()));
        }
        Command::Show { item } => {
            ensure!(
                matches!(
                    agent.secrets(domain, Operation::Reveal(current(item, None)?))?,
                    Outcome::Revealed
                ),
                "reveal denied"
            );
            return Ok(json!({"item":item.to_string(),"destination":"agent terminal"}));
        }
        Command::Add | Command::Generate { .. } => {
            let generate = if let Command::Generate { length } = args.command {
                Some(length)
            } else {
                None
            };
            Operation::Store {
                item: Address::of(&serde_json::to_vec(&(Id::new()?, Id::new()?))?),
                previous: None,
                generate,
            }
        }
        Command::Edit { item, expected } => Operation::Store {
            item,
            previous: Some(current(item, expected)?),
            generate: None,
        },
        Command::Remove { item, expected } => Operation::Remove(current(item, expected)?),
    };
    state.owner()?;
    ensure!(
        state.pending.is_empty(),
        "resolve pending work with vault sync"
    );
    let Outcome::Prepared(record) = agent.secrets(domain, op)? else {
        anyhow::bail!("expected protected entry")
    };
    ensure!(
        record.item.collection == domain.collection && record.schema == SCHEMA,
        "wrong entry address"
    );
    let signed = session.signer.sign(*record)?;
    let mut result = state.queue(&path, signed, false)?;
    state.sync(&session, &path)?;
    result["pending"] = json!(false);
    Ok(result)
}
