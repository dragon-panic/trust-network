//! Foreground, single-writer signing agent for Linux.
mod console;
mod policy;
mod sign;
mod vault;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use console::Console;
use policy::Policy;
use sign::Session;
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Statement,
    agent::{Reply, Request, Response},
};
use vault::Vault;

#[derive(Parser)]
struct Cli {
    /// Private directory (TN_HOME or ~/.tn).
    #[arg(long, global = true)]
    home: Option<PathBuf>,
    /// Read secrets and decisions from a private supervisor pipe instead of /dev/tty.
    #[arg(long, global = true)]
    console_stdin: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Create an empty encrypted vault.
    Init,
    /// Change the vault passphrase while the agent is stopped.
    Passwd,
    /// Unlock until locked or idle.
    Serve {
        /// Application and external signer policy. Defaults to the sibling tn executable.
        #[arg(long)]
        policy: Option<PathBuf>,
        #[arg(long,default_value_t=900,value_parser=clap::value_parser!(u64).range(1..=86400))]
        idle_seconds: u64,
    },
}

struct Socket(PathBuf);
impl Drop for Socket {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Input<'a>(&'a UnixStream, Instant);
impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0
            .set_read_timeout(Some(self.1.saturating_duration_since(Instant::now())))?;
        self.0.read(buf)
    }
}

fn action(request: &Request) -> &'static str {
    use trust_network::{
        Connect,
        audit::Audit,
        resolution::{KeyChange, Registration},
        resources::{Record, schema::Schema},
    };
    match request {
        Request::List => "list",
        Request::Lock => "lock",
        Request::Create { .. } => "create",
        Request::Import { .. } => "import",
        Request::Sign { schema, .. } => match schema.as_str() {
            Connect::SCHEMA => "connect",
            Registration::SCHEMA => "register",
            KeyChange::SCHEMA => "rotate",
            Record::SCHEMA => "record",
            Schema::SCHEMA => "schema",
            Audit::SCHEMA => "audit",
            _ => "unsupported",
        },
    }
}

fn audit(
    home: &Path,
    app: Option<&Path>,
    operation: &str,
    fingerprint: Option<Address>,
    allowed: bool,
) -> Result<()> {
    let event = serde_json::json!({
        "time":SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        "application":app,
        "operation":operation,
        "request":fingerprint.map(|f|f.to_string()),
        "decision":if allowed {"allow"}else{"deny"}
    });
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(home.join("audit.jsonl"))?;
    vault::private(&log)?;
    writeln!(log, "{event}")?;
    log.sync_data()?;
    Ok(())
}

fn serve(
    home: &Path,
    mut vault: Vault,
    policy: Policy,
    console: &mut Console,
    idle: Duration,
) -> Result<()> {
    let mut keys = vault.keys();
    for external in &policy.external {
        sign::check_key(&keys, &external.key)?;
        keys.push(external.key.clone());
    }
    let path = home.join("agent.sock");
    if let Ok(m) = path.symlink_metadata() {
        ensure!(m.file_type().is_socket(), "unexpected file at socket path");
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path).context("bind private signing socket")?;
    let _socket = Socket(path.clone());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    audit(home, None, "unlock", None, true)?;
    println!("ready");
    io::stdout().flush()?;
    let mut expires = Instant::now() + idle;
    loop {
        if let Err(e) = console::ready(listener.as_raw_fd(), expires) {
            if e.kind() == io::ErrorKind::TimedOut {
                return audit(home, None, "idle", None, true);
            }
            return Err(e.into());
        }
        let (mut stream, _) = listener.accept()?;
        let peer = policy.peer(&stream).ok();
        let until = expires.min(Instant::now() + Duration::from_secs(120));
        let mut operation = "invalid";
        let mut digest = None;
        let result = (|| -> Result<Reply> {
            let mut input = Input(&stream, until.min(Instant::now() + Duration::from_secs(5)));
            let bytes = transport::packet(&mut input)?.context("missing request")?;
            let fingerprint = Address::of(&bytes);
            digest = Some(fingerprint);
            let request: Request = serde_json::from_slice(&bytes)?;
            operation = action(&request);
            let app = peer.context("unknown caller")?;
            let mut session = Session {
                vault: &mut vault,
                console,
                policy: &policy,
                app,
                until,
                fingerprint,
            };
            let reply = session.dispatch(request)?;
            ensure!(Instant::now() < until, "request expired");
            Ok(reply)
        })();
        audit(
            home,
            peer.map(|p| p.program.as_path()),
            operation,
            digest,
            result.is_ok(),
        )?;
        if result.as_ref().is_err_and(|e| e.is::<vault::SaveFailed>()) {
            return result.map(|_| ());
        }
        let lock = matches!(result, Ok(Reply::Locked));
        if matches!(result, Ok(Reply::Installed(_) | Reply::Signature(_))) {
            expires = Instant::now() + idle;
        }
        // Never reflect parse errors, filenames or signer diagnostics to a caller.
        let response: Response = result.map_err(|_| format!("agent denied {operation}"));
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let _ = transport::send(&mut stream, &serde_json::to_vec(&response)?);
        if lock {
            return Ok(());
        }
    }
}

fn main() -> Result<()> {
    let args = Cli::parse();
    let home = args
        .home
        .or_else(|| env::var_os("TN_HOME").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".tn")))
        .context("set TN_HOME or --home")?;
    let _lock = vault::exclusive(&home)?;
    let path = home.join("vault.json");
    let mut console = Console::open(args.console_stdin)?;
    match args.command {
        Command::Init => Vault::init(path, &console.new_password()?),
        Command::Passwd => {
            let vault = Vault::unlock(path, &console.password("Current passphrase > ")?)?;
            vault.rekey(&console.new_password()?)
        }
        Command::Serve {
            policy,
            idle_seconds,
        } => {
            let policy = Policy::load(policy.as_deref())?;
            let vault = Vault::unlock(path, &console.password("Passphrase > ")?)?;
            serve(
                &home,
                vault,
                policy,
                &mut console,
                Duration::from_secs(idle_seconds),
            )
        }
    }
}
