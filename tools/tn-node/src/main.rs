//! Foreground local operator. Only public service endpoints are attached.
mod direct;
mod direct_attach;
mod placement;
mod provider;
mod recovery;
mod requests;
mod seed;
mod setup;
mod standalone;
mod subject;
mod tracker;
mod trade;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use crypto::Wallet;
use serde_json::{Value, json};
use service_host::{Network, directory_host};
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
    /// Create or inspect the public credential before provisioning credit accounts.
    ServiceKey {
        #[arg(value_parser=["archive","payment","clearer","tracker"])]
        role: String,
    },
    /// Operate a closed cooperative credit ledger with a pinned opening allocation.
    Ledger {
        #[arg(long)]
        network: PathBuf,
        #[arg(long)]
        opening: PathBuf,
    },
    /// Verify Archive delivery evidence and file payment instructions.
    Clear {
        #[arg(long)]
        network: PathBuf,
        #[arg(long)]
        custodian: crypto::Id,
    },
    /// Pay for a verified seed of a signed edition accepted by this IDS.
    Seed {
        #[arg(long)]
        order: PathBuf,
        #[arg(long)]
        objects: PathBuf,
    },
    /// Offer retention and block delivery with a physical byte limit.
    Archive {
        #[arg(long)]
        network: PathBuf,
        /// Opt in to buying missing blocks under a JSON operator policy.
        #[arg(long)]
        distribution: Option<PathBuf>,
        /// Explicit cooperative credit policy for sales and optional acquisitions.
        #[arg(long)]
        trade: Option<PathBuf>,
        #[arg(long, default_value_t = 1_073_741_824)]
        capacity: u64,
    },
    /// Select one verified service block for resale or release a cache holding.
    Cache {
        #[arg(long)]
        hash: crypto::Address,
        #[arg(long,conflicts_with_all=["host_cache","evict"])]
        source: Option<crypto::Id>,
        #[arg(long, conflicts_with = "evict")]
        host_cache: Option<PathBuf>,
        #[arg(long, default_value_t = 3600)]
        ttl: u64,
        #[arg(long, default_value_t = 262144)]
        max_bytes: u32,
        #[arg(long)]
        evict: bool,
    },
    /// Publish or withdraw a block listing at the selected record directories.
    Advertise {
        #[arg(long, required = true)]
        directory: Vec<crypto::Id>,
        #[arg(long)]
        hash: crypto::Address,
        #[arg(long, default_value_t = 3600)]
        ttl: u64,
        #[arg(long)]
        withdraw: bool,
    },
    /// Run a local-only tracker with independent admission and work limits.
    Tracker {
        #[arg(long)]
        network: PathBuf,
        #[arg(long)]
        policy: PathBuf,
    },
    /// Serve one club's roster and issue keys to eligible readers.
    Community {
        #[arg(long)]
        network: PathBuf,
        /// Recognized persona allowed to change the roster.
        #[arg(long)]
        authority: crypto::Id,
    },
    /// Run a signed record directory. Omit peers for local storage only.
    Directory {
        #[arg(long)]
        network: PathBuf,
        #[arg(long)]
        peer: Vec<crypto::Id>,
    },
    /// Run an independent IDS against a pinned public directory.
    Host {
        #[arg(long)]
        supplier: Option<crypto::Id>,
        #[arg(long)]
        network: PathBuf,
    },
    /// Verify an owner export at this storage operator.
    Import {
        package: PathBuf,
        /// Supply a new ID to request fresh visibility after closing a previous import.
        #[arg(long)]
        operation: Option<crypto::Id>,
    },
    /// Withdraw temporary visibility after an interrupted import.
    CloseLookup {
        package: PathBuf,
        /// Match the import's operation ID if one was supplied.
        #[arg(long)]
        operation: Option<crypto::Id>,
    },
    Init {
        /// Provision a fresh IDS with an opaque destination and a private local contact.
        #[arg(long)]
        routed: bool,
        alias: String,
    },
    /// Sign the public direct contact for a stopped, routed installation.
    Contacts {
        #[arg(long)]
        link_policy: PathBuf,
        #[arg(long, default_value_t = 3600)]
        seconds: u64,
    },
    Start {
        /// Expose the directory and IDS read interfaces to the configured neighbor.
        #[arg(long)]
        link_policy: Option<PathBuf>,
        /// Run a private zero-price Archive for streamed IDS submissions.
        #[arg(long, conflicts_with = "supplier")]
        archive: bool,
        /// Select an independently operated zero-price Archive by GUID.
        #[arg(long)]
        supplier: Option<crypto::Id>,
        /// Host a general record Directory with its own credential.
        #[arg(long)]
        records: bool,
        /// Maximum accepted revisions per local IDS collection during this run.
        #[arg(long,default_value_t=1024,value_parser=clap::value_parser!(u16).range(1..=1024))]
        revision_limit: u16,
        #[arg(long)]
        console_stdin: bool,
    },
    /// Inspect a local subject or request an operator-approved status revision.
    Subject {
        subject: crypto::Id,
        #[arg(value_enum, requires = "revision")]
        action: Option<subject::Change>,
        #[arg(requires="action", value_parser=clap::value_parser!(u64).range(1..))]
        revision: Option<u64>,
    },
    Status,
    Stop,
    #[command(hide = true)]
    Ids {
        #[arg(long)]
        link_policy: Option<PathBuf>,
        #[arg(long)]
        supplier: Option<crypto::Id>,
        revision_limit: u16,
    },
}

