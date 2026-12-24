use super::World;
use anyhow::{Context, Result};
use cucumber::{given, then, when};
use files::FileRoles;
use trust_tests::{
    circuit::Pattern,
    collection::{Collection, Edition},
    crypto::{Address, Id, Signed},
    lab::Lab,
    objects::{Parcel, Share, pack},
    orders::{
        Acceptance, Completion, Function, Grant, HistoricalAuthority, OrderId, OrderRecord, Price,
        Terms, historical_authority,
    },
    payment::Funding,
};

pub(super) struct Job {
    pub bytes: Vec<u8>,
    pub share: Share,
    parcel: Parcel,
    pub offer: Signed<Terms>,
    pub grant: Signed<Grant>,
    pub acceptance: Signed<Acceptance>,
    pub record: Option<OrderRecord>,
    pub result: Option<Signed<Completion>>,
}
impl Job {
    pub fn prepare(lab: &Lab, standing: bool) -> Result<Self> {
        let bytes: Vec<u8> = (0..45 * 1024).map(|i| (i % 251) as u8).collect();
        let (share, parcel) = pack(&bytes)?;
        let mira = lab.wallet("mira")?;
        let jo = lab.wallet("jo")?;
        let runner = lab.wallet("runner")?;
        let terms = Terms {
            order: OrderId {
                production: mira.id(),
                reference: Id::new()?,
            },
            collection: lab.attachment.collection,
            input: share.root,
            function: "file-inspection/1".into(),
            owner: mira.credential(),
            collector: lab.attachment.role("reader")?,
            clearer: lab.attachment.role("clearer")?,
            custodian: lab.attachment.role("payment")?,
            arbiter: lab.attachment.role("arbiter")?,
            price: Price::PerKiB(2),
            max_kib: 60,
            retry_until: 65,
            pickup_until: 80,
        };
        let offer = Function::at(&lab.providers, &runner).offer(terms.clone())?;
        let grant = mira.sign(Grant {
            runner: runner.id(),
            delegate: jo.credential(),
            collection: terms.collection,
            input: if standing { None } else { Some(share.root) },
            max_fee: 120,
            total_budget: 240,
            through: 65,
        })?;
        lab.call(&mira, "runner", Pattern::Command, &grant, |s, c, g| {
            Function::at(&lab.providers, s).grant(c, g)
        })?;
        let acceptance = jo.sign(Acceptance {
            offer: offer.reference()?,
        })?;
        Ok(Self {
            bytes,
            share,
            parcel,
            offer,
            grant,
            acceptance,
            record: None,
            result: None,
        })
    }
    pub fn submit(&self, lab: &Lab, offer: &Signed<Terms>) -> Result<OrderRecord> {
        let jo = lab.wallet("jo")?;
        let acceptance = jo.sign(Acceptance {
            offer: offer.reference()?,
        })?;
        lab.call(
            &jo,
            "runner",
            Pattern::Command,
            &(offer.clone(), acceptance, self.grant.reference()?),
            |s, c, (o, a, g)| Function::at(&lab.providers, s).accept(c, o, a, g, 20),
        )
    }
    pub fn complete(&self, lab: &Lab) -> Result<Signed<Completion>> {
        let runner = lab.wallet("runner")?;
        Function::at(&lab.providers, &runner).execute(self.offer.body.order, &self.share, |a| {
            self.parcel
                .blocks
                .iter()
                .find(|b| Address::of(b) == a)
                .cloned()
                .context("missing input block")
        })
    }
    pub fn reserve(&self, lab: &Lab) -> Result<Signed<Funding>> {
        let funds = Funding::for_offer(&self.offer)?;
        lab.call(
            &lab.wallet("mira")?,
            "payment",
            Pattern::Command,
            &funds,
            |s, c, f| trust_tests::payment::Payment::at(&lab.providers, s).reserve(c, f, 20),
        )
    }
}

