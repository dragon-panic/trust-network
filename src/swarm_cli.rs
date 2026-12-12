use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use std::{fs, path::PathBuf};
use trust_internet::{
    cas::Blocks,
    circuit::Pattern,
    crypto::{Address, Credential, Id, Signed, Wallet},
    lab::Lab,
    reader::load,
    sharing::now,
    store::atomic_write,
    swarm::{
        self, Stored,
        custody::{Agreement, Custody},
        service::{self, Request},
    },
};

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
    /// Admit a role or an enrolled participant wallet to the lab custodian.
    AdmitPayer { network: PathBuf, principal: String },
    /// Issue lab credits from the local custodian console to a named reader.
    Issue {
        network: PathBuf,
        role: String,
        credits: u64,
    },
    /// Inspect unacknowledged deliveries and optionally set the per-viewer byte ceiling.
    Exposure {
        node: PathBuf,
        #[arg(long)]
        bytes: Option<u64>,
    },
    /// Grant a viewer delivery of one local custody inventory.
    Permit {
        network: PathBuf,
        node: PathBuf,
        agreement: PathBuf,
        viewer: String,
        /// Allow this member to renew after a delegated credential change.
        #[arg(long)]
        renewable: bool,
    },
    /// Discover, purchase and open verified blocks. Write plaintext to stdout.
    Read {
        network: PathBuf,
        wallet: PathBuf,
        bootstrap: PathBuf,
        share: PathBuf,
        session: PathBuf,
        /// Query opt-in per-block advertisements if no root provider offers delivery.
        #[arg(long)]
        isolated_fallback: bool,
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
        wallet: PathBuf,
        period: u64,
    },
    /// Inspect a role or a household offer's payout account on the local lab operator console.
    Balance { network: PathBuf, account: String },
    /// Exchange independently verified neighbor profiles with one bootstrap peer.
    Join {
        network: PathBuf,
        node: PathBuf,
        bootstrap: PathBuf,
    },
    /// Sign a release or isolated-block lease and replicate it to the key neighborhood.
    Announce {
        network: PathBuf,
        node: PathBuf,
        bootstrap: PathBuf,
        address: Address,
        #[arg(long)]
        block: bool,
        #[arg(long, default_value_t = 300)]
        ttl: u64,
        #[arg(long)]
        withdraw: bool,
    },
    /// Register up to 64 retained isolated blocks, batching records for each tracker peer.
    AnnounceBlocks {
        network: PathBuf,
        node: PathBuf,
        bootstrap: PathBuf,
        list: PathBuf,
        #[arg(long, default_value_t = 300)]
        ttl: u64,
    },
    /// Follow XOR referrals from one entry peer and return signed candidates and the hop trace.
    Lookup {
        network: PathBuf,
        wallet: PathBuf,
        bootstrap: PathBuf,
        address: Address,
        #[arg(long)]
        block: bool,
    },
    /// Locate nodes with this exact ciphertext block by its root lease or isolated block lease.
    Locate {
        #[arg(long)]
        measure: bool,
        network: PathBuf,
        wallet: PathBuf,
        bootstrap: PathBuf,
        address: Address,
        #[arg(long)]
        root: Option<Address>,
    },
    /// Relay the latest signed revisions after a peer outage with their original expiries.
    Sync {
        network: PathBuf,
        node: PathBuf,
        bootstrap: PathBuf,
    },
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
        wallet: PathBuf,
        root: Address,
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
        wallet: PathBuf,
        agreement: PathBuf,
        blocks: PathBuf,
        receipt: PathBuf,
    },
    /// Ask a specific provider which release blocks are available now.
    Have {
        network: PathBuf,
        offer: PathBuf,
        wallet: PathBuf,
        root: Address,
        #[arg(required = true)]
        addresses: Vec<Address>,
    },
    /// Relinquish an exact custody agreement as its publisher.
    End {
        network: PathBuf,
        offer: PathBuf,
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

fn principal(lab: &Lab, name: &str) -> Result<Credential> {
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
                let lab = Lab::open(&network)?;
                let caller = principal(&lab, &name)?;
                lab.ncs()?.permit(
                    &lab.wallet("ncs")?,
                    caller.id,
                    lab.attachment.role("payment")?.id,
                    true,
                )?;
            }
            Self::Issue {
                network,
                role,
                credits,
            } => {
                let lab = Lab::open(&network)?;
                trust_internet::payment::Payment::at(&lab.providers, &lab.wallet("payment")?)
                    .issue(lab.attachment.role(&role)?.id, credits)?;
            }
            Self::Exposure { node, bytes } => {
                let profile = swarm::offer(&node.join("offer.json"))?;
                let signer: Wallet = load(&node.join("wallet.json"))?;
                let status = Custody::at(&node, &signer, &profile)?.exposure(bytes)?;
                println!("{}", serde_json::to_string(&status)?);
            }
            Self::Permit {
                network,
                node,
                agreement,
                viewer,
                renewable,
            } => {
                let lab = Lab::open(&network)?;
                let viewer = principal(&lab, &viewer)?;
                let profile = swarm::offer(&node.join("offer.json"))?;
                let a: Signed<Agreement> = load(&agreement)?;
                a.verify(a.issuer)?;
                let signer: Wallet = load(&node.join("wallet.json"))?;
                let permit = Custody::at(&node, &signer, &profile)?.permit(
                    a.reference()?,
                    viewer,
                    now()?,
                )?;
                if renewable {
                    Custody::at(&node, &signer, &profile)?
                        .allow_renewal(a.reference()?, viewer.id)?;
                }
                println!("{}", serde_json::to_string(&permit)?);
            }
            Self::Read {
                network,
                wallet,
                bootstrap,
                share,
                session,
                isolated_fallback,
                cap,
                start,
                length,
            } => {
                let lab = Lab::open(&network)?;
                let viewer = load(&wallet)?;
                let entry = swarm::offer(&bootstrap)?;
                let child: trust_internet::cas::Child = load(&share)?;
                let end = length
                    .map_or(Some(child.logical_bytes), |n| start.checked_add(n))
                    .context("range overflow")?;
                ensure!(start <= end && end <= child.logical_bytes, "invalid range");
                let mut reader = swarm::download::Download::open(
                    &lab,
                    &viewer,
                    &entry,
                    &session,
                    child.share.root,
                    cap,
                )?;
                reader.isolated_fallback = isolated_fallback;
                let stats = trust_internet::cas::read_child_batched(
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
                &Lab::open(&network)?,
                &load(&wallet)?,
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
                let f = term.load()?.audit(&Lab::open(&network)?, period)?;
                trust_internet::media::save(&finding, &f)?;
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
                    .settle(&Lab::open(&network)?, &load(&finding)?)?;
                trust_internet::media::save(&disposition, &result)?;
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
                    &Lab::open(&network)?,
                    &h,
                    matches!(ruling, RulingChoice::Pay),
                )?;
                trust_internet::media::save(&disposition, &result)?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::RefundExpired {
                network,
                offer,
                agreement,
                wallet,
                period,
            } => {
                let lab = Lab::open(&network)?;
                let payer: Wallet = load(&wallet)?;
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
                        let pay = trust_internet::payment::Payment::at(&lab.providers, service);
                        ensure!(
                            pay.reservation(t.order)?.funding.body == t,
                            "refund terms differ"
                        );
                        pay.refund_expired(c, t.order, now()?)
                    },
                )?;
            }
            Self::Balance { network, account } => {
                let lab = Lab::open(&network)?;
                let owner = lab.attachment.role(&account).or_else(|_| {
                    Ok::<_, anyhow::Error>(
                        swarm::offer(std::path::Path::new(&account))?.body.payout,
                    )
                })?;
                let cashier = lab.wallet("payment")?;
                let balance = trust_internet::payment::Payment::at(&lab.providers, &cashier)
                    .balance(owner.id)?;
                println!("{}", serde_json::to_string(&balance)?);
            }
            Self::Join {
                network,
                node,
                bootstrap,
            } => swarm::tracker::join(&Lab::open(&network)?, &node, &swarm::offer(&bootstrap)?)?,
            Self::Announce {
                network,
                node,
                bootstrap,
                address,
                block,
                ttl,
                withdraw,
            } => {
                let key = if block {
                    swarm::tracker::Key::Block(address)
                } else {
                    swarm::tracker::Key::Root(address)
                };
                let result = swarm::tracker::announce(
                    &Lab::open(&network)?,
                    &node,
                    &swarm::offer(&bootstrap)?,
                    key,
                    ttl,
                    withdraw,
                    now()?,
                )?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::AnnounceBlocks {
                network,
                node,
                bootstrap,
                list,
                ttl,
            } => {
                let addresses = fs::read_to_string(list)?
                    .lines()
                    .map(|s| s.trim().parse::<Address>())
                    .collect::<Result<Vec<_>>>()?;
                let result = swarm::tracker::announce_blocks(
                    &Lab::open(&network)?,
                    &node,
                    &swarm::offer(&bootstrap)?,
                    &addresses,
                    ttl,
                    now()?,
                )?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::Lookup {
                network,
                wallet,
                bootstrap,
                address,
                block,
            } => {
                let key = if block {
                    swarm::tracker::Key::Block(address)
                } else {
                    swarm::tracker::Key::Root(address)
                };
                let result = swarm::tracker::lookup(
                    &Lab::open(&network)?,
                    &load(&wallet)?,
                    &swarm::offer(&bootstrap)?,
                    key,
                    now()?,
                )?;
                println!("{}", serde_json::to_string(&result)?);
            }
            Self::Locate {
                measure,
                network,
                wallet,
                bootstrap,
                address,
                root,
            } => {
                let key = root.map_or(
                    swarm::tracker::Key::Block(address),
                    swarm::tracker::Key::Root,
                );
                let result = swarm::tracker::locate(
                    &Lab::open(&network)?,
                    &load(&wallet)?,
                    &swarm::offer(&bootstrap)?,
                    key,
                    address,
                    now()?,
                )?;
                if measure {
                    println!("{}", serde_json::to_string(&result)?);
                } else {
                    println!("{}", serde_json::to_string(&result.providers)?);
                }
            }
            Self::Sync {
                network,
                node,
                bootstrap,
            } => {
                let lab = Lab::open(&network)?;
                let wallet: Wallet = load(&node.join("wallet.json"))?;
                let peer = swarm::offer(&bootstrap)?;
                let now = now()?;
                let tracker = swarm::tracker::Tracker::at(&node, wallet.credential());
                let mut copies = 0;
                for lease in tracker.retained_leases(now)? {
                    copies += swarm::tracker::propagate(&lab, &wallet, &peer, &lease, now)?;
                }
                println!("{copies}");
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
                let lab = Lab::open(&network)?;
                let actors = callers
                    .iter()
                    .map(|s| -> Result<Id> {
                        if let Ok(role) = lab.attachment.role(s) {
                            return Ok(role.id);
                        }
                        Ok(swarm::offer(std::path::Path::new(s))?.issuer.id)
                    })
                    .collect::<Result<Vec<_>>>()?;
                swarm::enroll(&lab, &swarm::offer(&offer)?, &actors)?;
            }
            Self::Serve { network, node } => service::serve(
                &Lab::open(&network)?,
                &node,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            )?,
            Self::Agree {
                offer,
                wallet,
                root,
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
                let terms = load::<Wallet>(&wallet)?.sign(Agreement {
                    id: Id::new()?,
                    offer: profile.reference()?,
                    root,
                    start,
                    end,
                    inventory,
                })?;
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
                    &Lab::open(&network)?,
                    &load(&wallet)?,
                    &swarm::offer(&offer)?,
                    &load(&agreement)?,
                    &Blocks::at(&blocks),
                )?;
                trust_internet::media::save(&receipt, &result)?;
                println!("{}", result.reference()?);
            }
            Self::Have {
                network,
                offer,
                wallet,
                root,
                addresses,
            } => {
                let flags: Vec<bool> = service::with_provider(
                    &Lab::open(&network)?,
                    &load(&wallet)?,
                    &swarm::offer(&offer)?,
                    |c| c.call(Pattern::Query, &Request::Have { root, addresses }),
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
                    &Lab::open(&network)?,
                    &load(&wallet)?,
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
