//! The workshop owns the budget. The cooperative and the independent line
//! own separate pools. Each signs only its own allocations and final usage.
use super::*;
use client::Delivery;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use transit::path::{Link as Leg, Path as Route, Refusal};
use transit::{
    Acceptance, FinalUsage, Meter, Offer, Share,
    budget::{Budget, Commitment, Delegation, Order},
    carrier::{Allocation, Carrier, Installation, Instruction},
};

const BYTES: u64 = 8_000_000;
const PRICE: u64 = 5;
const ROOT: &str = "/tmp";

fn offer(owner: &Wallet, price: u64) -> Result<Signed<Offer>> {
    let from = now()?;
    owner.sign(Offer {
        pool: Id::new()?,
        version: 1,
        from,
        until: from + 600,
        meter: Meter::DownstreamAcceptedBytes,
        max_bytes: BYTES,
        cents_per_gb: price,
        share: Share {
            floor_bps: 0,
            ceiling_bps: 100_000_000,
            weight: 1,
        },
    })
}

fn allocation(commitment: Signed<Commitment>, manager: Credential) -> Allocation {
    Allocation {
        commitment,
        manager,
        upstream_limit: 1 << 20,
    }
}

#[derive(Serialize, Deserialize)]
pub struct Class {
    treasurer: Wallet,
    buyer: Wallet,
    manager: Wallet,
    delegate: Signed<Delegation>,
    primary: Signed<Offer>,
    backup: Signed<Offer>,
}

pub struct Line {
    owner: Arc<Wallet>,
    pool: Id,
    request: Id,
}

impl Line {
    fn carrier(&self) -> Carrier<'_> {
        Carrier::at(Path::new(ROOT), &self.owner, self.pool)
    }

    pub fn stream(&self, link: &Link, service: &Identity) -> Result<endpoint::Stream> {
        let binding = DIRECT.reverse();
        let origin = self
            .carrier()
            .origin(self.request, link.hop(), binding, now()?)?;
        let (owner, pool) = (self.owner.clone(), self.pool);
        let (_, stream) = link
            .accept()?
            .serve_metered(&[(binding, service)], move |frame| {
                Carrier::at(Path::new(ROOT), &owner, pool).send(&origin, frame, now()?)
            })?;
        Ok(stream)
    }
}

impl Class {
    pub fn new(primary: Signed<Offer>, exhausted: bool) -> Result<Self> {
        primary.verify(primary.issuer)?;
        ensure!(primary.body.cents_per_gb == 0);
        let treasurer = Wallet::new()?;
        let buyer = Wallet::new()?;
        let manager = Wallet::new()?;
        let provider = Wallet::new()?;
        store::save(Path::new("independent.json"), &provider)?;
        let backup = offer(&provider, PRICE)?;
        let delegate = treasurer.sign(Delegation {
            scope: Id::new()?,
            buyers: vec![buyer.credential()],
            providers: vec![primary.issuer, backup.issuer],
            max_nanocents: if exhausted { 0 } else { BYTES * PRICE },
            from: now()?,
            until: primary.body.until.min(backup.body.until),
        })?;
        Ok(Self {
            treasurer,
            buyer,
            manager,
            delegate,
            primary,
            backup,
        })
    }

    pub fn beneficiary(&self) -> Credential {
        self.treasurer.credential()
    }

    fn budget(&self) -> Result<Budget> {
        Budget::open(
            Path::new(ROOT),
            self.treasurer.credential(),
            self.delegate.clone(),
        )
    }

    fn purchase(&self, offer: &Signed<Offer>) -> Result<Signed<Commitment>> {
        let purchase = self.buyer.sign(Acceptance {
            request: Id::new()?,
            delegation: self.delegate.reference()?,
            beneficiary: self.treasurer.credential(),
            offer: offer.reference()?,
            bytes: BYTES,
            until: self.delegate.body.until,
        })?;
        self.budget()?.reserve(
            &self.treasurer,
            Order {
                offer: offer.clone(),
                purchase,
            },
            now()?,
        )
    }

    fn install(
        &self,
        grant: &Signed<Allocation>,
        laptop: &[u8],
        destination: &[u8],
    ) -> Result<Signed<Instruction>> {
        self.manager.sign(Instruction {
            allocation: grant.reference()?,
            laptop: Address::of(laptop),
            destination: Address::of(destination),
            generation: 1,
            until: self.delegate.body.until,
        })
    }