#[derive(Default)]
pub(super) struct Case {
    pub job: Option<Job>,
    repeat: Option<OrderRecord>,
    failure: Option<String>,
    foreign: Option<String>,
    pub newer: Option<Address>,
    pickup: Option<Signed<Completion>>,
    history: Option<HistoricalAuthority>,
    cutoff: Option<Signed<trust_tests::orders::Revocation>>,
}
pub(super) fn prepare(w: &mut World, standing: bool) -> Result<()> {
    w.init(true)?;
    w.orders.job = Some(Job::prepare(w.lab()?, standing)?);
    Ok(())
}
pub(super) fn accept(w: &mut World) -> Result<()> {
    let job = w.orders.job.as_ref().unwrap();
    let record = job.submit(w.lab()?, &job.offer)?;
    w.orders.job.as_mut().unwrap().record = Some(record);
    Ok(())
}
pub(super) fn complete(w: &mut World) -> Result<()> {
    let result = w.orders.job.as_ref().unwrap().complete(w.lab()?)?;
    w.orders.job.as_mut().unwrap().result = Some(result);
    Ok(())
}
#[given("Mira permits Jo to order a bounded inspection of cut 7")]
fn authorized(w: &mut World) -> Result<()> {
    prepare(w, false)
}
#[given("Jo has ordered an inspection of cut 7")]
fn accepted(w: &mut World) -> Result<()> {
    prepare(w, false)?;
    accept(w)
}
#[given("a completed inspection under the saved order reference")]
fn completed(w: &mut World) -> Result<()> {
    accepted(w)?;
    complete(w)
}
#[when("Jo submits the same accepted terms again after losing the reply")]
fn retry(w: &mut World) -> Result<()> {
    accept(w)?;
    let job = w.orders.job.as_ref().unwrap();
    let restarted = Lab::open(&w.lab()?.path)?;
    w.orders.repeat = Some(job.submit(&restarted, &job.offer)?);
    Ok(())
}
#[then("both submissions identify one recorded job")]
fn one_job(w: &mut World) -> Result<()> {
    assert_eq!(w.orders.job.as_ref().unwrap().record, w.orders.repeat);
    assert_eq!(
        Function::at(&w.lab()?.providers, &w.lab()?.wallet("runner")?).count()?,
        1
    );
    Ok(())
}
#[then("the provider's acceptance identifies the original offer and grant")]
fn exact_refs(w: &mut World) -> Result<()> {
    let job = w.orders.job.as_ref().unwrap();
    let r = &job.record.as_ref().unwrap().recorded;
    r.verify(w.lab()?.attachment.role("runner")?)?;
    assert_eq!(r.body.offer, job.offer.reference()?);
    assert_eq!(r.body.grant, job.grant.reference()?);
    assert_eq!(r.body.acceptance, job.acceptance.reference()?);
    Ok(())
}

#[when("Jo submits different terms under the same reference")]
fn conflicting(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let mut changed = job.offer.body.clone();
    changed.price = Price::Fixed(3);
    let offer = Function::at(&lab.providers, &lab.wallet("runner")?).offer(changed)?;
    w.orders.failure = Some(job.submit(lab, &offer).unwrap_err().to_string());
    Ok(())
}
#[then("the function provider preserves the first order and reports a conflict")]
fn conflict(w: &mut World) -> Result<()> {
    assert!(
        w.orders
            .failure
            .as_ref()
            .unwrap()
            .contains("order reference conflict")
    );
    let job = w.orders.job.as_ref().unwrap();
    assert_eq!(
        job.submit(w.lab()?, &job.offer)?,
        job.record.clone().unwrap()
    );
    Ok(())
}
#[when("Mira revokes Jo's authority and Jo tries to order again")]
fn revoke(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let cutoff = lab.call(
        &lab.wallet("mira")?,
        "runner",
        Pattern::Command,
        &job.grant.reference()?,
        |s, c, g| Function::at(&lab.providers, s).revoke(c, g),
    )?;
    let mut terms = job.offer.body.clone();
    terms.order.reference = Id::new()?;
    let offer = Function::at(&lab.providers, &lab.wallet("runner")?).offer(terms)?;
    w.orders.failure = Some(job.submit(lab, &offer).unwrap_err().to_string());
    w.orders.cutoff = Some(cutoff);
    Ok(())
}
#[then("the new order is denied")]
fn denied(w: &mut World) {
    assert!(w.orders.failure.as_ref().unwrap().contains("grant revoked"));
}
#[then("the first acceptance still establishes Jo's authority at the recorded entry")]
fn authority(w: &mut World) -> Result<()> {
    let job = w.orders.job.as_ref().unwrap();
    let pins = w.lab()?.attachment.parties()?;
    assert_eq!(
        historical_authority(
            &job.offer,
            &job.grant,
            &job.acceptance,
            Some(&job.record.as_ref().unwrap().recorded),
            pins.runner,
            pins.owner
        )?,
        HistoricalAuthority::Established
    );
    let cutoff = w.orders.cutoff.as_ref().unwrap();
    cutoff.verify(pins.runner)?;
    let accepted = &job.record.as_ref().unwrap().recorded.body;
    assert!(cutoff.body.grant == accepted.grant && cutoff.body.entry > accepted.entry);
    Ok(())
}
#[when("a reviewer receives only Jo's signed acceptance")]
fn missing_record(w: &mut World) -> Result<()> {
    let job = w.orders.job.as_ref().unwrap();
    let pins = w.lab()?.attachment.parties()?;
    w.orders.history = Some(historical_authority(
        &job.offer,
        &job.grant,
        &job.acceptance,
        None,
        pins.runner,
        pins.owner,
    )?);
    Ok(())
}
#[then("historical authorization is undetermined")]
fn undetermined(w: &mut World) {
    assert_eq!(w.orders.history, Some(HistoricalAuthority::Undetermined));
}

