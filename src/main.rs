mod cas_cli;
mod swarm_cli;
use anyhow::Result;
use clap::{Parser, Subcommand};
use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};
use trust_internet::{
    clearing::ReceiptBundle,
    crypto::Wallet,
    lab::{Attachment, Lab},
    reader::{Reader, load},
    sharing::{Ticket, publish, serve_with_telemetry, status},
};

#[derive(Parser)]
#[command(
    name = "trust-share",
    about = "Share a file through a local Trust Internet network"
)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Operate a participant and contract for partial custody.
    #[command(subcommand)]
    Swarm(swarm_cli::Command),
    /// Pack, compose, and verify Kerux v1 indexed CAS files.
    #[command(subcommand)]
    Cas(cas_cli::Command),
    /// Create a private network, its attachment and its local wallets.
    Init {
        network: PathBuf,
        #[arg(long)]
        calculator_only: bool,
    },
    /// Ask the calculator over an authorized query circuit.
    Calc {
        network: PathBuf,
        #[arg(allow_hyphen_values = true)]
        left: i64,
        #[arg(allow_hyphen_values = true)]
        right: i64,
    },
    /// Publish a file and save its private ticket at a stable path.
    Share {
        network: PathBuf,
        file: PathBuf,
        ticket: PathBuf,
        #[arg(long, default_value = "reader")]
        to: String,
    },
    /// Pick up a file using a wallet from the local workshop installation.
    Fetch {
        network: PathBuf,
        ticket: PathBuf,
        output: PathBuf,
        #[arg(long = "as", default_value = "reader")]
        actor: String,
        #[arg(long)]
        receipt: Option<PathBuf>,
    },
    /// Pick up using your own wallet and a command providing the peer's byte stream.
    Receive {
        attachment: PathBuf,
        wallet: PathBuf,
        ticket: PathBuf,
        output: PathBuf,
        #[arg(long)]
        receipt: Option<PathBuf>,
        /// Trusted local archive endpoint and its separate signed retention agreement.
        #[arg(long)]
        archive_route: Option<PathBuf>,
        #[arg(last=true,required=true,num_args=1..)]
        peer: Vec<OsString>,
    },
    /// Entrust the ticket's share to a key desk and issue its reader a portable membership.
    MemberPass {
        network: PathBuf,
        ticket: PathBuf,
        release: PathBuf,
        membership: PathBuf,
    },
    /// Collect a covered release from a catalog using a presented membership and a fresh key request.
    MemberRead {
        attachment: PathBuf,
        wallet: PathBuf,
        release: PathBuf,
        membership: PathBuf,
        output: PathBuf,
        #[arg(last=true,required=true,num_args=1..)]
        peer: Vec<OsString>,
    },
    /// Export the signed ciphertext inventory using an existing retrieval grant.
    ArchiveExport {
        network: PathBuf,
        ticket: PathBuf,
        output: PathBuf,
        #[arg(long = "as", default_value = "reader")]
        actor: String,
    },
    /// Measure and verify a file-only pickup at a pinned archive.
    ArchiveRead {
        attachment: PathBuf,
        wallet: PathBuf,
        ticket: PathBuf,
        route: PathBuf,
        output: PathBuf,
        #[arg(long)]
        fresh: bool,
    },
    /// Serve one authenticated reader circuit on stdin/stdout.
    Serve {
        network: PathBuf,
        /// Share archive event counts and decision times on this experimental endpoint.
        #[arg(long)]
        measure_archive: bool,
    },
    /// Sample one retained block under the publisher's separate audit allowance.
    Audit { network: PathBuf, ticket: PathBuf },
    /// Rebuild the operator's account, job and traffic views.
    Status { network: PathBuf },
    /// Verify a retained receipt against a separately trusted public attachment.
    Verify {
        attachment: PathBuf,
        receipt: PathBuf,
    },
}

