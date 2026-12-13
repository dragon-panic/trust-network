//! Foreground local operator. Only public service endpoints are attached.
mod provider;
mod recovery;
mod requests;
mod setup;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use client::{Decision, Reply};
use crypto::Wallet;
use runtime::{Network, directory_host};
use serde_json::{Value, json};
use setup::Pins;
use std::{
    env, fs,
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    os::unix::{
        fs::FileTypeExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    thread,
    time::Duration,
};
use transport::pipe::Listener;

#[derive(Parser)]
struct Cli {
    /// Private operator directory.
    #[arg(long)]
    home: PathBuf,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    #[command(hide = true)]
    StageNew {
        alias: String,
    },
    /// Export a signed offline cutoff to the trusted recovery tool.
    Snapshot {
        #[arg(long)]
        recipient: crypto::Address,
        #[arg(long)]
        role: Vec<String>,
        #[arg(long)]
        retire: bool,
    },
    /// Verify the staged cutoff and suspend missing installations.
    Reconcile {
        #[arg(long)]
        owner: Vec<crypto::Id>,
    },
    /// Run an independent IDS against a pinned public directory.
    Host {
        #[arg(long)]
        network: PathBuf,
    },
    /// Verify an owner export at this storage operator.
    Import {
        package: PathBuf,
    },
    /// Withdraw temporary visibility after an interrupted import.
    CloseLookup {
        package: PathBuf,
    },
    Init {
        alias: String,
    },
    Start {
        /// Maximum accepted revisions per local IDS collection during this run.
        #[arg(long,default_value_t=1024,value_parser=clap::value_parser!(u16).range(1..=1024))]
        revision_limit: u16,
        #[arg(long)]
        console_stdin: bool,
    },
    Status,
    Stop,
    #[command(hide = true)]
    Ids {
        revision_limit: u16,
    },
}

fn host(
    lab: Arc<Network>,
    wallet: Arc<Wallet>,
    role: &'static str,
    path: &Path,
    limit: u16,
) -> Result<()> {
    let mut listener = Listener::bind(path)?;
    setup::private(path, true)?;
    thread::spawn(move || {
        loop {
            if let Ok(pipe) = listener.accept() {
                let lab = lab.clone();
                let wallet = wallet.clone();
                thread::spawn(move || {
                    let _ =
                        directory_host::serve_with_limit(&lab, role, &wallet, pipe, limit.into());
                });
            }
        }
    });
    Ok(())
}

fn ids(home: &Path, pins: &Pins, limit: u16) -> Result<()> {
    let _guard = fs::File::open(home)?;
    _guard.try_lock()?;
    ensure!(
        !home.join("retired").try_exists()?
            && !home.with_file_name("recovery-stage").try_exists()?,
        "retired or staged operator"
    );
    let (lab, wallet) = pins.service(home, "ids")?;
    serve_ids(lab, wallet, &pins.network, pins.provider(), limit)
}

fn serve_ids(
    lab: Network,
    wallet: Wallet,
    network: &client::Authority,
    provider: client::Authority,
    limit: u16,
) -> Result<()> {
    let (lab, wallet) = (Arc::new(lab), Arc::new(wallet));
    let endpoint = provider.endpoint.clone();
    host(lab.clone(), wallet.clone(), "ids", &endpoint, limit)?;
    if matches!(
        provider.ask(Decision::Route(wallet.id()))?,
        Reply::Route(None)
    ) {
        directory_host::advertise(&lab, &wallet, &endpoint)?;
    }
    let data = identity::IdentityData::at(&lab.providers, provider.issuer);
    if data.find(provider.issuer.id, "ids/1")?.is_none() {
        let descriptor = protocol::Descriptor {
            profile: "ids/1".into(),
            description: "Identity data service".into(),
        };
        let (_, _, revision) = network.public_provider(provider.issuer.id)?;
        data.publish(
            &wallet,
            network.issuer,
            descriptor.submission(wallet.as_ref(), provider.issuer.id, revision, 0)?,
            |q| network.lookup(q),
        )?;
    }
    check(network, &provider)?;
    println!(
        "{}",
        json!({"status":"ready","storage":provider.issuer.id.to_string()})
    );
    io::stdout().flush()?;
    // EOF also stops the service if its parent is killed.
    io::stdin().read_to_end(&mut Vec::new())?;
    Ok(())
}

fn health(pins: &Pins) -> Result<()> {
    check(&pins.network, &pins.provider())
}
fn check(network: &client::Authority, provider: &client::Authority) -> Result<()> {
    ensure!(
        network.resolve(network.issuer.id)?.credential == network.issuer,
        "network pin changed"
    );
    let (_, route) = network.service(provider.issuer.id, "ids/1")?;
    ensure!(
        route.credential == provider.issuer && route.endpoint == provider.endpoint,
        "IDS pin or route changed"
    );
    Ok(())
}

fn listen(path: &Path) -> Result<UnixListener> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        ensure!(meta.file_type().is_socket(), "unexpected control file");
        fs::remove_file(path)?;
    }
    let socket = UnixListener::bind(path)?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