#[when("an observer presents the reference on an authenticated circuit")]
fn reference(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let error = lab
        .call(
            &lab.wallet("observer")?,
            "runner",
            Pattern::Query,
            &job.offer.body.order,
            |s, c, id| Function::at(&lab.providers, s).collect(c, id, 70),
        )
        .unwrap_err();
    w.orders.failure = Some(error.to_string());
    Ok(())
}
#[then("the observer cannot collect the result")]
fn no_result(w: &mut World) {
    assert!(
        w.orders
            .failure
            .as_ref()
            .unwrap()
            .contains("pickup authority")
    );
}

pub(super) fn publish_edition(
    lab: &Lab,
    revision: u64,
    previous: Option<Address>,
    root: Address,
) -> Result<()> {
    let mira = lab.wallet("mira")?;
    let edition = mira.sign(Edition {
        collection: lab.attachment.collection,
        revision,
        previous,
        root,
    })?;
    lab.call(
        &mira,
        "collection",
        Pattern::Command,
        &edition,
        |s, c, e| {
            Collection::at(
                &lab.providers,
                lab.attachment.role("network")?,
                s.credential(),
                mira.credential(),
                lab.attachment.collection,
            )
            .publish(c, e)
        },
    )
}
#[when("Mira publishes cut 8 and the named reader collects Friday's result")]
fn recut(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let next = pack(b"another edition")?.0.root;
    publish_edition(lab, 1, None, job.share.root)?;
    publish_edition(lab, 2, Some(job.share.root), next)?;
    let pickup = lab.call(
        &lab.wallet("reader")?,
        "runner",
        Pattern::Query,
        &job.offer.body.order,
        |s, c, id| Function::at(&lab.providers, s).collect(c, id, 70),
    )?;
    w.orders.newer = Some(next);
    w.orders.pickup = Some(pickup);
    Ok(())
}
#[then("the inspection still identifies cut 7")]
fn pinned(w: &mut World) {
    assert_eq!(
        w.orders.pickup.as_ref().unwrap().body.input,
        w.orders.job.as_ref().unwrap().share.root
    );
}
#[then("attaching it at the obsolete revision leaves cut 8 current")]
fn stale_write(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let mira = lab.wallet("mira")?;
    let service = lab.wallet("collection")?;
    let collection = Collection::at(
        &lab.providers,
        lab.attachment.role("network")?,
        service.credential(),
        mira.credential(),
        lab.attachment.collection,
    );
    let result = lab.call(
        &mira,
        "collection",
        Pattern::Command,
        w.orders.pickup.as_ref().unwrap(),
        |_, c, r| collection.attach(c, 1, lab.attachment.role("runner")?, r),
    );
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("revision conflict")
    );
    let head = lab
        .call(&mira, "collection", Pattern::Query, &(), |_, c, ()| {
            collection.current(c)
        })?
        .unwrap();
    assert_eq!(Some(head.body.root), w.orders.newer);
    assert_eq!(head.body.revision, 2);
    Ok(())
}
#[given("Mira funds a standing inspection instruction for one collection")]
fn standing(w: &mut World) -> Result<()> {
    prepare(w, true)
}
#[when("a delegate orders eligible jobs until the budget is committed")]
fn commit_budget(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let runner = lab.wallet("runner")?;
    let mut terms = job.offer.body.clone();
    job.submit(lab, &job.offer)?;
    terms.order.reference = Id::new()?;
    terms.input = pack(b"next release")?.0.root;
    job.submit(lab, &runner.sign(terms.clone())?)?;
    terms.order.reference = Id::new()?;
    let full = job
        .submit(lab, &runner.sign(terms.clone())?)
        .unwrap_err()
        .to_string();
    terms.collection = Id::new()?;
    let foreign = job
        .submit(lab, &runner.sign(terms)?)
        .unwrap_err()
        .to_string();
    w.orders.failure = Some(full);
    w.orders.foreign = Some(foreign);
    Ok(())
}
#[then("the next job is declined")]
fn exhausted(w: &mut World) {
    assert!(
        w.orders
            .failure
            .as_ref()
            .unwrap()
            .contains("budget exhausted")
    );
}
#[then("an order for a different collection cannot use the instruction")]
fn scoped(w: &mut World) {
    assert!(
        w.orders
            .foreign
            .as_ref()
            .unwrap()
            .contains("outside delegated scope")
    );
}

