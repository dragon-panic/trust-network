use super::*;
use anyhow::{Context, ensure};
use trust_internet::{
    crypto::{Credential, Signed, Wallet},
    identity::Binding,
    operators::{self, directory},
    store::atomic_write,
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
    /// Ask one household to renew a previously authorized permit.
    Renew {
        network: PathBuf,
        wallet: PathBuf,
        pass: PathBuf,
        provider: PathBuf,
    },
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
    /// Provision a network or IDS with its operator's local decisions.
    Enroll {
        home: PathBuf,
        role: String,
        setup: PathBuf,
    },
    /// Recognize only the supplied bindings from a trusted network.
    Recognize {
        home: PathBuf,
        authority: PathBuf,
        bindings: PathBuf,
    },
    /// Stop recognizing one imported subject.
    Withdraw {
        home: PathBuf,
        authority: PathBuf,
        subject: PathBuf,
    },
    /// Expose one operator over a local stream.
    Serve {
        home: PathBuf,
        role: String,
        endpoint: PathBuf,
    },
    /// Publish this operator's current endpoint to its IDS.
    Advertise { home: PathBuf, endpoint: PathBuf },
    /// Resolve a public participant through a selected network.
    Locate { network: PathBuf, subject: PathBuf },
    /// Prove possession of both credentials and rotate at the selected IDS.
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
                    &Lab::open(&network)?,
                    &load(&wallet)?,
                    load::<Credential>(&owner)?.id,
                )?;
                println!("{}", serde_json::to_string(&statement)?);
            }
            Self::Rebuild { home, role } => {
                let digest = match role.as_str() {
                    "payment" => {
                        let lab = Lab::open(&home)?;
                        trust_internet::payment::Payment::at(
                            &lab.providers,
                            &lab.wallet("payment")?,
                        )
                        .rebuild()?
                    }
                    "swarm" => trust_internet::swarm::custody::Custody::at(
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
                operators::relay(&Lab::open(&network)?, load(&service)?)?
            }
            Self::Renew {
                network,
                wallet,
                pass,
                provider,
            } => {
                let grant = trust_internet::swarm::delivery::renew(
                    &Lab::open(&network)?,
                    &load(&wallet)?,
                    load(&pass)?,
                    &load(&provider)?,
                )?;
                println!("{}", serde_json::to_string(&grant)?);
            }
            Self::Fund {
                home,
                account,
                credits,
            } => {
                let lab = Lab::open(&home)?;
                let wallet = lab.wallet("payment")?;
                let payment = trust_internet::payment::Payment::at(&lab.providers, &wallet);
                payment.admit(lab.attachment.role("clearer")?)?;
                payment.issue(load::<Credential>(&account)?.id, credits)?;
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
                println!("{}", listing.list(&Lab::open(&home)?, load(&publisher)?)?);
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
                    &Lab::open(&network)?,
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
            Self::Enroll { home, role, setup } => {
                let bindings = directory::enroll(&home, &role, load(&setup)?)?;
                println!("{}", serde_json::to_string(&bindings)?);
            }
            Self::Recognize {
                home,
                authority,
                bindings,
            } => {
                let lab = Lab::open(&home)?;
                let owner = lab.wallet("network")?;
                let peer = load(&authority)?;
                let records: Vec<Signed<Binding>> = load(&bindings)?;
                for binding in records {
                    lab.directory()?.recognize(&owner, peer, binding)?;
                }
            }
            Self::Withdraw {
                home,
                authority,
                subject,
            } => {
                let lab = Lab::open(&home)?;
                lab.directory()?.withdraw(
                    &lab.wallet("network")?,
                    load::<Credential>(&authority)?.id,
                    load::<Credential>(&subject)?.id,
                )?;
            }
            Self::Serve {
                home,
                role,
                endpoint,
            } => operators::serve(&home, &role, &endpoint)?,
            Self::Advertise { home, endpoint } => {
                let lab = Lab::open(&home)?;
                let result =
                    directory::advertise(&lab, &load(&home.join("wallet.json"))?, &endpoint)?;
                ensure!(
                    result.endpoint.as_ref() == Some(&endpoint),
                    "service route differs"
                );
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::Locate { network, subject } => {
                let record = Lab::open(&network)?.resolve(load::<Credential>(&subject)?.id)?;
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
                let result = directory::rotate(&Lab::open(&network)?, &old, &load(&next)?)?;
                println!("{}", serde_json::to_string(&result.credential)?);
            }
            Self::Introduce {
                network,
                wallet,
                service,
            } => {
                Lab::open(&network)?
                    .channel(&load(&wallet)?, load(&service)?)
                    .context("introduction refused")?;
            }
        }
        Ok(())
    }
}