struct Service(Child);
impl Drop for Service {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}
fn accept(listener: &UnixListener) -> Result<Option<UnixStream>> {
    match listener.accept() {
        Ok((s, _)) => {
            s.set_read_timeout(Some(Duration::from_secs(3)))?;
            s.set_write_timeout(Some(Duration::from_secs(3)))?;
            Ok(Some(s))
        }
        Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn start(home: &Path, pins: &Pins, console_stdin: bool, limit: u16) -> Result<()> {
    let _guard = setup::lock(home)?;
    ensure!(
        !home.join("retired").try_exists()?
            && !home.with_file_name("recovery-stage").try_exists()?,
        "retired or staged operator"
    );
    let (lab, admin) = pins.service(home, "network")?;
    let (lab, admin) = (Arc::new(lab), Arc::new(admin));
    host(
        lab.clone(),
        admin.clone(),
        "network",
        &pins.network.endpoint,
        limit,
    )?;
    let mut service = Service(
        Command::new(env::current_exe()?)
            .arg("--home")
            .arg(home)
            .arg("ids")
            .arg(limit.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut ready = String::new();
    BufReader::new(service.0.stdout.take().unwrap()).read_line(&mut ready)?;
    ensure!(
        serde_json::from_str::<Value>(&ready)?["status"] == "ready",
        "IDS startup failed"
    );
    let apply = listen(&pins.network.endpoint.join("apply"))?;
    let shutdown = listen(&home.join("stop"))?;
    let mut console = if console_stdin {
        fs::File::from(rustix::io::dup(io::stdin())?)
    } else {
        fs::File::open("/dev/tty")?
    };
    println!("{}", json!({"status":"ready"}));
    io::stdout().flush()?;
    loop {
        ensure!(service.0.try_wait()?.is_none(), "IDS exited unexpectedly");
        if let Some(mut control) = accept(&shutdown)? {
            let mut command = [0; 4];
            if control.read_exact(&mut command).is_ok() && command == *b"stop" {
                drop(service);
                control.write_all(b"ok")?;
                return Ok(());
            }
        }
        if let Some(mut stream) = accept(&apply)? {
            let result = requests::handle(&mut stream, &mut console, pins, &lab, &admin)
                .map_err(|e| e.to_string());
            let _ = transport::send(&mut stream, &serde_json::to_vec(&result)?);
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn state(pins: &Pins, status: &str) -> Value {
    let mut value = json!(pins);
    value["status"] = json!(status);
    value["storage"] = json!(pins.ids.id.to_string());
    value
}
fn main() -> Result<()> {
    rustix::process::umask(rustix::fs::Mode::from_bits_truncate(0o077));
    let cli = Cli::parse();
    let home = setup::absolute(cli.home)?;
    match &cli.action {
        Action::StageNew { alias } => {
            println!("{}", json!(setup::fresh(&home, alias)?));
            return Ok(());
        }
        Action::Snapshot {
            recipient,
            role,
            retire,
        } => return recovery::snapshot(&home, recipient.as_bytes(), role, *retire),
        Action::Reconcile { owner } => return recovery::reconcile(&home, owner),
        Action::Host { network } => return provider::run(&home, network),
        Action::Import { package } => return provider::import(&home, package, false),
        Action::CloseLookup { package } => return provider::import(&home, package, true),
        _ => {}
    }
    if let Action::Init { alias } = cli.action {
        println!("{}", json!(setup::init(&home, &alias)?));
        return Ok(());
    }
    let pins = Pins::open(&home)?;
    let stop = home.join("stop");
    match cli.action {
        Action::Start {
            console_stdin,
            revision_limit,
        } => start(&home, &pins, console_stdin, revision_limit),
        Action::Ids { revision_limit } => ids(&home, &pins, revision_limit),
        Action::Status => {
            let status = if setup::lock(&home).is_ok() {
                "stopped"
            } else {
                health(&pins)?;
                "ready"
            };
            println!("{}", state(&pins, status));
            Ok(())
        }
        Action::Stop => {
            let mut socket = UnixStream::connect(stop).context("node not running")?;
            socket.set_read_timeout(Some(Duration::from_secs(130)))?;
            socket.write_all(b"stop")?;
            let mut ack = [0; 2];
            socket.read_exact(&mut ack)?;
            ensure!(&ack == b"ok", "shutdown unconfirmed");
            let _guard = fs::File::open(home.with_file_name(".node.lock"))?;
            _guard.lock()?;
            println!("{}", state(&pins, "stopped"));
            Ok(())
        }
        Action::StageNew { .. }
        | Action::Snapshot { .. }
        | Action::Reconcile { .. }
        | Action::Init { .. }
        | Action::Import { .. }
        | Action::CloseLookup { .. }
        | Action::Host { .. } => unreachable!(),
    }
}