#[when("the identity function receives the signed release and its matching offer twice")]
fn react(w: &mut World) -> Result<()> {
    use trust_tests::standing::StandingInspection;
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let mira = lab.wallet("mira")?;
    let jo = lab.wallet("jo")?;
    let agent = StandingInspection {
        owner: mira.credential(),
        runner: lab.attachment.role("runner")?,
        delegate: &jo,
        grant: &job.grant,
    };
    let release = mira.sign(Edition {
        collection: job.offer.body.collection,
        revision: 1,
        previous: None,
        root: job.share.root,
    })?;
    let submit = || -> Result<OrderRecord> {
        let acceptance = agent.on_release(&release, &job.offer, 20)?;
        lab.call(
            &jo,
            "runner",
            Pattern::Command,
            &(job.offer.clone(), acceptance, job.grant.reference()?),
            |s, c, (o, a, g)| Function::at(&lab.providers, s).accept(c, o, a, g, 20),
        )
    };
    let first = submit()?;
    let second = submit()?;
    let mut other = release.body.clone();
    other.root = Address::of(b"another file");
    let error = agent
        .on_release(&mira.sign(other)?, &job.offer, 20)
        .unwrap_err()
        .to_string();
    w.orders.job.as_mut().unwrap().record = Some(first);
    w.orders.repeat = Some(second);
    w.orders.failure = Some(error);
    Ok(())
}
#[then("both notifications resolve to one authorized inspection")]
fn one_standing(w: &mut World) -> Result<()> {
    one_job(w)
}
#[then("a release for different bytes cannot trigger that offer")]
fn different_release(w: &mut World) {
    assert!(
        w.orders
            .failure
            .as_ref()
            .unwrap()
            .contains("outside standing instruction")
    );
}

#[when("the named reader collects after the pickup period")]
fn late_pickup(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let order = w.orders.job.as_ref().unwrap().offer.body.order;
    let outcome = lab.call(
        &lab.wallet("reader")?,
        "runner",
        Pattern::Query,
        &order,
        |s, c, id| Function::at(&lab.providers, s).collect(c, id, 81),
    );
    w.orders.failure = Some(outcome.unwrap_err().to_string());
    Ok(())
}
#[then("the expired pickup is refused")]
fn expired_pickup(w: &mut World) {
    assert!(
        w.orders
            .failure
            .as_ref()
            .unwrap()
            .contains("pickup authority")
    );
}
