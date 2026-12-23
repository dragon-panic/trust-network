use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use std::{fs, path::PathBuf};
use {
    cas::Blocks,
    circuit::Pattern,
    crypto::{Address, Credential, Id, Signed, Wallet},
    service_host::Network,
    store::atomic_write,
    store::load,
    swarm::{
        self, Stored,
        custody::{Agreement, Custody},
        service::{self, Request},
    },
    types::now,
};

use crypto::Signer;
use trust_network::agent::{Agent, AgentSigner};

enum Payer {
    Agent(AgentSigner),
    Fixture(Wallet),
}
impl Signer for Payer {
    fn credential(&self) -> Credential {
        match self {
            Self::Agent(a) => a.credential(),
            Self::Fixture(w) => w.credential(),
        }
    }
    fn sign<T: crypto::Statement>(&self, body: T) -> Result<Signed<T>> {
        match self {
            Self::Agent(a) => a.sign(body),
            Self::Fixture(w) => w.sign(body),
        }
    }
}
fn payer(path: &std::path::Path) -> Result<Payer> {
    if let Some(persona) = path.to_str().and_then(|v| v.strip_prefix("agent:")) {
        let socket = std::env::var_os("TN_AGENT_SOCKET")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("TN_HOME").map(|p| PathBuf::from(p).join("agent.sock")))
            .context("agent payer requires TN_HOME or TN_AGENT_SOCKET")?;
        let (identity, key) = persona.split_once(':').unwrap_or((persona, "initial"));
        return Ok(Payer::Agent(Agent::new(socket).select(identity, key)?));
    }
    Ok(Payer::Fixture(load(path)?))
}

