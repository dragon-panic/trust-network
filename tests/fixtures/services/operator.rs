use super::*;
use anyhow::Context;
use {
    ::directory::{Recognition, Registration},
    crypto::{Credential, Signed, Wallet},
    store::atomic_write,
    trust_tests::operators::{self, directory},
};

#[derive(Subcommand)]
pub enum Operation {
    /// Read a signed participant statement as its owner or the designated auditor.
    Account {
        network: PathBuf,
        wallet: PathBuf,
        owner: PathBuf,
    },
    /// Reconstruct a local projection from the authoritative stream and compare it.
    Rebuild { home: PathBuf, role: String },
    /// Relay opaque framed messages from standard input to one resolved service.
    Relay { network: PathBuf, service: PathBuf },
    /// Provision the local custodian with a clearer and an opening credit issue.
    Fund {
        home: PathBuf,
        account: PathBuf,
        credits: u64,
    },
    /// List one indexed edition and the publisher's corresponding signed offer.
    List {
        home: PathBuf,
        publisher: PathBuf,
        edition: PathBuf,
        offer: PathBuf,
    },
    /// Fetch and verify the signed edition and offer by their original edition reference.
    Open {
        network: PathBuf,
        wallet: PathBuf,
        catalog: PathBuf,
        reference: Address,
        edition: PathBuf,
        offer: PathBuf,
    },
    /// Generate a participant wallet in its own directory and print its public credential.
    Create { home: PathBuf },
    /// Sign an application naming a network and the agreed recovery authority.
    Register {
        wallet: PathBuf,
        network: PathBuf,
        recovery: PathBuf,
    },
    /// Provision the network with signed applications and circuit permissions.
    Enroll { home: PathBuf, setup: PathBuf },
    /// Assign a named private collection to its first host.
    Assign {
        home: PathBuf,
        subject: PathBuf,
        name: String,
        locator: PathBuf,
    },
    /// Control disclosure of one named collection's locator to a reader.
    PermitLookup {
        #[arg(long)]
        operation: crypto::Id,
        home: PathBuf,
        subject: PathBuf,
        name: String,
        reader: PathBuf,
        #[arg(long)]
        withdraw: bool,
    },
    /// Back up a named collection. Supplying a destination freezes further edits.
    ExportCollection {
        network: PathBuf,
        wallet: PathBuf,
        name: String,
        output: PathBuf,
        #[arg(long)]
        destination: Option<PathBuf>,
    },
    /// Verify and stage a private package at an IDS. Print its signed import evidence.
    ImportCollection { home: PathBuf, package: PathBuf },
    /// Switch one assignment after checking the two provider signatures.
    Switch { home: PathBuf, handoff: PathBuf },
    /// Export the network's current local recognition of one signing key.
    ExportKey { home: PathBuf, subject: PathBuf },
    /// Ask for a fresh key without contacting the subject's storage provider.
    Resolve { network: PathBuf, subject: PathBuf },
    /// Recognize only the supplied bindings from a trusted network.
    Recognize {
        home: PathBuf,
        authority: PathBuf,
        bindings: PathBuf,
    },
    /// Stop recognizing one imported key or collection assignment.
    Withdraw {
        home: PathBuf,
        authority: PathBuf,
        subject: PathBuf,
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        collection: Option<PathBuf>,
    },
    /// Expose one operator over a local stream.
    Serve {
        home: PathBuf,
        role: String,
        endpoint: PathBuf,
    },
    /// Register a profile at a pinned IRS or withdraw it with --withdraw.
    Advertise {
        home: PathBuf,
        network: String,
        profile: String,
        #[arg(required_unless_present = "withdraw")]
        endpoint: Option<PathBuf>,
        #[arg(long, conflicts_with = "endpoint")]
        withdraw: bool,
    },
    /// Resolve a public participant through a selected network.
    Locate {
        network: PathBuf,
        subject: PathBuf,
        profile: String,
    },
    /// Prove possession of both credentials and rotate at the selected IRS.
    Rotate {
        network: PathBuf,
        wallet: PathBuf,
        next: PathBuf,
    },
    /// Test an authenticated introduction to a service.
    Introduce {
        network: PathBuf,
        wallet: PathBuf,
        service: PathBuf,
        profile: String,
    },
}
impl Operation {
    pub fn run(self) -> Result<()> {
        match self {
            Self::Account {
                network,
                wallet,
                owner,
            } => {
                let statement = operators::account(
                    &Network::open(&network)?,
                    &load(&wallet)?,
                    load::<Credential>(&owner)?.id,
                )?;
                println!("{}", serde_json::to_string(&statement)?);
            }
            Self::Rebuild { home, role } => {
                let digest = match role.as_str() {
                    "payment" => {
                        let lab = Network::open(&home)?;
                        payment::Payment::at(&lab.providers, &lab.wallet("payment")?).rebuild()?
                    }
                    "swarm" => swarm::custody::Custody::at(
                        &home,
                        &load(&home.join("wallet.json"))?,
                        &load(&home.join("offer.json"))?,
                    )?
                    .rebuild()?,
                    _ => anyhow::bail!("expected payment or swarm"),
                };
                println!("{digest}");
            }
            Self::Relay { network, service } => {
                operators::relay(&Network::open(&network)?, load(&service)?)?
            }
            Self::Fund {
                home,
                account,
                credits,
            } => {
                let lab = Network::open(&home)?;
                let wallet = lab.wallet("payment")?;
                let payment = payment::Payment::at(&lab.providers, &wallet);
                payment.admit(lab.attachment.role("clearer")?)?;
                payment.issue_opening(load::<Credential>(&account)?.id, credits)?;
            }
            Self::List {
                home,
                publisher,
                edition,
                offer,
            } => {
                let listing = operators::catalog::Listing {
                    edition: load(&edition)?,
                    offer: load(&offer)?,
                };
                println!(
                    "{}",
                    listing.list(&Network::open(&home)?, load(&publisher)?)?
                );
            }
            Self::Open {
                network,
                wallet,
                catalog,
                reference,
                edition,
                offer,
            } => {
                let listing = operators::catalog::Listing::open(
                    &Network::open(&network)?,
                    &load(&wallet)?,
                    load(&catalog)?,
                    reference,
                )?;
                media::save(&edition, &listing.edition)?;
                media::save(&offer, &listing.offer)?;
                println!("{reference}");
            }
            Self::Create { home } => {
                std::fs::create_dir_all(&home)?;
                let wallet = Wallet::new()?;
                atomic_write(&home.join("wallet.json"), &serde_json::to_vec(&wallet)?)?;
                println!("{}", serde_json::to_string(&wallet.credential())?);
            }
            Self::Register {
                wallet,
                network,
                recovery,
            } => {
                let wallet: Wallet = load(&wallet)?;
                let request = wallet.sign(Registration {
                    network: load::<Credential>(&network)?.id,
                    recovery: load(&recovery)?,
                })?;
                println!("{}", serde_json::to_string(&request)?);
            }
            Self::Resolve { network, subject } => {
                let answer = Network::open(&network)?.resolve(load::<Credential>(&subject)?.id)?;
                println!("{}", serde_json::to_string(&answer)?);
            }
            Self::Assign {
                home,
                subject,
                name,
                locator,
            } => {
                let lab = Network::open(&home)?;
                let subject = load::<Credential>(&subject)?.id;
                let collection = protocol::resources::Collection::named(subject, &name);
                let record = lab.directory()?.assign(
                    &lab.wallet("network")?,
                    subject,
                    collection.collection,
                    0,
                    load(&locator)?,
                )?;
                println!("{}", serde_json::to_string(&record)?);
            }
            Self::PermitLookup {
                operation,
                home,
                subject,
                name,
                reader,
                withdraw,
            } => {
                let lab = Network::open(&home)?;
                let list =
                    protocol::resources::Collection::named(load::<Credential>(&subject)?.id, &name);
                let decision = lab.directory()?.permit_lookup(
                    &lab.wallet("network")?,
                    operation,
                    list,
                    load::<Credential>(&reader)?.id,
                    !withdraw,
                )?;
                println!("{}", serde_json::to_string(&decision)?);
            }
            Self::ExportCollection {
                network,
                wallet,
                name,
                output,
                destination,
            } => {
                let actor: Wallet = load(&wallet)?;
                let list = protocol::resources::Collection::named(actor.id(), &name);
                let lab = Network::open(&network)?;
                let mut route = lab.authority()?.open_collection(&actor, list)?;
                let source = route
                    .resolution()
                    .body
                    .assignment
                    .clone()
                    .context("missing assignment")?;
                let package = route.client().export(
                    list,
                    &source,
                    destination.as_deref().map(load).transpose()?,
                )?;
                store::install_or_compare(&output, &serde_json::to_vec(&package)?)?;
                if name == media::watchlist::COLLECTION {
                    for reference in media::watchlist::external_editions(&package)? {
                        eprintln!(
                            "Edition {reference} requires a separate archive and playback agreement"
                        );
                    }
                }
                println!("{}", package.checkpoint.reference()?);
            }
            Self::ImportCollection { home, package } => {
                let evidence = directory::import(&Network::open(&home)?, load(&package)?)?;
                println!("{}", serde_json::to_string(&evidence)?);
            }
            Self::Switch { home, handoff } => {
                let lab = Network::open(&home)?;
                let record = lab
                    .directory()?
                    .switch(&lab.wallet("network")?, load(&handoff)?)?;
                println!("{}", serde_json::to_string(&record)?);
            }
            Self::ExportKey { home, subject } => {
                let lab = Network::open(&home)?;
                let record = lab
                    .directory()?
                    .local_record(load::<Credential>(&subject)?.id, None)?;
                println!("{}", serde_json::to_string(&record)?);
            }
            Self::Enroll { home, setup } => {
                let bindings = directory::enroll(&home, load(&setup)?)?;
                println!("{}", serde_json::to_string(&bindings)?);
            }
            Self::Recognize {
                home,
                authority,
                bindings,
            } => {
                let lab = Network::open(&home)?;
                let owner = lab.wallet("network")?;
                let peer = load(&authority)?;
                let records: Vec<Signed<Recognition>> = load(&bindings)?;
                for binding in records {
                    lab.directory()?.recognize(&owner, peer, binding)?;
                }
            }
            Self::Withdraw {
                home,
                authority,
                subject,
                revision,
                collection,
            } => {
                let lab = Network::open(&home)?;
                lab.directory()?.withdraw(
                    &lab.wallet("network")?,
                    load::<Credential>(&authority)?,
                    load::<Credential>(&subject)?.id,
                    collection.as_deref().map(load).transpose()?,
                    revision,
                )?;
            }
            Self::Serve {
                home,
                role,
                endpoint,
            } => operators::serve(&home, &role, &endpoint)?,
            Self::Advertise {
                home,
                network,
                profile,
                endpoint,
                ..
            } => {
                let lab = Network::open(&home)?;
                let authority = lab
                    .access
                    .as_ref()
                    .and_then(|a| a.networks.get(&network))
                    .context("unknown network pin")?;
                let owner: Wallet = load(&home.join("wallet.json"))?;
                if let Some(endpoint) = endpoint {
                    let result = directory::advertise(authority, &owner, &profile, &endpoint)?;
                    println!("{}", serde_json::to_string(&result)?);
                } else {
                    let record = authority.service_change(&owner, &profile, vec![])?;
                    println!("{}", authority.register_service(&record)?);
                }
            }
            Self::Locate {
                network,
                subject,
                profile,
            } => {
                let record = Network::open(&network)?
                    .authority()?
                    .locate(load::<Credential>(&subject)?.id, &profile)?;
                println!("{}", serde_json::to_string(&record)?);
            }
            Self::Rotate {
                network,
                wallet,
                next,
            } => {
                let old: Wallet = load(&wallet)?;
                if !next.try_exists()? {
                    let candidate = Wallet::for_id(old.id())?;
                    atomic_write(&next, &serde_json::to_vec(&candidate)?)?;
                }
                let result = directory::rotate(&Network::open(&network)?, &old, &load(&next)?)?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::Introduce {
                profile,
                network,
                wallet,
                service,
            } => {
                Network::open(&network)?
                    .channel(&load::<crypto::Wallet>(&wallet)?, load(&service)?, &profile)
                    .context("introduction refused")?;
            }
        }
        Ok(())
    }
}
