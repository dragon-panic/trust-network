//! Foreground, single-writer signing agent for Linux.
mod backup;
mod console;
mod personas;
mod policy;
mod private;
mod recovery;
mod secrets;
mod sign;
mod task;
mod transfer;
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
    Address,
    activity::Peer,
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
    #[command(subcommand)]
    Recovery(recovery::Action),
    Recover(recovery::Restore),
    /// Create an empty encrypted vault.
    Init,
    /// Change the vault passphrase while the agent is stopped.
    Passwd,
    /// Unlock until locked or idle.
    Serve {
        /// Application and external signer policy. Defaults to the sibling tn executable.
        #[arg(long)]
        policy: Option<PathBuf>,
        /// Add file access for the selected desktop persona.
        #[arg(long, requires = "desktop")]
        files: bool,
        /// Offer the sibling desktop a selected persona for notes.
        #[arg(long, conflicts_with = "policy")]
        desktop: bool,
        /// Allow signatures on publication and review records.
        #[arg(long, requires = "desktop")]
        publications: bool,
        /// Permit separately approved posts to private channels.
        #[arg(long, requires = "desktop")]
        channels: bool,
        /// Allow the selected persona to sign individually approved parts orders.
        #[arg(long, requires = "desktop")]
        orders: bool,
        /// Allow private follows and reading state in this dedicated collection.
        #[arg(long, requires = "desktop")]
        reading_collection: Option<trust_network::Id>,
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

// Only classify the exact sibling program after policy.peer verified the
// connected executable against the file pinned when the agent started.
fn peer_class(program: &Path) -> Peer {
    if let Ok(agent) = env::current_exe() {
        if program == agent.with_file_name("tn") {
            return Peer::Cli;
        }
        if program == agent.with_file_name("tn-app") {
            return Peer::Desktop;
        }
    }
    Peer::Other
}

fn audit(
    home: &Path,
    app: Option<&Path>,
    operation: &str,
    fingerprint: Option<Address>,
    allowed: bool,
    confirmation: Option<bool>,
) -> Result<()> {
    let event = serde_json::json!({
        "time":SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        "application":app,
        "peer":app.map(peer_class),
        "confirmation":confirmation,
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
    audit(home, None, "unlock", None, true, None)?;
    println!("ready");
    io::stdout().flush()?;
    // Keep idle handles off the request path. All decisions and vault writes
    // still run serially, including revocation before the next signature.
    let mut clients: Vec<(UnixStream, personas::Approval)> = Vec::new();
    let mut choices = policy::Choices::default();
    let mut expires = Instant::now() + idle;
    loop {
        let mut fds: Vec<_> = std::iter::once(listener.as_raw_fd())
            .chain(clients.iter().map(|(s, _)| s.as_raw_fd()))
            .map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        vault.expire();
        let deadline = vault.next_expiry().map_or(expires, |t| t.min(expires));
        if let Err(e) = console::wait(&mut fds, deadline) {
            if e.kind() == io::ErrorKind::TimedOut {
                if Instant::now() < expires {
                    continue;
                }
                return audit(home, None, "idle", None, true, None);
            }
            return Err(e.into());
        }
        // A task is live only while its parent connection remains open.
        // Retire hung-up peers before servicing a queued task or ticket.
        let mut retired = false;
        for (index, fd) in fds[1..].iter().enumerate().rev() {
            if fd.revents & libc::POLLHUP != 0 {
                clients.swap_remove(index);
                retired = true;
            }
        }
        if retired {
            continue;
        }
        let (mut stream, mut approval) = if fds[0].revents != 0 {
            (listener.accept()?.0, None)
        } else {
            let index = fds[1..]
                .iter()
                .position(|p| p.revents != 0)
                .context("no ready client")?;
            let (stream, approval) = clients.swap_remove(index);
            (stream, Some(approval))
        };
        vault.expire();
        let mut invalidate = None;
        let peer = policy.peer(&stream).ok();
        let until = expires.min(Instant::now() + Duration::from_secs(120));
        let mut operation = "invalid";
        let mut digest = None;
        let mut confirmation = None;
        let mut pending_choice = None;
        let result = (|| -> Result<Reply> {
            let mut input = Input(&stream, until.min(Instant::now() + Duration::from_secs(5)));
            let bytes = transport::packet(&mut input)?.context("missing request")?;
            let fingerprint = Address::of(&bytes);

            let request: Request = serde_json::from_slice(&bytes)?;
            operation = request.audit_operation();
            let app = peer.context("unknown caller")?;
            ensure!(
                approval.as_ref().is_none_or(|a| a.application == app.name),
                "peer changed"
            );
            if app.manager && matches!(request, Request::Sign { .. }) {
                digest = Some(fingerprint);
            }
            let mut session = Session {
                clients: &mut clients,
                choices: &choices,
                pending_choice: &mut pending_choice,
                confirmation: &mut confirmation,
                approval: &mut approval,
                invalidate: &mut invalidate,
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
            confirmation,
        )?;
        // A failed audit or expired request must never grant remembered access.
        // Stop on an uncertain write before another request can reuse it.
        if vault.dirty {
            if result.is_err() {
                return result.map(|_| ());
            }
            vault
                .save()
                .context("vault update failed, restart and check keys and bindings")?;
            match &result {
                Ok(Reply::Transfer(out)) => {
                    if let trust_network::agent::transfer::Outcome::Installed(people) = out.as_ref()
                    {
                        for person in people.iter().filter(|p| !p.keys.is_empty()) {
                            choices.forget_subject(person.subject);
                        }
                        clients.retain(|(_, a)| {
                            !people
                                .iter()
                                .any(|p| p.subject == a.subject && !p.keys.is_empty())
                        });
                    }
                }
                Ok(Reply::Backup(out)) => {
                    if let trust_network::agent::backup::Outcome::Verified(key) = out.as_ref() {
                        choices.forget_subject(key.credential.id);
                        clients.retain(|(_, a)| a.subject != key.credential.id);
                    }
                }
                _ => {}
            }
            expires = Instant::now() + idle;
        }
        if operation == "choose"
            && let (Ok(Reply::Selected(subject)), Some(app)) = (&result, peer)
        {
            let network = approval.as_ref().context("missing selection")?.network;
            clients.retain(|(_, a)| {
                a.application != app.name || a.network != network || a.subject == *subject
            });
        }
        if let Some((name, network)) = invalidate {
            choices.clear(&vault::binding_name(&name, network));
            clients.retain(|(_, a)| a.application != name || a.network != network);
        }
        let lock = matches!(result, Ok(Reply::Locked));
        if matches!(result, Ok(Reply::Signature(_))) {
            if let Some(scope) = pending_choice {
                choices.insert(scope);
            }
            expires = Instant::now() + idle;
        }
        // Never reflect parse errors, filenames or signer diagnostics to a caller.
        let response: Response = result.map_err(|_| format!("agent denied {operation}"));
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        if transport::send(&mut stream, &serde_json::to_vec(&response)?).is_ok()
            && let Some(approval) = approval
            && operation != "invalid"
        {
            clients.push((stream, approval));
        }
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
    ensure!(
        matches!(args.command, Command::Recover(_)) || !home.join("recovery-stage").try_exists()?,
        "recovery installation suspended"
    );
    ensure!(
        !args.console_stdin || !matches!(&args.command, Command::Recover(_) | Command::Recovery(_)),
        "recovery requires the trusted terminal"
    );
    let unattended = matches!(
        &args.command,
        Command::Recovery(
            recovery::Action::Backup {
                final_cutoff: false,
                ..
            } | recovery::Action::Status { .. }
                | recovery::Action::Retry { .. }
        )
    );
    let mut console = if unattended {
        Console::unattended()?
    } else {
        Console::open(args.console_stdin)?
    };
    match args.command {
        Command::Recovery(action) => recovery::run(&home.canonicalize()?, &mut console, action),
        Command::Recover(args) => recovery::restore(&home.canonicalize()?, &mut console, args),
        Command::Init => Vault::init(path, &console.new_password()?),
        Command::Passwd => {
            let vault = Vault::unlock(path, &console.password("Current passphrase > ")?)?;
            vault.rekey(&console.new_password()?)
        }
        Command::Serve {
            policy,
            files,
            desktop,
            publications,
            channels,
            orders,
            reading_collection,
            idle_seconds,
        } => {
            let policy = Policy::for_console(
                policy.as_deref(),
                files,
                desktop,
                publications,
                channels,
                orders,
                reading_collection,
            )?;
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

#[cfg(test)]
mod observation_tests;