fn host(
    lab: Arc<Network>,
    wallet: Arc<Wallet>,
    role: &'static str,
    path: &Path,
    limit: u16,
    supplier: Option<crypto::Id>,
) -> Result<()> {
    let mut listener = Listener::bind(path)?;
    setup::private(path, true)?;
    thread::spawn(move || {
        loop {
            if let Ok(pipe) = listener.accept() {
                let lab = lab.clone();
                let wallet = wallet.clone();
                thread::spawn(move || {
                    let retain = |pin: &protocol::resources::Exact, payload, path: &Path| {
                        placement::retain(
                            &lab,
                            &wallet,
                            placement::Policy {
                                supplier: supplier.context("missing supplier")?,
                                small: false,
                                lifetime: 365 * 86400,
                            },
                            pin,
                            payload,
                            path,
                        )
                    };
                    let place = if role == "ids" && supplier.is_some() {
                        Some(&retain as &identity::collections::Placement)
                    } else {
                        None
                    };
                    let _ = directory_host::serve_with_limit(
                        &lab,
                        role,
                        &wallet,
                        pipe,
                        limit.into(),
                        place,
                    );
                });
            }
        }
    });
    Ok(())
}

fn ids(
    home: &Path,
    pins: &Pins,
    limit: u16,
    supplier: Option<crypto::Id>,
    link_policy: Option<&Path>,
) -> Result<()> {
    let _guard = fs::File::open(home)?;
    _guard.try_lock()?;
    ensure!(
        !home.join("retired").try_exists()?
            && !home.with_file_name("recovery-stage").try_exists()?,
        "retired or staged operator"
    );
    let (lab, wallet) = pins.service(home, "ids")?;
    serve_ids(
        lab,
        wallet,
        &pins.network,
        pins.provider()?,
        limit,
        supplier,
        link_policy,
    )
}

