mod operator;
mod watchlist;
use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use std::{ffi::OsString, io, path::PathBuf};
use {
    crypto::Address,
    kerux::media::{
        self,
        catalog::{self, Catalog},
        indexed, membership, meter,
    },
    runtime::Network,
    store::load,
    transfer::Reader,
};

#[derive(Parser)]
#[command(about = "Publish, discover and stream signed Kerux video editions")]
struct Cli {
    #[command(subcommand)]
    command: Action,
}
#[derive(Args)]
struct Client {
    attachment: PathBuf,
    wallet: PathBuf,
    /// Command furnishing the selected service's duplex stream.
    #[arg(last=true,required=true,num_args=1..)]
    peer: Vec<OsString>,
}
impl Client {
    fn run<T>(&self, f: impl FnOnce(&Reader<'_>) -> Result<T>) -> Result<T> {
        let attachment = load(&self.attachment)?;
        let wallet = load(&self.wallet)?;
        f(&Reader {
            attachment: &attachment,
            wallet: &wallet,
            peer: &self.peer,
        })
    }
}
#[derive(Subcommand)]
enum Action {
    /// Save and reopen signed edition references at the local identity service.
    Watchlist {
        network: PathBuf,
        #[arg(long, default_value = "mira")]
        owner: String,
        #[command(subcommand)]
        action: watchlist::Action,
    },
    /// Serve one identity resource circuit on standard input and output.
    ServeIds { network: PathBuf },
    /// Manage one independent operator or use a public network attachment.
    Operator {
        #[command(subcommand)]
        action: operator::Operation,
    },
    /// Read local checkpoints and payment evidence without opening a circuit.
    ScreenStatus { session: PathBuf },
    /// Relay saved receipts and recover lost posting replies without requesting any blocks.
    ReconcileScreen {
        network: PathBuf,
        wallet: PathBuf,
        session: PathBuf,
        #[arg(last=true,num_args=1..)]
        clearing_peer: Vec<OsString>,
    },
    /// Play an indexed membership from paid households under one edition-wide cap.
    Screen {
        network: PathBuf,
        wallet: PathBuf,
        pass: PathBuf,
        edition: PathBuf,
        bootstrap: PathBuf,
        session: PathBuf,
        #[arg(long)]
        cap: u64,
        /// Accept another fee for this specific uncertain request. The first fee stays allocated.
        #[arg(long)]
        replace_order: Option<Address>,
        /// Optional clearing transport command, after --.
        #[arg(last=true,num_args=1..)]
        clearing_peer: Vec<OsString>,
        #[arg(long, default_value_t = 0)]
        start: usize,
        #[arg(long)]
        count: Option<usize>,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long, conflicts_with = "start")]
        resume: bool,
    },
    /// Report the membership posting and the custodian's signed delivery usage.
    Bill {
        network: PathBuf,
        wallet: PathBuf,
        pass: PathBuf,
    },
    /// Check redundancy and deposit the share before making a membership offer.
    Offer {
        network: PathBuf,
        staging: PathBuf,
        offer: PathBuf,
        #[arg(long, default_value = "mira")]
        publisher: String,
        #[arg(long)]
        credits: u64,
        /// Authorize the attached delegate to confirm existing paid members after rotation.
        #[arg(long)]
        delegate: bool,
        /// Repeat once per household with its offer, agreement and signed receipt.
        #[arg(long,num_args=3,required=true,value_names=["PROVIDER","AGREEMENT","RECEIPT"])]
        custody: Vec<PathBuf>,
    },
    /// Withdraw rotation authority at the delegate, key service and each household. Retry with the same outbox.
    RevokeDelegation {
        network: PathBuf,
        wallet: PathBuf,
        offer: PathBuf,
        outbox: PathBuf,
        /// Repeat the same three custody terms used to publish the offer.
        #[arg(long,num_args=3,required=true,value_names=["PROVIDER","AGREEMENT","RECEIPT"])]
        custody: Vec<PathBuf>,
    },
    /// Accept one membership under an explicit credit ceiling. Repeat to recover activation.
    Buy {
        network: PathBuf,
        wallet: PathBuf,
        offer: PathBuf,
        pass: PathBuf,
        #[arg(long)]
        max_credits: u64,
    },
    /// Recover the member's private indexed share from its designated key service.
    MemberShare {
        network: PathBuf,
        wallet: PathBuf,
        pass: PathBuf,
        share: PathBuf,
    },
    /// Prepare an indexed edition. Keep the staging directory private.
    Index {
        wallet: PathBuf,
        playlist: PathBuf,
        title: String,
        staging: PathBuf,
        edition: PathBuf,
    },
    /// Play a signed indexed edition from a local ciphertext store and private share.
    PlayIndexed {
        edition: PathBuf,
        share: PathBuf,
        blocks: PathBuf,
        session: PathBuf,
        attachment: PathBuf,
        wallet: PathBuf,
        #[arg(long, default_value = "mira")]
        publisher: String,
        #[arg(long, default_value_t = 0)]
        start: usize,
        #[arg(long)]
        count: Option<usize>,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long, conflicts_with = "start")]
        resume: bool,
    },
    /// The archive operator assigns retention capacity to an attached publisher.
    Capacity {
        #[arg(long, default_value = "archive")]
        archive: String,
        network: PathBuf,
        publisher: String,
        #[arg(long)]
        bytes: u64,
    },
    /// Publish a local AV1/Opus WebM VOD playlist and export the signed edition.
    Publish {
        #[arg(long, default_value = "mira")]
        publisher: String,
        network: PathBuf,
        playlist: PathBuf,
        title: String,
        edition: PathBuf,
    },
    /// Ask the second archive to retain the unchanged ciphertext on its own terms.
    Replicate {
        network: PathBuf,
        edition: PathBuf,
        #[arg(long, default_value = "mira")]
        publisher: String,
        #[arg(long, default_value = "archive-b")]
        archive: String,
    },
    /// Issue a named membership and a bounded metered archive allowance.
    Admit {
        #[arg(long, default_value = "archive")]
        archive: String,
        #[arg(long, default_value = "mira")]
        publisher: String,
        network: PathBuf,
        edition: PathBuf,
        member: String,
        #[arg(long, default_value_t = 10)]
        picodollars_per_byte: u32,
        #[arg(long)]
        bytes: u64,
        pass: PathBuf,
    },
    /// Withdraw this membership's key issuance or this pass's local delivery authority.
    Withdraw {
        network: PathBuf,
        pass: PathBuf,
        #[arg(value_enum)]
        authority: Authority,
        #[arg(long, default_value = "mira")]
        publisher: String,
    },
    /// Verify the signed membership terms and display the maximum delivery charge.
    Quote { attachment: PathBuf, pass: PathBuf },
    /// The catalog operator selects an edition for its catalog.
    List {
        #[arg(long, default_value = "mira")]
        publisher: String,
        network: PathBuf,
        catalog: String,
        edition: PathBuf,
    },
    /// Withdraw only this catalog's listing.
    Unlist {
        network: PathBuf,
        catalog: String,
        reference: Address,
    },
    /// Serve one authenticated connection for one catalog identity.
    ServeCatalog { network: PathBuf, catalog: String },
    /// Browse up to 32 listings, sorted by reference, with an optional exclusive cursor.
    Browse {
        catalog: String,
        #[arg(long)]
        after: Option<Address>,
        #[command(flatten)]
        client: Client,
    },
    /// Get a particular signed edition from the selected catalog.
    Open {
        #[arg(long, default_value = "mira")]
        publisher: String,
        catalog: String,
        reference: Address,
        edition: PathBuf,
        #[command(flatten)]
        client: Client,
    },
    /// Stream verified AV1/Opus WebM segments to stdout and keep signed delivery evidence.
    Play {
        /// Write to a new file. On resume, repair the interrupted final segment.
        #[arg(long)]
        output: Option<PathBuf>,
        /// Continue at the next complete segment. A pipe may repeat interrupted output.
        #[arg(long, conflicts_with = "start")]
        resume: bool,
        /// Retain or reuse this member's private decryption share for this edition.
        #[arg(long)]
        key_cache: Option<PathBuf>,
        /// Include archive decision times and event counts in playback statistics.
        #[arg(long)]
        measure: bool,
        edition: PathBuf,
        pass: PathBuf,
        receipts: PathBuf,
        #[arg(long, default_value_t = 0)]
        start: usize,
        #[arg(long)]
        count: Option<usize>,
        /// Accept a fresh delivery offer up to this total fee in picodollars.
        #[arg(long)]
        max_picodollars: Option<u64>,
        #[command(flatten)]
        client: Client,
    },
    /// Read both service balances and count locally acknowledged bytes without filing receipts.
    Status {
        pass: PathBuf,
        receipts: PathBuf,
        #[command(flatten)]
        client: Client,
    },
    /// Submit archive observations to clearing using the archive operator's wallet.
    FileDispatches {
        network: PathBuf,
        #[arg(long)]
        authorization: Option<Address>,
        #[arg(long, default_value = "archive")]
        archive: String,
        #[arg(last=true,required=true,num_args=1..)]
        peer: Vec<OsString>,
    },
    /// Recover the signed cumulative fee statement, replaying locally retained receipts.
    Reconcile {
        pass: PathBuf,
        receipts: PathBuf,
        #[command(flatten)]
        client: Client,
    },
}
#[derive(Clone, clap::ValueEnum)]
enum Authority {
    Key,
    Delivery,
}