fn fetch(
    reader: Reader<'_>,
    ticket: &Path,
    output: &Path,
    receipt: Option<PathBuf>,
    route: Option<PathBuf>,
) -> Result<()> {
    let ticket: Ticket = load(ticket)?;
    let path = receipt.unwrap_or_else(|| {
        let mut name = output.as_os_str().to_owned();
        name.push(".receipt.json");
        PathBuf::from(name)
    });
    let replica = route.as_deref().map(load).transpose()?;
    let bundle = reader.collect_at(&ticket, output, &path, replica.as_ref())?;
    println!(
        "Wrote {} bytes to {}. Posted {} credits. Receipt at {}.",
        bundle.evidence.completion.body.output.bytes,
        output.display(),
        bundle.execution.body.paid,
        path.display()
    );
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Action::Swarm(command) => command.run()?,
        Action::Cas(command) => command.run()?,
        Action::Init {
            network,
            calculator_only,
        } => {
            let lab = Lab::initialize(&network, !calculator_only)?;
            println!(
                "Network {} at {}",
                lab.attachment.role("network")?.id,
                network.display()
            );
        }
        Action::Calc {
            network,
            left,
            right,
        } => {
            let lab = Lab::open(&network)?;
            println!("{}", lab.add(&lab.wallet("mira")?, left, right)?);
        }
        Action::Share {
            network,
            file,
            ticket,
            to,
        } => {
            let lab = Lab::open(&network)?;
            let issued = publish(&lab, &file, &ticket, &to)?;
            println!(
                "Shared {} with {}. Reserved {} credits. Private ticket at {}.",
                file.display(),
                to,
                issued.reservation.body.limit,
                ticket.display()
            );
        }
        Action::Fetch {
            network,
            ticket,
            output,
            actor,
            receipt,
        } => {
            let lab = Lab::open(&network)?;
            let wallet = lab.wallet(&actor)?;
            let command = [
                std::env::current_exe()?.into_os_string(),
                OsString::from("serve"),
                network.into_os_string(),
            ];
            fetch(
                Reader {
                    attachment: &lab.attachment,
                    wallet: &wallet,
                    peer: &command,
                },
                &ticket,
                &output,
                receipt,
                None,
            )?;
        }
        Action::Receive {
            attachment,
            wallet,
            ticket,
            output,
            receipt,
            peer,
            archive_route,
        } => {
            let attachment: Attachment = load(&attachment)?;
            let wallet: Wallet = load(&wallet)?;
            fetch(
                Reader {
                    attachment: &attachment,
                    wallet: &wallet,
                    peer: &peer,
                },
                &ticket,
                &output,
                receipt,
                archive_route,
            )?;
        }
        Action::MemberPass {
            network,
            ticket,
            release,
            membership,
        } => {
            trust_internet::screening::access::publish_pass(
                &Lab::open(&network)?,
                &load(&ticket)?,
                &release,
                &membership,
            )?;
        }
        Action::MemberRead {
            attachment,
            wallet,
            release,
            membership,
            output,
            peer,
        } => {
            anyhow::ensure!(!output.try_exists()?, "member output already exists");
            let attachment = load(&attachment)?;
            let wallet = load(&wallet)?;
            let reader = Reader {
                attachment: &attachment,
                wallet: &wallet,
                peer: &peer,
            };
            let bytes = trust_internet::screening::access::collect(
                &reader,
                &load(&release)?,
                &load(&membership)?,
            )?;
            trust_internet::store::atomic_write(&output, &bytes)?;
        }
        Action::ArchiveExport {
            network,
            ticket,
            output,
            actor,
        } => {
            let lab = Lab::open(&network)?;
            trust_internet::replica::export(&lab, &load(&ticket)?, &lab.wallet(&actor)?, &output)?;
        }
        Action::ArchiveRead {
            attachment,
            wallet,
            ticket,
            route,
            output,
            fresh,
        } => {
            let ticket: Ticket = load(&ticket)?;
            ticket.verify(&load(&attachment)?)?;
            let replica: trust_internet::replica::Replica = load(&route)?;
            let (bytes, stats) = replica.measure(&load(&wallet)?, &ticket, fresh)?;
            trust_internet::store::atomic_write(&output, &bytes)?;
            println!("{}", serde_json::to_string(&stats)?);
        }
        Action::Serve {
            network,
            measure_archive,
        } => serve_with_telemetry(
            &Lab::open(&network)?,
            io::stdin().lock(),
            io::stdout().lock(),
            measure_archive,
        )?,
        Action::Audit { network, ticket } => {
            let evidence = trust_internet::sharing::audit(&Lab::open(&network)?, &load(&ticket)?)?;
            println!("{}", serde_json::to_string_pretty(&evidence)?);
        }
        Action::Status { network } => println!(
            "{}",
            serde_json::to_string_pretty(&status(&Lab::open(&network)?)?)?
        ),
        Action::Verify {
            attachment,
            receipt,
        } => {
            let pins: Attachment = load(&attachment)?;
            let bundle: ReceiptBundle = load(&receipt)?;
            bundle.verify(pins.parties()?)?;
            println!(
                "Verified order {}. Posted {} credits and released {}.",
                bundle.execution.body.order.reference,
                bundle.execution.body.paid,
                bundle.execution.body.released
            );
        }
    }
    Ok(())
}