fn serve_ids(
    lab: Network,
    wallet: Wallet,
    network: &client::Authority,
    provider: client::Authority,
    limit: u16,
    supplier: Option<crypto::Id>,
    link_policy: Option<&Path>,
) -> Result<()> {
    let (lab, wallet) = (Arc::new(lab), Arc::new(wallet));
    let endpoint = lab.path.with_file_name("data");
    host(
        lab.clone(),
        wallet.clone(),
        "ids",
        &endpoint,
        limit,
        supplier,
    )?;
    if let Some(change) = setup::initial_route(
        network.issuer.id,
        &wallet,
        &network.resolve(wallet.id())?,
        protocol::profiles::IDS,
        provider.connection_method()?,
    )? {
        network.register_service(&change)?;
    }
    let data = identity::IdentityData::at(&lab.providers, provider.issuer, network.issuer);
    if data.find(provider.issuer.id, "ids/2")?.is_none() {
        let descriptor = protocol::Descriptor {
            profile: "ids/2".into(),
            description: "Identity data service".into(),
        };
        let (_, _, revision) = network.public_provider(provider.issuer.id)?;
        data.publish(
            &wallet,
            descriptor.submission(wallet.as_ref(), provider.issuer.id, revision, 0)?,
            |q| network.lookup(q),
        )?;
    }
    check(network, &provider)?;
    if let Some(policy) = link_policy {
        provider.endpoint.destination()?;
        direct::listen(policy, lab.clone(), wallet.clone(), "ids", limit, None)?;
    }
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
    check(&pins.network, &pins.provider()?)
}
fn check(network: &client::Authority, provider: &client::Authority) -> Result<()> {
    ensure!(
        network.resolve(network.issuer.id)?.credential == network.issuer,
        "network pin changed"
    );
    let route = network.locate(provider.issuer.id, "ids/2")?;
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
fn start(
    home: &Path,
    pins: &Pins,
    console_stdin: bool,
    limit: u16,
    options: (bool, bool),
    mut supplier: Option<crypto::Id>,
    link_policy: Option<&Path>,
) -> Result<()> {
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
        pins.network.endpoint.local_path()?,
        limit,
        None,
    )?;
    let (archive, records) = options;
    let (submit, incoming) = std::sync::mpsc::sync_channel(2);
    if let Some(policy) = link_policy {
        pins.provider()?.endpoint.destination()?;
        direct::listen(
            policy,
            lab.clone(),
            admin.clone(),
            "network",
            limit,
            Some(submit),
        )?;
    }
    let mut children = vec![];
    let mut services = vec![];
    let mut status = json!({"status":"ready"});
    for (enabled, role) in [(archive, "archive"), (records, "directory")] {
        if enabled {
            let (child, id) = local_service(home, pins, &lab, &admin, role)?;
            children.push(child);
            services.push(id);
            status[role] = json!(id.to_string());
            if role == "archive" {
                supplier = Some(id);
            }
        }
    }
    if let Some(id) = supplier {
        pins.network.locate(id, protocol::profiles::ARCHIVE)?;
        circuit::Ncs::at(&lab.providers, admin.credential()).bootstrap(&admin, pins.ids.id, id)?;
        status["supplier"] = json!(id.to_string());
    }
    let mut service = Service(
        Command::new(env::current_exe()?)
            .arg("--home")
            .arg(home)
            .arg("ids")
            .arg(limit.to_string())
            .args(
                link_policy
                    .into_iter()
                    .flat_map(|p| [std::ffi::OsStr::new("--link-policy"), p.as_os_str()]),
            )
            .args(
                supplier
                    .into_iter()
                    .flat_map(|id| ["--supplier".to_string(), id.to_string()]),
            )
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
    let apply = listen(&pins.network.endpoint.local_path()?.join("apply"))?;
    let shutdown = listen(&home.join("stop"))?;
    let mut console = if console_stdin {
        fs::File::from(rustix::io::dup(io::stdin())?)
    } else {
        fs::File::open("/dev/tty")?
    };
    println!("{}", status);
    io::stdout().flush()?;
    loop {
        ensure!(service.0.try_wait()?.is_none(), "IDS exited unexpectedly");
        for child in &mut children {
            ensure!(
                child.0.try_wait()?.is_none(),
                "local service exited unexpectedly"
            );
        }
        if let Some(mut control) = accept(&shutdown)? {
            let mut command = [0; 4];
            if control.read_exact(&mut command).is_ok() && command == *b"stop" {
                drop(service);
                control.write_all(b"ok")?;
                return Ok(());
            }
        }
        if let Ok(application) = incoming.try_recv()
            && std::time::Instant::now() < application.deadline
        {
            let result = requests::redeem(&mut console, pins, &lab, &admin, application.claim)
                .map_err(|e| e.to_string());
            let _ = application.reply.send(result);
        }
        if let Some(mut stream) = accept(&apply)? {
            let result = requests::handle(&mut stream, &mut console, pins, &lab, &admin, &services)
                .map_err(|e| e.to_string());
            let _ = transport::send(&mut stream, &serde_json::to_vec(&result)?);
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn local_service(
    home: &Path,
    pins: &Pins,
    lab: &Network,
    admin: &Wallet,
    role: &str,
) -> Result<(Service, crypto::Id)> {
    let dir = home.join(format!("local-{role}"));
    setup::create(&dir)?;
    let key = setup::key(&dir, role)?;
    let proof = key.sign(protocol::resolution::Registration {
        network: admin.id(),
        recovery: admin.credential(),
    })?;
    if !lab.directory()?.registered(&proof)? {
        directory_host::enroll(
            &lab.path,
            directory_host::Enrollment {
                participants: vec![proof],
                identity: None,
                permissions: vec![],
            },
        )?;
    }
    let pin = dir.join("network");
    store::save(&pin, &pins.network)?;
    let mut child = Service(
        Command::new(env::current_exe()?)
            .arg("--home")
            .arg(&dir)
            .arg(role)
            .arg("--network")
            .arg(pin)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line)?;
    let reply: Value = serde_json::from_str(&line).context("local service did not start")?;
    ensure!(
        reply["status"] == "ready" && reply["service"] == json!(key.credential()),
        "unrecognized local service"
    );
    Ok((child, key.id()))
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
        Action::ServiceKey { role } => {
            setup::create(&home)?;
            let _lock = setup::lock(&home.join("service"))?;
            let key = setup::key(&home, role)?;
            println!(
                "{}",
                json!({"service":key.credential(),"guid":key.id().to_string()})
            );
            return Ok(());
        }
        Action::Ledger { network, opening } => return trade::ledger(&home, network, opening),
        Action::Clear { network, custodian } => return trade::clearing(&home, network, *custodian),
        Action::Seed { order, objects } => return seed::run(&home, order, objects),
        Action::Archive {
            trade,
            network,
            capacity,
            distribution,
        } => {
            return standalone::archive(
                &home,
                network,
                *capacity,
                distribution.as_deref(),
                trade.as_deref(),
            );
        }
        Action::Cache {
            hash,
            source,
            host_cache,
            ttl,
            max_bytes,
            evict,
        } => {
            return standalone::cache(
                &home,
                *hash,
                *source,
                host_cache.as_deref(),
                *ttl,
                *max_bytes,
                *evict,
            );
        }
        Action::Advertise {
            directory,
            hash,
            ttl,
            withdraw,
        } => return standalone::advertise(&home, directory, *hash, *ttl, *withdraw),
        Action::Tracker { network, policy } => return tracker::run(&home, network, policy),
        Action::Community { network, authority } => {
            return standalone::community(&home, network, *authority);
        }
        Action::Directory { network, peer } => return standalone::directory(&home, network, peer),
        Action::Host { network, supplier } => return provider::run(&home, network, *supplier),
        Action::Import { package, operation } => {
            return provider::import(&home, package, *operation, false);
        }
        Action::CloseLookup { package, operation } => {
            return provider::import(&home, package, *operation, true);
        }
        _ => {}
    }
    if let Action::Init { alias, routed } = cli.action {
        println!("{}", json!(setup::init(&home, &alias, routed)?));
        return Ok(());
    }
    let pins = Pins::open(&home)?;
    let stop = home.join("stop");
    match cli.action {
        Action::Contacts {
            link_policy,
            seconds,
        } => {
            println!(
                "{}",
                serde_json::to_string(&direct::publish(&home, &pins, &link_policy, seconds)?)?
            );
            Ok(())
        }
        Action::Start {
            link_policy,
            archive,
            supplier,
            records,
            console_stdin,
            revision_limit,
        } => start(
            &home,
            &pins,
            console_stdin,
            revision_limit,
            (archive, records),
            supplier,
            link_policy.as_deref(),
        ),
        Action::Ids {
            revision_limit,
            supplier,
            link_policy,
        } => ids(
            &home,
            &pins,
            revision_limit,
            supplier,
            link_policy.as_deref(),
        ),
        Action::Subject {
            subject,
            action,
            revision,
        } => subject::command(&home, &pins, subject, action.zip(revision)),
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
        | Action::ServiceKey { .. }
        | Action::Ledger { .. }
        | Action::Clear { .. }
        | Action::Seed { .. }
        | Action::Archive { .. }
        | Action::Cache { .. }
        | Action::Advertise { .. }
        | Action::Tracker { .. }
        | Action::Community { .. }
        | Action::Directory { .. }
        | Action::Host { .. } => unreachable!(),
    }
}