fn custody_terms(custody: &[PathBuf]) -> Result<Vec<swarm::retention::Term>> {
    custody
        .as_chunks::<3>()
        .0
        .iter()
        .map(|paths| {
            Ok(swarm::retention::Term {
                offer: load(&paths[0])?,
                agreement: load(&paths[1])?,
                receipt: load(&paths[2])?,
            })
        })
        .collect::<Result<Vec<_>>>()
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Action::Watchlist {
            network,
            owner,
            action,
        } => action.run(&Network::open(&network)?, &owner)?,
        Action::ServeIds { network } => runtime::endpoint::serve_resources(
            &Network::open(&network)?,
            io::stdin().lock(),
            io::stdout().lock(),
        )?,
        Action::Operator { action } => action.run()?,
        Action::ScreenStatus { session } => println!("{}", indexed::status(&session)?),
        Action::ReconcileScreen {
            network,
            wallet,
            session,
            clearing_peer,
        } => {
            swarm::download::reconcile(
                &Network::open(&network)?,
                &load(&wallet)?,
                &session,
                &clearing_peer,
            )?;
            println!("{}", indexed::status(&session)?);
        }
        Action::Bill {
            network,
            wallet,
            pass,
        } => {
            let pass: membership::Pass = load(&pass)?;
            println!(
                "{}",
                serde_json::to_string(&pass.bill(&Network::open(&network)?, &load(&wallet)?)?)?
            );
        }
        Action::Screen {
            network,
            wallet,
            pass,
            edition,
            bootstrap,
            session,
            cap,
            replace_order,
            clearing_peer,
            start,
            count,
            output,
            resume,
        } => {
            use {
                crypto::{Signed, Wallet},
                payment::budget::Limit,
                swarm,
            };
            let lab = Network::open(&network)?;
            let viewer: Wallet = load(&wallet)?;
            let pass: membership::Pass = load(&pass)?;
            let edition: Signed<indexed::Edition> = load(&edition)?;
            let offer = &pass.purchase.offer;
            edition.verify(offer.issuer)?;
            edition.body.validate()?;
            anyhow::ensure!(
                edition.reference()? == offer.body.edition
                    && edition.body.root == offer.body.root
                    && edition.body.logical_bytes == offer.body.logical_bytes,
                "membership covers another edition"
            );
            let entry = swarm::offer(&bootstrap)?;
            let child = pass.issue(&lab, &viewer)?;
            let limit = Limit {
                payer: viewer.id(),
                purpose: offer.body.edition,
                cap,
            };
            let mut source = swarm::download::Download::for_screening(
                &lab,
                &viewer,
                &entry,
                &session,
                child.share.root,
                limit,
            )?;
            source.replace_order = replace_order;
            source.clearing_peer = clearing_peer;
            let screening = indexed::Screening {
                publisher: offer.issuer,
                member: viewer.id(),
                edition: &edition,
                child: &child,
                session: &session,
            };
            let playback = screening.play(
                &source,
                &media::Selection {
                    start,
                    count,
                    output,
                    resume,
                    ..Default::default()
                },
                io::stdout().lock(),
            )?;
            eprintln!(
                "{}",
                serde_json::json!({"playback":playback,"network":source.metrics})
            );
        }
        Action::Offer {
            network,
            staging,
            offer,
            publisher,
            credits,
            delegate,
            custody,
        } => {
            let lab = Network::open(&network)?;
            let terms = custody_terms(&custody)?;
            let released = membership::release(
                &lab,
                &lab.wallet(&publisher)?,
                &staging,
                &terms,
                credits,
                delegate
                    .then(|| lab.attachment.role("delegate"))
                    .transpose()?,
            )?;
            media::save(&offer, &released)?;
            println!("{}", released.reference()?);
        }
        Action::RevokeDelegation {
            network,
            wallet,
            offer,
            outbox,
            custody,
        } => {
            let report = membership::revoke_delegation(
                &Network::open(&network)?,
                &load(&wallet)?,
                load(&offer)?,
                &custody_terms(&custody)?,
                &outbox,
            )?;
            println!("{}", serde_json::to_string(&report)?);
            anyhow::ensure!(
                report.pending.is_empty(),
                "delegation withdrawal pending at {} service(s)",
                report.pending.len()
            );
        }
        Action::Buy {
            network,
            wallet,
            offer,
            pass,
            max_credits,
        } => {
            let lab = Network::open(&network)?;
            let viewer: crypto::Wallet = load(&wallet)?;
            let offer: crypto::Signed<membership::Offer> = load(&offer)?;
            if pass.try_exists()? {
                let prior: membership::Pass = load(&pass)?;
                prior.verify(&lab, viewer.id())?;
                anyhow::ensure!(
                    prior.purchase.offer.reference()? == offer.reference()?,
                    "membership output belongs to another offer"
                );
                println!("{}", prior.purchase.posting.reference()?);
                return Ok(());
            }
            let result = membership::buy(&lab, &viewer, offer, max_credits)?;
            media::save(&pass, &result)?;
            println!("{}", result.purchase.posting.reference()?);
        }
        Action::MemberShare {
            network,
            wallet,
            pass,
            share,
        } => {
            let pass: membership::Pass = load(&pass)?;
            media::save(
                &share,
                &pass.issue(&Network::open(&network)?, &load(&wallet)?)?,
            )?;
        }
        Action::Index {
            wallet,
            playlist,
            title,
            staging,
            edition,
        } => {
            let signed = indexed::publish(&load(&wallet)?, &playlist, &title, &staging, &edition)?;
            println!("{}", signed.reference()?);
        }
        Action::PlayIndexed {
            edition,
            share,
            blocks,
            session,
            attachment,
            wallet,
            publisher,
            start,
            count,
            output,
            resume,
        } => {
            let reader: crypto::Wallet = load(&wallet)?;
            let pins: runtime::Attachment = load(&attachment)?;
            let source = indexed::Local::new(&blocks, &session);
            let screening = indexed::Screening {
                publisher: pins.role(&publisher)?,
                member: reader.id(),
                edition: &load(&edition)?,
                child: &load(&share)?,
                session: &session,
            };
            let stats = screening.play(
                &source,
                &media::Selection {
                    start,
                    count,
                    output,
                    resume,
                    ..Default::default()
                },
                io::stdout().lock(),
            )?;
            eprintln!(
                "{}",
                serde_json::json!({"fetched_blocks":source.fetched.get(),"playback":stats})
            );
        }
        Action::Capacity {
            archive,
            network,
            publisher,
            bytes,
        } => {
            let lab = Network::open(&network)?;
            anyhow::ensure!(
                matches!(archive.as_str(), "archive" | "archive-b"),
                "unknown archive"
            );
            archive::Archive::at(&lab.providers, &lab.wallet(&archive)?)
                .provision(lab.attachment.role(&publisher)?.id, bytes)?;
        }
        Action::Publish {
            publisher,
            network,
            playlist,
            title,
            edition,
        } => {
            let film = media::publish(
                &Network::open(&network)?,
                &publisher,
                &title,
                &playlist,
                &edition,
            )?;

            println!("{}", film.reference()?);
        }
        Action::Replicate {
            network,
            edition,
            publisher,
            archive,
        } => {
            println!(
                "{}",
                serde_json::to_string(&media::replicate(
                    &Network::open(&network)?,
                    &publisher,
                    &edition,
                    &archive
                )?)?
            );
        }
        Action::Admit {
            archive,
            publisher,
            network,
            edition,
            member,
            picodollars_per_byte,
            bytes,
            pass,
        } => media::admit_offer(
            &Network::open(&network)?,
            &publisher,
            &load(&edition)?,
            &member,
            media::DeliveryOffer {
                archive: &archive,
                limit: bytes,
                rate: picodollars_per_byte,
            },
            &pass,
        )?,
        Action::Withdraw {
            network,
            pass,
            authority,
            publisher,
        } => println!(
            "{}",
            serde_json::to_string(&media::withdraw(
                &Network::open(&network)?,
                &publisher,
                &load(&pass)?,
                match authority {
                    Authority::Key => media::Authority::Key,
                    Authority::Delivery => media::Authority::Delivery,
                },
            )?)?
        ),
        Action::Quote { attachment, pass } => println!(
            "{}",
            serde_json::to_string_pretty(&meter::quote(&load(&attachment)?, &load(&pass)?)?)?
        ),
        Action::List {
            publisher,
            network,
            catalog,
            edition,
        } => println!(
            "{}",
            Catalog::list(
                &Network::open(&network)?,
                &catalog,
                &publisher,
                load(&edition)?
            )?
        ),
        Action::Unlist {
            network,
            catalog,
            reference,
        } => Catalog::withdraw(&Network::open(&network)?, &catalog, reference)?,
        Action::ServeCatalog { network, catalog } => catalog::serve(
            &Network::open(&network)?,
            &catalog,
            io::stdin().lock(),
            io::stdout().lock(),
        )?,
        Action::Browse {
            catalog,
            after,
            client,
        } => client.run(|r| {
            for row in catalog::browse(r, &catalog, after)? {
                println!(
                    "{}\t{}\t{}\t{}",
                    row.reference, row.duration_us, row.segments, row.title
                );
            }
            Ok(())
        })?,
        Action::Open {
            publisher,
            catalog,
            reference,
            edition,
            client,
        } => client
            .run(|r| media::save(&edition, &catalog::get(r, &catalog, &publisher, reference)?))?,
        Action::Play {
            output,
            resume,
            key_cache,
            measure,
            edition,
            pass,
            receipts,
            start,
            count,
            max_picodollars,
            client,
        } => client.run(|r| {
            let stats = media::play_selection(
                r,
                &load(&edition)?,
                &load(&pass)?,
                &receipts,
                media::Selection {
                    output,
                    resume,
                    key_cache,
                    measure,
                    start,
                    count,
                    max_picodollars,
                },
                io::stdout().lock(),
            )?;
            eprintln!("{}", serde_json::to_string(&stats)?);
            Ok(())
        })?,
        Action::Status {
            pass,
            receipts,
            client,
        } => client.run(|r| {
            println!(
                "{}",
                serde_json::to_string(&meter::recovery_report(r, &load(&pass)?, &receipts)?)?
            );
            Ok(())
        })?,
        Action::FileDispatches {
            network,
            authorization,
            archive,
            peer,
        } => {
            let lab = Network::open(&network)?;
            println!(
                "{}",
                serde_json::to_string(&meter::file_dispatches(
                    &lab,
                    &lab.wallet(&archive)?,
                    authorization,
                    &peer
                )?)?
            );
        }
        Action::Reconcile {
            pass,
            receipts,
            client,
        } => client.run(|r| {
            println!(
                "{}",
                serde_json::to_string(&meter::reconcile(r, &load(&pass)?, &receipts)?)?
            );
            Ok(())
        })?,
    }
    Ok(())
}