    // The supervisor passes the standing contract before traffic begins.
    pub fn standing(&self, laptop: &[u8], workshop: &[u8]) -> Result<Id> {
        let source = Id::for_obligation(Address::of(workshop));
        let viewer = Id::for_obligation(Address::of(laptop));
        let provider = self.primary.issuer;
        let pool = self.primary.body.pool;
        let primary = Route {
            provider,
            links: vec![
                Leg::quic(source, provider.id, pool),
                Leg::quic(provider.id, viewer, pool),
            ],
        };
        primary.check(
            (source, viewer),
            &self.primary,
            BYTES,
            Delivery::default(),
            now()?,
        )?;
        let order = self.purchase(&self.primary)?;
        let request = order.body.order.purchase.body.request;
        let proposed = allocation(order, self.manager.credential());
        write(&proposed)?;
        let grant: Signed<Allocation> = read()?;
        grant.verify(self.primary.issuer)?;
        ensure!(grant.body == proposed);
        let instruction = self.install(&grant, laptop, workshop)?;
        write(&instruction)?;
        let ready: Signed<Installation> = read()?;
        ready.verify(self.primary.issuer)?;
        ensure!(ready.body.instruction == instruction);
        Ok(request)
    }

    pub fn recover(&self, standing: Id) -> Result<()> {
        let budget = self.budget()?;
        let (commitment, closed) = budget.reconcile(standing)?;
        commitment.verify(self.beneficiary())?;
        ensure!(
            commitment.body.order.offer == self.primary
                && closed.is_none()
                && budget.balance()?.pending.len() == 1
                && now()? < commitment.body.order.purchase.body.until
        );
        Ok(())
    }

    pub fn authorize(&self, laptop: &[u8], endpoint: &[u8]) -> Result<Line> {
        let source = Id::for_obligation(Address::of(endpoint));
        let viewer = Id::for_obligation(Address::of(laptop));
        let backup = Route {
            provider: self.backup.issuer,
            links: vec![Leg::quic(source, viewer, self.backup.body.pool)],
        };
        let check = |policy| backup.check((source, viewer), &self.backup, BYTES, policy, now()?);
        ensure!(
            check(Delivery::default())
                .unwrap_err()
                .downcast::<Refusal>()?
                == Refusal::OverBudget
        );
        let provider: Wallet = store::load(Path::new("independent.json"))?;
        let approved = Delivery {
            max_nanocents: self.delegate.body.max_nanocents,
            ..Delivery::default()
        };
        let terms = if approved.max_nanocents == 0 {
            ensure!(
                self.purchase(&self.backup)
                    .unwrap_err()
                    .downcast::<Refusal>()?
                    == Refusal::OverBudget
            );
            // The operator makes a separate free offer for the same line.
            provider.sign(Offer {
                version: 2,
                cents_per_gb: 0,
                ..self.backup.body.clone()
            })?
        } else {
            self.backup.clone()
        };
        backup.check((source, viewer), &terms, BYTES, approved, now()?)?;
        let order = self.purchase(&terms)?;
        let request = order.body.order.purchase.body.request;
        let line = Line {
            owner: Arc::new(provider),
            pool: self.backup.body.pool,
            request,
        };
        let carrier = line.carrier();
        let grant = carrier.allocate(
            self.treasurer.credential(),
            allocation(order, self.manager.credential()),
            now()?,
        )?;
        carrier.install(request, self.install(&grant, laptop, endpoint)?, now()?)?;
        // A second purchase cannot use the same pending funds after reopening.
        ensure!(self.budget()?.balance()?.available_nanocents == 0);
        ensure!(self.purchase(&self.backup).unwrap_err().to_string() == "over budget");
        Ok(line)
    }

    pub fn close(&self, line: &Line, standing: Id, usage: Signed<FinalUsage>) -> Result<()> {
        let budget = self.budget()?;
        ensure!(usage.body.bytes > 0 && budget.settle(standing, usage)? == 0);
        let command = budget.withdraw(&self.treasurer, line.request)?;
        let receipt = line.carrier().withdraw(line.request, &command, now()?)?;
        let recovered = self.budget()?;
        ensure!(
            recovered
                .balance()?
                .pending
                .iter()
                .any(|hold| hold.request == line.request && hold.withdrawal_pending)
        );
        ensure!(
            recovered
                .final_reading(line.request)
                .unwrap_err()
                .downcast::<Refusal>()?
                == Refusal::UnknownOutcome
        );
        let retry = recovered.withdraw(&self.treasurer, line.request)?;
        ensure!(line.carrier().withdraw(line.request, &retry, now()?)? == receipt);
        let bytes = receipt.body.bytes;
        ensure!(bytes > 0 && line.carrier().release(line.request, now()?)? == receipt);
        let cost = budget.settle(line.request, receipt.clone())?;
        let price = budget
            .reconcile(line.request)?
            .0
            .body
            .order
            .offer
            .body
            .cents_per_gb;
        ensure!(self.budget()?.settle(line.request, receipt)? == cost && cost == bytes * price);
        let balance = self.budget()?.balance()?;
        ensure!(balance.pending.is_empty() && balance.settled_nanocents == cost);
        ensure!(
            self.purchase(&self.backup)
                .unwrap_err()
                .downcast::<Refusal>()?
                == Refusal::OverBudget
        );
        write(serde_json::json!({"accepted": bytes, "nanocents": cost,
            "available": balance.available_nanocents, "held": 0, "price": price}))
    }
}

