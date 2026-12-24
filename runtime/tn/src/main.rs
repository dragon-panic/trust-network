mod actions;
mod activity;
#[path = "../../activity_review.rs"]
mod activity_review;
mod backup;
mod browser;
mod catalog;
mod channel;
mod community;
mod confined;
mod display;
mod edit;
mod federation;
mod invitation;
mod links;
mod local;
mod node;
mod preferences;
mod private;
mod publication;
mod records;
mod transfer;
use catalog::Session;
use display::{Summary, print_result};
use records::{Get, Search, Watch};
use trust_network::{
    Address,
    resources::{MAX_PAGE, Query},
};

use anyhow::{Context as _, Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use local::{Home, load, names, save};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use trust_network::agent::Change;
use trust_network::{Authority, Signer, resolution::Registration};

#[derive(Clone, Copy, ValueEnum)]
enum Output {
    Text,
    Json,
}

/// Browse signed records and manage participant identities.
#[derive(Parser)]
struct Cli {
    /// Private client directory (defaults to TN_HOME or ~/.tn).
    #[arg(long, global = true)]
    home: Option<PathBuf>,
    /// Override the selected IDENTITY@NETWORK for this call.
    #[arg(long, global = true)]
    context: Option<String>,
    /// Use json for scripts and complete public credentials.
    #[arg(short, long, global = true, value_enum, default_value = "text")]
    output: Output,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create, follow or leave a local private channel view.
    #[command(subcommand)]
    Channel(channel::Command),
    /// Manage participant application bundles using the sibling Application Host.
    #[command(disable_help_flag = true)]
    App {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
    /// Review private activity reports offline as JSON.
    #[command(override_usage = activity_review::USAGE)]
    Review {
        #[arg(num_args = 1.., allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
    /// Operate the offline kit through the trusted agent terminal.
    #[command(disable_help_flag = true)]
    Recovery {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
    /// Stage, inspect, activate or rebuild an empty home.
    #[command(disable_help_flag = true)]
    Recover {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
    /// Exchange a single credential or placement with a pinned peer.
    #[command(subcommand)]
    Federation(federation::Action),
    /// Manage read grants and private lookup.
    #[command(subcommand)]
    Access(private::access::Action),
    /// Manage separately protected password collections.
    #[command(subcommand)]
    Vault(private::passwords::Vault),
    /// Save a login or request one reveal on the trusted terminal.
    Password(private::passwords::Password),
    /// Edit and follow signed publications.
    #[command(subcommand)]
    Publication(publication::Action),
    /// Manage encrypted private collections in this context.
    #[command(subcommand)]
    Private(private::Action),
    /// Initialize a local operator, attach the network and initialize a new vault if needed.
    Init {
        #[arg(long)]
        network: String,
        /// Give the new storage provider a stable routed destination. Opens no IP sockets.
        #[arg(long)]
        routed: bool,
        /// Use a private supervisor pipe for vault setup.
        #[arg(long)]
        console_stdin: bool,
    },
    /// Run the local operator in the foreground.
    Start {
        /// Expose the two read services on the configured private LAN interfaces.
        #[arg(long)]
        link_policy: Option<PathBuf>,
        /// Run a private zero-price Archive for streamed IDS submissions.
        #[arg(long, conflicts_with = "supplier")]
        archive: bool,
        /// Select an independently operated zero-price Archive by GUID.
        #[arg(long)]
        supplier: Option<trust_network::Id>,
        /// Host a general record Directory with its own credential.
        #[arg(long)]
        records: bool,
        /// Maximum accepted revisions per local IDS collection during this run.
        #[arg(long,default_value_t=1024,value_parser=clap::value_parser!(u16).range(1..=1024))]
        revision_limit: u16,
        /// Read operator decisions from a private supervisor pipe.
        #[arg(long)]
        console_stdin: bool,
    },
    /// Check the local network and identity data service.
    Status,
    /// Stop the local network and its data service.
    Stop,
    /// Request an initial assignment from the attached operator.
    #[command(subcommand)]
    Collection(CollectionCommand),
    /// Inspect membership or replace a club member's permissions.
    #[command(subcommand)]
    Community(community::Command),
    /// Navigate signed records using the selected context.
    Browse,
    /// Match local service profiles to a schema or a verified item.
    Actions {
        #[arg(required_unless_present = "schema", conflicts_with = "schema")]
        address: Option<String>,
        #[arg(long)]
        schema: Option<String>,
    },
    /// Preview or explicitly execute SampleInventory against an archive.
    Audit(actions::Audit),
    /// Inspect or lock the foreground signing agent.
    #[command(subcommand)]
    Agent(AgentCommand),
    /// Manage local signing identities.
    #[command(subcommand)]
    Identity(Identity),
    /// Manage independent identities and resume a pinned context.
    #[command(subcommand)]
    Persona(Identity),
    /// Remember service pins and check destinations in this context.
    #[command(subcommand)]
    Service(preferences::Service),
    /// Manage native program favorites and signing agent bindings.
    Program {
        /// Scope agent bindings and inspection to this pinned network.
        #[arg(long)]
        network: Option<String>,
        #[command(subcommand)]
        action: Program,
    },
    /// Inspect public keys or rotate on one network.
    #[command(subcommand)]
    Key(Key),
    /// Pin trusted networks and apply for enrollment.
    #[command(subcommand)]
    Network(Network),
    /// Select an identity and network pair.
    #[command(subcommand)]
    Context(Context),
    /// Resolve the selected identity and show the matching local key.
    Whoami,
    /// Rediscover the selected identity's collection assignments.
    Collections,
    /// Sign a portable schema statement.
    SignSchema { file: PathBuf },
    /// Define a collection already assigned by the network.
    Define(edit::Define),
    /// Create or replace a signed value.
    Put(edit::Put),
    /// Retire an item at its current revision.
    Remove {
        address: String,
        #[arg(long)]
        schema: String,
        #[arg(long)]
        expected: u64,
    },
    /// Print a stable address or pin the exact current signed record.
    Address {
        address: String,
        #[arg(long)]
        pin: bool,
    },
    /// Save a local @alias for a resource reference.
    Bookmark { alias: String, address: String },
    /// List outgoing relations without opening the targets.
    Links { address: String },
    /// Follow one named relationship.
    Follow {
        address: String,
        #[arg(long)]
        rel: String,
    },
    /// Search only the selected source collections for links to this item.
    Backlinks {
        address: String,
        #[arg(long = "in", required = true)]
        sources: Vec<String>,
        #[arg(long)]
        schema: Option<String>,
    },
    /// List a page of records in key order.
    Ls {
        collection: String,
        /// Limit all pages to List on this collection.
        #[arg(long)]
        limited: bool,
        #[arg(long)]
        schema: Option<String>,
        #[arg(long)]
        after: Option<Address>,
        #[arg(long,default_value_t=MAX_PAGE)]
        limit: usize,
        #[arg(long)]
        all: bool,
    },
    /// Fetch a verified current record.
    Get(Get),
    /// Search all pages of the selected sources.
    Query(Search),
    /// Store a named set of collection addresses.
    Group {
        name: String,
        #[arg(required = true)]
        sources: Vec<String>,
    },
    /// Set a local default collection for a schema.
    Default {
        collection: String,
        #[arg(long)]
        schema: String,
    },
    /// Start a snapshot or resume change notifications.
    Watch(Watch),
    /// Inspect a verified resource or its collection.
    #[command(subcommand)]
    Describe(Describe),
}
#[derive(Subcommand)]
enum CollectionCommand {
    /// Ask the local operator for placement and define the collection as owner.
    Create(edit::Define),
}
#[derive(Subcommand)]
enum Describe {
    /// Show a verified document from the catalog, or choose a collection with --in.
    Schema {
        name: String,
        #[arg(long = "in")]
        source: Option<String>,
    },
    /// Include the signed record, directory resolution and provider receipt.
    Item { address: String },
    /// Resolve a name or GUID and read the definition from its current provider.
    Collection { name: String },
}
#[derive(Subcommand)]
enum AgentCommand {
    Status,
    Lock,
}

#[derive(Subcommand)]
enum Program {
    /// Save a favorite without changing agent policy.
    Remember { program: String },
    /// Remove a favorite and its schema defaults.
    Forget { program: String },
    /// Prefer a remembered program for this schema.
    Default {
        program: String,
        #[arg(long)]
        schema: String,
    },
    /// List native programs configured in the signing agent.
    List,
    /// Show the executable, persona bindings and signing rules.
    Show { program: String },
    /// Give this program access to a persona.
    Bind { program: String, persona: String },
    /// Withdraw this program’s access to a persona.
    Unbind { program: String, persona: String },
    /// Select a bound persona, or clear the default with --clear.
    Use {
        program: String,
        #[arg(required_unless_present = "clear")]
        persona: Option<String>,
        #[arg(long, conflicts_with = "persona")]
        clear: bool,
    },
}

#[derive(Subcommand)]
enum Identity {
    /// Choose a subset at the trusted source console.
    Send {
        request: PathBuf,
        file: PathBuf,
        #[arg(long)]
        fingerprint: Address,
    },
    /// Install explicitly selected material after checking the sender's package digest.
    Accept {
        file: PathBuf,
        #[arg(long)]
        fingerprint: Address,
    },
    /// Preview received preferences for the selected context. Apply only after review.
    Review {
        #[arg(long)]
        package: Option<Address>,
        #[arg(long)]
        apply: Option<Address>,
    },
    /// Create a one-time transfer request and display its fingerprint.
    Receive {
        file: PathBuf,
        #[arg(long, default_value_t = 600)]
        seconds: u64,
    },
    /// Invalidate an outstanding transfer request.
    Cancel { transaction: trust_network::Id },
    /// Select a network or resume this persona's last selection.
    Use {
        name: String,
        #[arg(long)]
        network: Option<String>,
    },
    /// Generate a new identity and its initial agent key.
    Create { name: String },
    /// Ask the agent to import a private wallet from a local file.
    Import {
        name: String,
        file: PathBuf,
        #[arg(long, default_value = "initial")]
        key: String,
    },
    /// List local identities.
    List,
    /// Show the ID and key fingerprint. Use -o json to export the public credential.
    Show {
        name: String,
        #[arg(long, default_value = "initial")]
        key: String,
    },
}
#[derive(Subcommand)]
enum Key {
    /// Protect one named software key using an independent passphrase.
    Backup(backup::Save),
    /// List local backup records. A saved location can go offline.
    Backups,
    /// Test decryption of a backup without installing it.
    Check(backup::Read),
    /// Install one verified key. This does not change network recognition.
    Restore(backup::Read),
    /// Generate another key for this identity without changing network recognition.
    Create { identity: String, name: String },
    /// List the public credentials of a local identity.
    List { identity: Option<String> },
    /// Create or select a local key. Retry using the same key name.
    Rotate {
        identity: Option<String>,
        #[arg(long)]
        to: String,
    },
}
#[derive(Subcommand)]
enum Network {
    /// Establish another local network and enroll a new founder.
    Create(node::named::Create),
    /// Run a named local network in the foreground.
    Start {
        network: String,
        /// Run the local record Directory for channel discovery.
        #[arg(long)]
        records: bool,
        #[arg(long, hide = true)]
        console_stdin: bool,
    },
    /// Inspect a named local operator and its service pins.
    Status { network: String },
    /// Shut down one named local operator.
    Stop { network: String },
    /// Request an independent circuit admission decision.
    Permit {
        /// Reuse the saved operation ID after an uncertain outcome.
        #[arg(long)]
        operation: Option<trust_network::Id>,
        network: String,
        actor: trust_network::Id,
        service: trust_network::Id,
        #[arg(long)]
        deny: bool,
    },
    /// Prepare a private reader link and print only its public peer settings.
    Prepare(invitation::Prepare),
    /// Share public bootstrap data without credentials for any persona.
    Invite(invitation::Invite),
    /// Inspect an invitation or attach without enrolling.
    Join(invitation::Join),
    /// Ask the operator to withdraw an unused enrollment offer.
    Withdraw {
        network: String,
        offer: trust_network::Id,
    },
    /// Ask the local operator to enroll a persona with the network as recovery signer.
    Enroll {
        #[arg(long)]
        offer: Option<trust_network::Id>,
        /// Create a new persona for this offer. Retry with the same name.
        #[arg(long, requires = "offer", conflicts_with = "key")]
        fresh: bool,
        identity: String,
        #[arg(long)]
        network: String,
        #[arg(long, default_value = "initial")]
        key: String,
    },
    /// Install a trusted operator attachment.
    Attach { name: String, file: PathBuf },
    /// List installed network names.
    List,
    /// Print a signed application for operator enrollment.
    Register {
        identity: String,
        #[arg(long)]
        network: String,
        #[arg(long)]
        recovery: PathBuf,
        #[arg(long, default_value = "initial")]
        key: String,
    },
}
#[derive(Subcommand)]
enum Context {
    /// Inspect local preferences without opening provider connections.
    Show,
    /// Print selected portable preferences. Keep this output private.
    Export {
        #[arg(long, required = true, value_enum, value_delimiter = ',')]
        include: Vec<preferences::Include>,
    },
    /// Remember IDENTITY@NETWORK for subsequent commands.
    Use { name: String },
    /// List local identity and network pairs, including pending registrations.
    List,
}

// Signed envelopes must keep their protocol field order when redirected to a file.
enum Response {
    View(Value),
    Confined(Box<confined::Prepared>),
    Summary(Value, String),
    Signed(String),
}

impl Response {
    fn signed(envelope: &impl serde::Serialize) -> Result<Self> {
        Ok(Self::Signed(serde_json::to_string(envelope)?))
    }

    fn print(self, output: Output) -> Result<bool> {
        Ok(match self {
            Self::Confined(read) => {
                read.run(output)?;
                false
            }
            Self::Signed(bytes) => {
                println!("{bytes}");
                false
            }
            Self::Summary(value, summary) => {
                match output {
                    Output::Text => print!("{summary}"),
                    Output::Json => println!("{value}"),
                }
                false
            }
            Self::View(value) => {
                print_result(output, &value);
                value.get("incomplete") == Some(&Value::Bool(true))
            }
        })
    }
}

fn execute(home: &Home, ctx: Option<&crate::local::Pin>, command: Command) -> Result<Response> {
    let recovery = |verb: &str, args: Vec<std::ffi::OsString>| -> Result<Response> {
        use std::os::unix::process::CommandExt;
        Err(
            std::process::Command::new(std::env::current_exe()?.with_file_name("tn-agent"))
                .arg("--home")
                .arg(home.path(""))
                .arg(verb)
                .args(args)
                .exec(),
        )
        .context("starting trusted terminal")
    };
    let view = match command {
        Command::App { .. } | Command::Review { .. } => {
            unreachable!("offline review precedes opening a home")
        }
        Command::Recovery { args } => return recovery("recovery", args),
        Command::Recover { args } => return recovery("recover", args),
        Command::Federation(action) => federation::run(home, ctx, action),
        Command::Access(action) => private::access::run(home, ctx, action),
        Command::Vault(action) => private::passwords::vault(home, ctx, action),
        Command::Password(args) => private::passwords::password(home, ctx, args),
        Command::Community(action) => community::run(Session::open(home, ctx)?, action),
        Command::Publication(action) => publication::run(home, ctx, action),
        Command::Channel(action) => channel::run(home, ctx, action),
        Command::Private(action) => private::run(home, ctx, action),
        Command::Init {
            network,
            console_stdin,
            routed,
        } => return display::node(node::init(home, &network, console_stdin, routed)?),
        Command::Start {
            link_policy,
            archive,
            supplier,
            records,
            console_stdin,
            revision_limit,
        } => node::start(
            home,
            console_stdin,
            revision_limit,
            archive,
            supplier,
            records,
            link_policy.as_deref(),
        ),
        Command::Status => return display::node(node::status(home, false)?),
        Command::Stop => return display::node(node::status(home, true)?),
        Command::Collection(CollectionCommand::Create(args)) => {
            Session::open(home, ctx)?.define(args, true)
        }
        Command::Browse => anyhow::bail!("already browsing"),
        Command::Actions { address, schema } => {
            let schema = match schema {
                Some(s) => s,
                None => {
                    Session::open(home, ctx)?
                        .read(&address.expect("required by clap"), None)?
                        .record
                        .body
                        .schema
                }
            };
            Ok(actions::menu(&schema))
        }
        Command::Audit(args) => return actions::audit(home, ctx, args),
        Command::Agent(AgentCommand::Status) => {
            Ok(json!({"status":"unlocked","keys":home.agent().keys()?.len()}))
        }
        Command::Agent(AgentCommand::Lock) => {
            home.agent().lock()?;
            Ok(json!({"status":"locked"}))
        }
        Command::Service(action) => return preferences::service(home, ctx, action),
        Command::Program { network, action } => {
            ensure!(
                network.is_none()
                    || !matches!(
                        action,
                        Program::Remember { .. } | Program::Forget { .. } | Program::Default { .. }
                    ),
                "program favorites use --context"
            );
            let issuer = network
                .as_deref()
                .map(|name| home.issuer(name))
                .transpose()?;
            let agent = home.agent();
            let (app, change) = match action {
                Program::Remember { program } => {
                    return preferences::favorite(home, ctx, &program, false, None)
                        .map(Response::View);
                }
                Program::Forget { program } => {
                    return preferences::favorite(home, ctx, &program, true, None)
                        .map(Response::View);
                }
                Program::Default { program, schema } => {
                    return preferences::favorite(home, ctx, &program, false, Some(&schema))
                        .map(Response::View);
                }
                Program::List => return Ok(Response::View(json!(agent.applications_at(issuer)?))),
                Program::Show { program } => {
                    let app = agent
                        .applications_at(issuer)?
                        .into_iter()
                        .find(|a| a.name == program)
                        .context("unknown program")?;
                    return Ok(display::program(&app));
                }
                Program::Bind { program, persona } => (program, Change::Bind(persona)),
                Program::Unbind { program, persona } => (program, Change::Unbind(persona)),
                Program::Use {
                    program, persona, ..
                } => (program, persona.map_or(Change::Clear, Change::Use)),
            };
            Ok(json!(agent.manage_at(issuer, &app, change)?))
        }
        Command::Persona(action) | Command::Identity(action) => match action {
            Identity::Send {
                request,
                file,
                fingerprint,
            } => transfer::send(home, request, file, fingerprint),
            Identity::Accept { file, fingerprint } => transfer::accept(home, file, fingerprint),
            Identity::Review { package, apply } => transfer::review(home, ctx, package, apply),
            Identity::Receive { file, seconds } => private::receive(home, file, seconds),
            Identity::Cancel { transaction } => {
                home.agent()
                    .transfer(trust_network::agent::transfer::Operation::Cancel { transaction })?;
                Ok(json!({"cancelled":transaction.to_string()}))
            }
            Identity::Use { name, network } => Ok(json!(home.select(&name, network.as_deref())?)),
            Identity::Create { name } => {
                ensure!(
                    !home
                        .path("received")
                        .join(local::label(&name)?)
                        .try_exists()?,
                    "received persona already exists"
                );
                return Ok(display::key(
                    &name,
                    "initial",
                    home.agent().create(&name, "initial")?.credential(),
                ));
            }
            Identity::Import { name, file, key } => {
                return Ok(display::key(
                    &name,
                    &key,
                    home.agent().import(&name, &key, &file)?.credential(),
                ));
            }
            Identity::List => Ok(json!(home.identities()?)),
            Identity::Show { name, key } => {
                return Ok(display::key(
                    &name,
                    &key,
                    home.signer(&name, &key)?.credential(),
                ));
            }
        },
        Command::Network(action) => match action {
            Network::Create(args) => return node::named::create(home, args),
            Network::Start {
                network,
                console_stdin,
                records,
            } => node::named::start(home, &network, console_stdin, records),
            Network::Status { network } => {
                return display::node(node::named::status(home, &network, false)?);
            }
            Network::Stop { network } => {
                return display::node(node::named::status(home, &network, true)?);
            }
            Network::Permit {
                operation,
                network,
                actor,
                service,
                deny,
            } => {
                let net = home.authority(&network)?;
                let operation =
                    home.permission(net.issuer, operation, ("Permit", actor, service, !deny))?;
                let receipt =
                    trust_network::local_operator::permit(&net, operation, actor, service, !deny)
                        .with_context(|| {
                        format!("permission request failed, retry with --operation {operation}")
                    })?;
                Ok(json!({"operation":operation.to_string(),"allowed":!deny,"receipt":receipt}))
            }
            Network::Prepare(args) => invitation::prepare(home, args),
            Network::Invite(args) => invitation::invite(home, args),
            Network::Join(args) => invitation::join(home, args),
            Network::Withdraw { network, offer } => {
                return Response::signed(&trust_network::invitation::withdraw(
                    &home.authority(&network)?,
                    offer,
                )?);
            }
            Network::Enroll {
                offer,
                fresh,
                identity,
                network,
                key,
            } => {
                let authority = home.authority(&network)?;
                let signer = if fresh {
                    node::named::fresh(home, authority.issuer, offer, &identity)?
                } else {
                    home.signer(&identity, &key)?
                };
                eprintln!(
                    "Recovery signer for {network} is the operator {} key SHA-256 {}. It may approve a replacement credential.",
                    authority.issuer.id,
                    Address::of(&authority.issuer.key)
                );
                let mut summary = Summary::default();
                summary.field("Network", &network);
                summary.credential("Persona", signer.credential());
                summary.credential("Recovery", authority.issuer);
                let view = if let Some(id) = offer {
                    let receipt = trust_network::invitation::redeem(&authority, &signer, id)?;
                    summary.field("Receipt SHA-256", receipt.reference()?);
                    json!({"subject":signer.id().to_string(),"network":network,"receipt":receipt})
                } else {
                    trust_network::local_operator::enroll(&authority, &signer)?;
                    json!({"subject":signer.id().to_string(),"network":network,"recovery":authority.issuer})
                };
                return Ok(summary.finish(view));
            }
            Network::Attach { name, file } => {
                let authority = Authority::from_attachment(&fs::read(file)?)?;
                save(&home.network(&name)?, &authority, false)?;
                let mut summary = Summary::default();
                summary.field("Network", name);
                summary.credential("Network", authority.issuer);
                summary.field("Endpoint", authority.endpoint.locator()?);
                return Ok(summary.finish(json!(authority)));
            }
            Network::List => Ok(json!(names(&home.path("networks"))?)),
            Network::Register {
                identity,
                network,
                recovery,
                key,
            } => {
                let application = Registration {
                    network: home.authority(&network)?.issuer.id,
                    recovery: load(&recovery)?,
                };
                return Response::signed(&home.signer(&identity, &key)?.sign(application)?);
            }
        },
        Command::Context(action) => match action {
            Context::Show => return preferences::show(home, ctx),
            Context::Export { include } => {
                return Response::signed(&preferences::export(home, ctx, &include)?);
            }
            Context::Use { name } => {
                let (name, network) = name.split_once('@').context("expected IDENTITY@NETWORK")?;
                Ok(json!(home.select(name, Some(network))?))
            }
            Context::List => {
                let mut pairs = Vec::new();
                let nets = names(&home.path("networks"))?;
                for name in home.identities()? {
                    for net in &nets {
                        pairs.push(format!("{name}@{net}"));
                    }
                }
                Ok(json!(pairs))
            }
        },
        Command::Key(Key::Backup(args)) => backup::write(home, ctx, args),
        Command::Key(Key::Backups) => backup::list(home),
        Command::Key(Key::Check(args)) => backup::open(home, ctx, args, false),
        Command::Key(Key::Restore(args)) => backup::open(home, ctx, args, true),
        Command::Key(Key::Create { identity, name }) => {
            ensure!(name != "initial", "use identity create for an initial key");
            return Ok(display::key(
                &identity,
                &name,
                home.agent().create(&identity, &name)?.credential(),
            ));
        }
        Command::Key(Key::List { identity }) => {
            let name = match identity {
                Some(n) => n,
                None => home.context(ctx)?.0.identity,
            };
            let mut keys = Vec::new();
            let mut summary = Summary::default();
            for key in home
                .agent()
                .keys()?
                .into_iter()
                .filter(|k| k.identity == name)
            {
                summary.field("Key name", &key.name);
                summary.credential("Persona", key.credential);
                keys.push(json!({"key":key.name,"credential":key.credential}));
            }
            return Ok(summary.finish(json!(keys)));
        }
        Command::Key(Key::Rotate { identity, to }) => {
            let (pin, authority) = home.context(ctx)?;
            ensure!(
                identity.as_ref().is_none_or(|n| n == &pin.identity),
                "identity differs from context"
            );
            return Ok(display::key(
                &pin.identity,
                &to,
                home.rotate(&pin, &authority, &to)?,
            ));
        }
        Command::Ls {
            collection,
            limited,
            schema,
            after,
            limit,
            all,
        } => {
            let s = Session::open(home, ctx)?;
            s.list(
                Query {
                    collection: s.collection(&collection)?,
                    linked_to: None,
                    schema,
                    after,
                    limit,
                },
                all,
                limited,
            )
        }
        Command::Address { address, pin } => Session::open(home, ctx)?.address(&address, pin),
        Command::Bookmark { alias, address } => {
            Session::open(home, ctx)?.bookmark(&alias, &address)
        }
        Command::Links { address } => {
            let s = Session::open(home, ctx)?;
            Ok(json!(s.links(&s.read(&address, None)?)))
        }
        Command::Follow { address, rel } => {
            let s = Session::open(home, ctx)?;
            s.get(
                Get {
                    activity: false,
                    confined: false,
                    limited: false,
                    address: s.follow(&address, &rel)?,
                    schema: None,
                    export: None,
                    archive: None,
                },
                false,
            )
        }
        Command::Backlinks {
            address,
            sources,
            schema,
        } => {
            let s = Session::open(home, ctx)?;
            s.search_sources(
                sources
                    .iter()
                    .map(|name| s.collection(name))
                    .collect::<Result<Vec<_>>>()?,
                schema,
                Some(s.target_item(&address)?),
            )
        }
        Command::Get(args) if args.confined || args.limited => {
            return confined::prepare(home, ctx, args);
        }
        Command::Get(args) => Session::open(home, ctx)?.get(args, false),
        Command::Describe(Describe::Item { address }) => Session::open(home, ctx)?.get(
            Get {
                activity: false,
                confined: false,
                limited: false,
                address,
                schema: None,
                export: None,
                archive: None,
            },
            true,
        ),
        Command::Query(args) => Session::open(home, ctx)?.search(args, None),
        Command::Default { collection, schema } => {
            Session::open(home, ctx)?.set_default(&collection, &schema)
        }
        Command::Group { name, sources } => Session::open(home, ctx)?.set_group(&name, &sources),
        Command::Watch(args) => Session::open(home, ctx)?.watch(&args, &mut None),
        Command::SignSchema { file } => return Session::open(home, ctx)?.sign_schema(&file),
        Command::Define(args) => Session::open(home, ctx)?.define(args, false),
        Command::Put(args) if args.limited => Session::open(home, ctx)?.put_note(args),
        Command::Put(args) => Session::open(home, ctx)?.edit(
            &args.address,
            args.schema,
            args.expected,
            Some((args.file, args.stream)),
            args.links,
        ),
        Command::Remove {
            address,
            schema,
            expected,
        } => Session::open(home, ctx)?.edit(&address, schema, expected, None, vec![]),
        Command::Describe(Describe::Schema { name, source }) => {
            Session::open(home, ctx)?.schema(&name, source)
        }
        Command::Collections => Session::open(home, ctx)?.discover(),
        Command::Describe(Describe::Collection { name }) => {
            Session::open(home, ctx)?.describe(&name)
        }
        Command::Whoami => {
            let (pin, authority) = home.context(ctx)?;
            let current = authority.resolve(pin.subject)?;
            let (key, _) = home.recognized(&pin.identity, current.credential)?;
            let mut summary = Summary::default();
            summary.field("Context", pin.label());
            summary.field("Network ID", authority.issuer.id);
            summary.field("Key name", &key);
            summary.credential("Persona", current.credential);
            summary.field("Revision", current.credential_revision);
            return Ok(summary.finish(json!({"context":pin.label(),"network":authority.issuer.id.to_string(),
                "identity":current.credential.id.to_string(),"key":key,"revision":current.credential_revision})));
        }
    };
    view.map(Response::View)
}

fn main() -> Result<std::process::ExitCode> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(confined::WORKER)) {
        return confined::worker().map(|()| std::process::ExitCode::SUCCESS);
    }
    let cli = Cli::parse();
    if let Command::Review { args } = &cli.command {
        ensure!(
            cli.context.is_none(),
            "supply network and subject IDs directly"
        );
        activity_review::run(args)?;
        return Ok(std::process::ExitCode::SUCCESS);
    }
    if let Some(op) = activity::requested(&cli.command) {
        return Ok(activity::capture(op, |trace| run(cli, trace)));
    }
    run(cli, Default::default())
}

fn run(cli: Cli, trace: trust_network::activity::Trace) -> Result<std::process::ExitCode> {
    let mut home = Home::open(cli.home, trace)?;
    ensure!(
        matches!(cli.command, Command::Recover { .. })
            || !home.path("recovery-stage").try_exists()?,
        "recovery staged, inspect and complete installation first"
    );
    if let Command::App { args } = &cli.command {
        use std::os::unix::process::CommandExt;
        ensure!(
            cli.context.is_none(),
            "use --network and select a persona in the Application Host"
        );
        let host = std::env::current_exe()?.with_file_name("tn-app");
        return Err(std::process::Command::new(host)
            .env("TN_HOME", home.path(""))
            .arg("app")
            .args(args)
            .exec()
            .into());
    }
    confined::admit(&home, &cli.command)?;
    let observed = activity::requested(&cli.command);
    let pin = match cli.context.as_deref() {
        Some(label) => Some(home.pin(label)?),
        None if observed.is_some() => Some(home.current_pin()?),
        None => None,
    };
    if let Some(pin) = &pin {
        home.trace = home.trace.context(pin.issuer.id, pin.subject);
    }
    let ctx = pin.as_ref();
    if matches!(cli.command, Command::Browse) {
        return browser::run(&home, ctx, cli.output);
    }
    if let Command::Watch(mut args) = cli.command {
        let session = Session::open(&home, ctx)?;
        let mut pin = None;
        loop {
            let batch = session.watch(&args, &mut pin)?;
            if args.once || !batch["notices"].as_array().is_some_and(Vec::is_empty) {
                print_result(cli.output, &batch);
            }
            if args.once {
                return Ok(std::process::ExitCode::SUCCESS);
            }
            args.cursor = Some(batch["cursor"].as_str().expect("watch cursor").parse()?);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    let value = execute(&home, ctx, cli.command)?;
    if let Some(op) = observed
        && let Response::View(ref view) = value
    {
        activity::output(&home.trace, op, cli.output, view)?;
        return Ok(std::process::ExitCode::SUCCESS);
    }
    if value.print(cli.output)? {
        eprintln!("incomplete results");
        return Ok(std::process::ExitCode::from(2));
    }
    Ok(std::process::ExitCode::SUCCESS)
}