#[derive(clap::Args)]
pub struct AuditTerm {
    offer: PathBuf,
    agreement: PathBuf,
    receipt: PathBuf,
}
impl AuditTerm {
    fn load(&self) -> Result<swarm::retention::Term> {
        Ok(swarm::retention::Term {
            offer: swarm::offer(&self.offer)?,
            agreement: load(&self.agreement)?,
            receipt: load(&self.receipt)?,
        })
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// Admit a role or an enrolled participant wallet to the lab custodian and clearer.
    AdmitPayer { network: PathBuf, principal: String },
    /// Issue lab credits from the local custodian console to a named reader.
    Issue {
        network: PathBuf,
        role: String,
        credits: u64,
        /// Keep this UUID for retries. Supply a fresh UUID to credit again.
        operation: Id,
    },
    /// Inspect unacknowledged deliveries and optionally set the per-viewer byte ceiling.
    Exposure {
        node: PathBuf,
        #[arg(long)]
        bytes: Option<u64>,
    },
    /// Discover, purchase and open verified blocks. Write plaintext to stdout.
    Read {
        network: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        suppliers: PathBuf,
        share: PathBuf,
        session: PathBuf,
        #[arg(long)]
        cap: u64,
        #[arg(long, default_value_t = 0)]
        start: u64,
        #[arg(long)]
        length: Option<u64>,
    },
    /// Inspect allocated fees, uncertain dispatches and signed postings after a restart.
    Spending { session: PathBuf },
    /// Export signed verification chains without ciphertext or playback keys.
    Evidence { session: PathBuf },
    /// Release an expired unacknowledged block reservation as its payer.
    RefundDelivery {
        network: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        session: PathBuf,
        address: Address,
        #[arg(long)]
        request: Option<Address>,
    },
    /// Sample one retained ciphertext block as the named lab observer. Periods start at zero.
    AuditRetention {
        network: PathBuf,
        #[command(flatten)]
        term: AuditTerm,
        period: u64,
        finding: PathBuf,
    },
    /// After period close, post the installment or place it on hold using the observer's finding.
    SettleRetention {
        network: PathBuf,
        #[command(flatten)]
        term: AuditTerm,
        finding: PathBuf,
        disposition: PathBuf,
    },
    /// Record the lab arbiter's decision on a held installment.
    ResolveRetention {
        network: PathBuf,
        hold: PathBuf,
        #[arg(value_enum)]
        ruling: RulingChoice,
        disposition: PathBuf,
    },
    /// Return an unused installment to its payer after the claim window closes.
    RefundExpired {
        network: PathBuf,
        offer: PathBuf,
        agreement: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        period: u64,
    },
    /// Inspect a role or a household offer's payout account on the local lab operator console.
    Balance { network: PathBuf, account: String },
    /// Create an independent operator wallet and a signed capacity and pricing offer.
    Init {
        node: PathBuf,
        #[arg(long)]
        capacity: u64,
        #[arg(long)]
        period_seconds: u64,
        #[arg(long)]
        installment: u64,
        #[arg(long)]
        credits_per_kib: u64,
        #[arg(long)]
        payout: Option<PathBuf>,
    },
    /// Enroll a public provider offer in the existing network and permit named callers.
    Enroll {
        network: PathBuf,
        offer: PathBuf,
        #[arg(required = true)]
        callers: Vec<String>,
    },
    /// Serve this participant's wallet, journal and custody directory on stdio.
    Serve { network: PathBuf, node: PathBuf },
    /// Prepare exact signed custody terms. The list is one hexadecimal address per line.
    Agree {
        offer: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        blocks: PathBuf,
        list: PathBuf,
        #[arg(long, default_value_t = 1)]
        periods: u64,
        agreement: PathBuf,
    },
    /// Retry the signed agreement, transfer its inventory, and save a verified receipt.
    Place {
        network: PathBuf,
        offer: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        agreement: PathBuf,
        blocks: PathBuf,
        receipt: PathBuf,
    },
    /// Ask a specific provider which hashes are available now.
    Have {
        network: PathBuf,
        offer: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        #[arg(required = true)]
        addresses: Vec<Address>,
    },
    /// Relinquish an exact custody agreement as its publisher.
    End {
        network: PathBuf,
        offer: PathBuf,
        /// agent:PERSONA[:KEY] or a fixture wallet path.
        wallet: PathBuf,
        agreement: PathBuf,
    },
    /// Reclaim local blocks with no live obligations.
    Sweep { node: PathBuf },
}
#[derive(Clone, clap::ValueEnum)]
pub enum RulingChoice {
    Pay,
    Refund,
}

fn principal(lab: &Network, name: &str) -> Result<Credential> {
    if let Ok(c) = lab.attachment.role(name) {
        return Ok(c);
    }
    Ok(swarm::offer(std::path::Path::new(name))?.issuer)
}
impl Command {
    pub fn run(self) -> Result<()> {
        match self {
            Self::AdmitPayer {
                network,
                principal: name,
            } => {
                let lab = Network::open(&network)?;
                let caller = principal(&lab, &name)?;
                for service in ["payment", "clearer"] {
                    lab.ncs()?.bootstrap(
                        &lab.wallet("ncs")?,
                        caller.id,
                        lab.attachment.role(service)?.id,
                    )?;
                }
            }
            Self::Issue {
                network,
                role,
                credits,
                operation,
            } => {
                let lab = Network::open(&network)?;
                payment::Payment::at(&lab.providers, &lab.wallet("payment")?).issue(
                    operation,
                    lab.attachment.role(&role)?.id,
                    credits,
                )?;
            }
            Self::Exposure { node, bytes } => {
                let profile = swarm::offer(&node.join("offer.json"))?;
                let signer: Wallet = load(&node.join("wallet.json"))?;
                let status = Custody::at(&node, &signer, &profile)?.exposure(bytes)?;
                println!("{}", serde_json::to_string(&status)?);
            }
            Self::Read {
                network,
                wallet,
                suppliers,
                share,
                session,
                cap,
                start,
                length,
            } => {
                let lab = Network::open(&network)?;
                let viewer = payer(&wallet)?;
                let child: cas::Child = load(&share)?;
                let end = length
                    .map_or(Some(child.logical_bytes), |n| start.checked_add(n))
                    .context("range overflow")?;
                ensure!(start <= end && end <= child.logical_bytes, "invalid range");
                let reader = swarm::download::Download::open(
                    &lab,
                    &viewer,
                    &suppliers,
                    &session,
                    child.share.root,
                    cap,
                )?;
                let stats = cas::read_child_batched(
                    &child,
                    start..end,
                    |a| reader.fetch(a),
                    |batch| reader.prepare(batch),
                    std::io::stdout().lock(),
                );
                if stats.is_err() {
                    eprintln!("{}", serde_json::json!({"network":reader.metrics}));
                }
                let stats = stats?;
                eprintln!(
                    "{}",
                    serde_json::json!({"index":stats,"network":reader.metrics})
                );
            }
            Self::Evidence { session } => println!(
                "{}",
                serde_json::to_string(&swarm::download::evidence(&session)?)?
            ),
            Self::Spending { session } => println!(
                "{}",
                serde_json::to_string(&swarm::download::status(&session)?)?
            ),
            Self::RefundDelivery {
                network,
                wallet,
                session,
                address,
                request,
            } => swarm::download::refund_attempt(
                &Network::open(&network)?,
                &payer(&wallet)?,
                &session,
                address,
                request,
            )?,
            Self::AuditRetention {
                network,
                term,
                period,
                finding,
            } => {
                let f = term.load()?.audit(&Network::open(&network)?, period)?;
                store::save(&finding, &f)?;
                println!("{}", serde_json::to_string(&f.body.verdict)?);
            }
            Self::SettleRetention {
                network,
                term,
                finding,
                disposition,
            } => {
                let result = term
                    .load()?
                    .settle(&Network::open(&network)?, &load(&finding)?)?;
                store::save(&disposition, &result)?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::ResolveRetention {
                network,
                hold,
                ruling,
                disposition,
            } => {
                let swarm::retention::Disposition::Held(h) = load(&hold)? else {
                    anyhow::bail!("expected a held installment");
                };
                let result = swarm::retention::resolve(
                    &Network::open(&network)?,
                    &h,
                    matches!(ruling, RulingChoice::Pay),
                )?;
                store::save(&disposition, &result)?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::RefundExpired {
                network,
                offer,
                agreement,
                wallet,
                period,
            } => {
                let lab = Network::open(&network)?;
                let payer = payer(&wallet)?;
                let a: Signed<Agreement> = load(&agreement)?;
                a.verify(payer.credential())?;
                let terms =
                    swarm::settlement::installment(&lab, &swarm::offer(&offer)?, &a, period)?;
                lab.call(
                    &payer,
                    "payment",
                    Pattern::Command,
                    &terms,
                    |service, c, t| {
                        let pay = payment::Payment::at(&lab.providers, service);
                        ensure!(
                            pay.reservation(t.order)?.funding.body == t,
                            "refund terms differ"
                        );
                        pay.refund_expired(c, t.order, now()?)
                    },
                )?;
            }
            Self::Balance { network, account } => {
                let lab = Network::open(&network)?;
                let owner = lab.attachment.role(&account).or_else(|_| {
                    Ok::<_, anyhow::Error>(
                        swarm::offer(std::path::Path::new(&account))?.body.payout,
                    )
                })?;
                let cashier = lab.wallet("payment")?;
                let balance = payment::Payment::at(&lab.providers, &cashier).balance(owner.id)?;
                println!("{}", serde_json::to_string(&balance)?);
            }
            Self::Init {
                node,
                capacity,
                period_seconds,
                installment,
                credits_per_kib,
                payout,
            } => {
                let payout: Option<Credential> = payout.as_ref().map(|p| load(p)).transpose()?;
                let offer = swarm::initialize(
                    &node,
                    capacity,
                    period_seconds,
                    installment,
                    credits_per_kib,
                    payout,
                )?;
                println!("{}", serde_json::to_string(&offer)?);
            }
            Self::Enroll {
                network,
                offer,
                callers,
            } => {
                let lab = Network::open(&network)?;
                let actors = callers
                    .iter()
                    .map(|s| -> Result<Id> {
                        if let Ok(role) = lab.attachment.role(s) {
                            return Ok(role.id);
                        }
                        Ok(swarm::offer(std::path::Path::new(s))?.issuer.id)
                    })
                    .collect::<Result<Vec<_>>>()?;
                lab::enroll(&lab, &swarm::offer(&offer)?, &actors)?;
            }
            Self::Serve { network, node } => service::serve(
                &Network::open(&network)?,
                &node,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            )?,
            Self::Agree {
                offer,
                wallet,
                blocks,
                list,
                periods,
                agreement,
            } => {
                let profile = swarm::offer(&offer)?;
                ensure!(periods > 0, "positive number of periods required");
                let addresses = fs::read_to_string(list)?;
                let store = Blocks::at(&blocks);
                let mut inventory = addresses
                    .lines()
                    .map(|line| -> Result<_> {
                        let address = line.trim().parse()?;
                        let bytes = u32::try_from(store.get(address)?.len())?;
                        Ok(Stored { address, bytes })
                    })
                    .collect::<Result<Vec<_>>>()?;
                inventory.sort_by_key(|i| i.address);
                ensure!(
                    !inventory.is_empty()
                        && inventory.len() <= 4096
                        && inventory.windows(2).all(|p| p[0] != p[1]),
                    "expected distinct inventory within limit"
                );
                let start = now()?;
                let end = periods
                    .checked_mul(profile.body.period_seconds)
                    .and_then(|d| start.checked_add(d))
                    .context("term overflow")?;
                let proposed = Agreement {
                    id: Id::new()?,
                    offer: profile.reference()?,
                    start,
                    end,
                    inventory,
                };
                let terms = match payer(&wallet)? {
                    Payer::Agent(a) => a.retain(&profile, proposed)?,
                    Payer::Fixture(w) => w.sign(proposed)?,
                };
                atomic_write(&agreement, &serde_json::to_vec(&terms)?)?;
                println!("{}", terms.reference()?);
            }
            Self::Place {
                network,
                offer,
                wallet,
                agreement,
                blocks,
                receipt,
            } => {
                let result = service::place(
                    &Network::open(&network)?,
                    &payer(&wallet)?,
                    &swarm::offer(&offer)?,
                    &load(&agreement)?,
                    &Blocks::at(&blocks),
                )?;
                store::save(&receipt, &result)?;
                println!("{}", result.reference()?);
            }
            Self::Have {
                network,
                offer,
                wallet,
                addresses,
            } => {
                let flags: Vec<bool> = service::with_provider(
                    &Network::open(&network)?,
                    &payer(&wallet)?,
                    &swarm::offer(&offer)?,
                    |c| c.call(Pattern::Query, &Request::Have { addresses }),
                )?;
                println!("{}", serde_json::to_string(&flags)?);
            }
            Self::End {
                network,
                offer,
                wallet,
                agreement,
            } => {
                let agreement: Signed<Agreement> = load(&agreement)?;
                service::with_provider(
                    &Network::open(&network)?,
                    &payer(&wallet)?,
                    &swarm::offer(&offer)?,
                    |c| c.call::<_, ()>(Pattern::Command, &Request::End(agreement.reference()?)),
                )?;
            }
            Self::Sweep { node } => {
                let profile = swarm::offer(&node.join("offer.json"))?;
                let wallet = load(&node.join("wallet.json"))?;
                println!("{}", Custody::at(&node, &wallet, &profile)?.sweep(now()?)?);
            }
        }
        Ok(())
    }
}