#[derive(Serialize, Deserialize)]
struct Cooperative {
    owner: Wallet,
    west: Identity,
    east: Identity,
    pool: Id,
    laptop: Vec<u8>,
    host: Vec<u8>,
    request: Id,
    proof: Signed<Installation>,
}

pub fn relay() -> Result<()> {
    if restoring() {
        return forward(store::load(Path::new("startup.json"))?);
    }
    let owner = Wallet::new()?;
    let west = Identity::generate()?;
    let east = Identity::generate()?;
    let terms = offer(&owner, 0)?;
    let pool = terms.body.pool;
    write(Neighbors {
        west: west.certificate().into(),
        east: east.certificate().into(),
        offer: terms.clone(),
    })?;
    let (laptop, host, beneficiary): (Vec<u8>, Vec<u8>, Credential) = read()?;

    let carrier = Carrier::at(Path::new(ROOT), &owner, pool);
    let proposed: Allocation = read()?;
    ensure!(proposed.commitment.body.order.offer == terms);
    let request = proposed.commitment.body.order.purchase.body.request;
    write(carrier.allocate(beneficiary, proposed, now()?)?)?;
    let instruction: Signed<Instruction> = read()?;
    ensure!(
        instruction.body.laptop == Address::of(&laptop)
            && instruction.body.destination == Address::of(&host)
    );
    let proof = carrier.install(request, instruction, now()?)?;
    restart(&Cooperative {
        owner,
        west,
        east,
        pool,
        laptop,
        host,
        request,
        proof,
    })
}

fn forward(state: Cooperative) -> Result<()> {
    let Cooperative {
        owner,
        west,
        east,
        pool,
        laptop,
        host,
        request,
        proof,
    } = state;
    let owner = Arc::new(owner);
    let west = bind(&west, laptop, "west0")?;
    let east = bind(&east, host, "east0")?;
    let carrier = Carrier::at(Path::new(ROOT), &owner, pool);
    proof.verify(owner.credential())?;
    ensure!(carrier.usage(request)? == (0, 0) && now()? < proof.body.instruction.body.until);
    write(proof)?;
    let input = west.accept()?;
    let output = east.dial()?;
    let route = Arc::new(carrier.bind(request, input.hop(), output.hop(), READER, now()?)?);
    let peak = Arc::new(AtomicUsize::new(0));
    let exposed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    for _ in 0..2 {
        let incoming = input.accept()?;
        let maximum = peak.clone();
        let (next, authority, permit, leak) = (
            output.clone(),
            owner.clone(),
            route.clone(),
            exposed.clone(),
        );
        thread::spawn(move || {
            let outcome = incoming.forward(&next, &[READER], |frame, bytes| {
                maximum.fetch_max(bytes.len(), SeqCst);
                for marker in [
                    TITLE,
                    profiles::ARCHIVE,
                    ISSUE,
                    "StockQuote",
                    "recipient",
                    "Registration",
                ] {
                    if bytes.windows(marker.len()).any(|w| w == marker.as_bytes()) {
                        leak.store(true, std::sync::atomic::Ordering::SeqCst);
                        anyhow::bail!("visible application data");
                    }
                }
                Carrier::at(Path::new(ROOT), &authority, pool).accept(&permit, frame, now()?)
            });
            if let Err(error) = outcome {
                eprintln!("relay stream closed: {error:#}");
            }
        });
    }
    expect("withdraw")?;
    let receipt = carrier.release(request, now()?)?;
    ensure!(
        carrier
            .bind(request, input.hop(), output.hop(), READER, now()?)
            .is_err()
    );
    ensure!(!exposed.load(std::sync::atomic::Ordering::SeqCst));
    write(receipt)?;
    write(
        serde_json::json!({"peak_kib":peak_kib()?,"peak_frame":peak.load(SeqCst),
        "bindings":2,"circuits":2}),
    )
}
