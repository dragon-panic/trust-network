use super::{World, orders};
use anyhow::Result;
use cucumber::{given, then, when};
use trust_tests::{
    circuit::{Circuit, Pattern},
    clearing::Pickup,
    collection::{Collection, Edition},
    crypto::{Address, Id, Signed, Wallet},
    identity::{Descriptor, IdentityData},
    lab::Lab,
    optional::{
        Admission, Discovery, Indemnity, Loss, Policy, Relay, assess_loss, reputation_reference,
    },
};

#[derive(Default)]
pub(super) struct Case {
    descriptor: Option<Signed<Descriptor>>,
    pickup: Option<Signed<Pickup>>,
    references: Vec<Option<Signed<Pickup>>>,
    policy: Option<Signed<Policy>>,
    indemnity: Option<Signed<Indemnity>>,
    loss: Option<Signed<Loss>>,
    route: Option<Id>,
    id: Option<Id>,
    circuit: Option<Circuit>,
    admission: Option<Signed<Admission>>,
    processed: usize,
    cursor: u64,
    first: Option<Signed<Edition>>,
    new_roots: Vec<Address>,
}
#[given("a runner whose signed descriptor is hosted by its IDS")]
fn described(w: &mut World) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let ids = IdentityData::at(
        &lab.providers,
        lab.attachment.role("ids")?,
        lab.attachment.role("network")?,
    );
    lab.ncs()?.permit(
        &lab.wallet("ncs")?,
        trust_network::Id::new()?,
        lab.attachment.role("observer")?.id,
        lab.attachment.role("runner")?.id,
        false,
    )?;
    w.optional.descriptor = Some(
        ids.publication(lab.attachment.role("runner")?.id, "file-inspection/1")?
            .descriptor,
    );
    Ok(())
}
fn publish_listing(
    lab: &Lab,
    actor: &str,
    expected: u64,
    descriptor: &Signed<Descriptor>,
) -> Result<u64> {
    lab.call(
        &lab.wallet(actor)?,
        "discovery",
        Pattern::Command,
        &(expected, descriptor.clone()),
        |s, c, (previous, d)| Discovery::at(&lab.providers, s.credential()).publish(c, previous, d),
    )
}

fn listings(lab: &Lab) -> Result<Vec<Signed<Descriptor>>> {
    lab.call(
        &lab.wallet("observer")?,
        "discovery",
        Pattern::Query,
        &"file-inspection/1".to_owned(),
        |s, c, profile| Discovery::at(&lab.providers, s.credential()).find(c, &profile),
    )
}

#[when("the runner publishes that descriptor to a discovery provider")]
fn list(w: &mut World) -> Result<()> {
    let descriptor = w.optional.descriptor.as_ref().unwrap();
    assert_eq!(publish_listing(w.lab()?, "runner", 0, descriptor)?, 1);
    Ok(())
}
#[then("a search for its function profile returns the original signed descriptor")]
fn search(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let list = listings(lab)?;
    assert_eq!(list, vec![w.optional.descriptor.clone().unwrap()]);
    list[0].verify(lab.attachment.role("runner")?)
}

#[when("the runner replaces the listing and the discovery provider restarts")]
fn replace_listing(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let replacement = lab.wallet("runner")?.sign(Descriptor {
        profile: "file-inspection/1".into(),
        description: "Night shift".into(),
    })?;
    assert_eq!(publish_listing(lab, "runner", 1, &replacement)?, 2);
    assert_eq!(listings(lab)?, [replacement]);
    w.lab = Some(Lab::open(&lab.path)?);
    Ok(())
}

#[then("concurrent retries of the first listing leave the replacement visible")]
fn retry_listing(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let first = w.optional.descriptor.as_ref().unwrap();
    let replacement = listings(lab)?;
    assert_eq!(replacement[0].body.description, "Night shift");
    assert_eq!(
        super::history::concurrent_retries(|| publish_listing(lab, "runner", 0, first))?,
        [1, 1]
    );
    assert!(publish_listing(lab, "observer", 0, first).is_err());
    for (expected, descriptor) in [(0, &replacement[0]), (4, first)] {
        assert!(
            publish_listing(lab, "runner", expected, descriptor)
                .unwrap_err()
                .to_string()
                .contains("listing revision conflict")
        );
    }
    assert_eq!(listings(lab)?, replacement);
    let stream = super::history::provider_stream(w, "discovery", "discovery")?;
    assert_eq!(super::history::revisions(&stream)?, 2);
    Ok(())
}

#[then("the runner can deliberately restore the original listing")]
fn restore_listing(w: &mut World) -> Result<()> {
    let first = w.optional.descriptor.as_ref().unwrap();
    assert_eq!(publish_listing(w.lab()?, "runner", 2, first)?, 3);
    search(w)
}
#[then("finding the listing grants the observer no circuit")]
fn still_private(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert!(
        lab.session(
            &lab.wallet("observer")?,
            &lab.wallet("runner")?,
            "file-inspection/1",
            |_| Ok(())
        )
        .is_err()
    );
    Ok(())
}

#[given("a reader's signed acknowledgment of a particular file")]
fn acknowledgment(w: &mut World) -> Result<()> {
    orders::prepare(w, false)?;
    orders::accept(w)?;
    orders::complete(w)?;
    let job = w.orders.job.as_ref().unwrap();
    w.optional.pickup = Some(Pickup::after_reading(
        &w.lab()?.wallet("reader")?,
        job.result.as_ref().unwrap(),
        &job.bytes,
    )?);
    Ok(())
}
#[when("two relying parties review it using different recognition policies")]
fn rely(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let receipt = w.optional.pickup.as_ref().unwrap();
    w.optional.references = vec![
        reputation_reference(receipt, &[lab.attachment.role("reader")?])?,
        reputation_reference(receipt, &[lab.attachment.role("jo")?])?,
    ];
    Ok(())
}
#[then("only the party recognizing the reader credits that pickup")]
fn credited(w: &mut World) {
    assert!(w.optional.references[0].is_some());
    assert!(w.optional.references[1].is_none());
}
#[then("the reference still identifies the reader and the observed output")]
fn provenance(w: &mut World) -> Result<()> {
    let r = w.optional.references[0].as_ref().unwrap();
    r.verify(w.lab()?.attachment.role("reader")?)?;
    assert_eq!(
        r.body.observed,
        w.orders
            .job
            .as_ref()
            .unwrap()
            .result
            .as_ref()
            .unwrap()
            .body
            .output
    );
    Ok(())
}

#[given("coverage for one reservation with an indemnity limit of 15 credits")]
fn covered(w: &mut World) -> Result<()> {
    orders::prepare(w, false)?;
    let lab = w.lab()?;
    let funds = w.orders.job.as_ref().unwrap().reserve(lab)?;
    w.optional.policy = Some(lab.wallet("insurer")?.sign(Policy {
        reservation: funds.reference()?,
        assessor: lab.attachment.role("arbiter")?,
        beneficiary: funds.body.payer.id,
        cap: 15,
    })?);
    Ok(())
}
#[when("the named assessor records a covered loss of 20 credits")]
fn loss(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let policy = w.optional.policy.as_ref().unwrap();
    let claim = lab.wallet("arbiter")?.sign(Loss {
        reservation: policy.body.reservation,
        credits: 20,
    })?;
    w.optional.indemnity = Some(assess_loss(&lab.wallet("insurer")?, policy, &claim)?);
    w.optional.loss = Some(claim);
    Ok(())
}
#[then("the insurer recognizes an indemnity of 15 credits for that reservation")]
fn paid_loss(w: &mut World) -> Result<()> {
    let result = w.optional.indemnity.as_ref().unwrap();
    result.verify(w.lab()?.attachment.role("insurer")?)?;
    assert_eq!(result.body.credits, 15);
    assert_eq!(
        result.body.policy,
        w.optional.policy.as_ref().unwrap().reference()?
    );
    Ok(())
}
#[then("another assessor cannot trigger the policy")]
fn wrong_assessor(w: &mut World) -> Result<()> {
    let different = Wallet::new()?.sign(w.optional.loss.as_ref().unwrap().body.clone())?;
    assert!(
        assess_loss(
            &w.lab()?.wallet("insurer")?,
            w.optional.policy.as_ref().unwrap(),
            &different
        )
        .is_err()
    );
    Ok(())
}

#[given("an explicitly authorized relay with room for one message")]
fn route(w: &mut World) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let c = lab.ncs()?.establish(
        &lab.directory()?,
        &lab.wallet("mira")?,
        &lab.wallet("calculator")?,
        "addition/1",
    )?;
    w.optional.circuit = Some(c);
    w.optional.route = Some(Id::new()?);
    w.optional.id = Some(Id::new()?);
    Ok(())
}
#[when("it accepts a circuit frame while delivery is delayed")]
fn enqueue(w: &mut World) -> Result<()> {
    let request = w
        .optional
        .circuit
        .as_mut()
        .unwrap()
        .request(Pattern::Query, &(19i64, 23i64))?;
    let lab = w.lab()?;
    let route = w.optional.route.unwrap();
    let id = w.optional.id.unwrap();
    let add = |id| {
        lab.call(
            &lab.wallet("mira")?,
            "relay",
            Pattern::Command,
            &(id, request.clone()),
            |s, c, (m, frame)| {
                Relay::at(
                    &lab.providers,
                    s,
                    route,
                    lab.attachment.role("mira")?,
                    lab.attachment.role("calculator")?,
                    2048,
                )
                .enqueue(c, m, frame)
            },
        )
    };
    let admission = add(id)?;
    assert!(
        add(Id::new()?)
            .unwrap_err()
            .to_string()
            .contains("queue full")
    );
    assert_eq!(admission, add(id)?);
    w.optional.admission = Some(admission);
    Ok(())
}
#[then("its queue receipt records admission and the service has processed zero requests")]
fn admitted(w: &mut World) -> Result<()> {
    let receipt = w.optional.admission.as_ref().unwrap();
    receipt.verify(w.lab()?.attachment.role("relay")?)?;
    assert_eq!(Some(receipt.body.message), w.optional.id);
    assert_eq!(w.optional.processed, 0);
    Ok(())
}
#[then("delivery through the relay yields the same authenticated response as direct delivery")]
fn delivered(w: &mut World) -> Result<()> {
    let id = w.optional.id.unwrap();
    let route = w.optional.route.unwrap();
    let lab = w.lab()?;
    let sender = lab.wallet("mira")?;
    let receiver = lab.wallet("calculator")?;
    let direct = lab.add(&sender, 19, 23)?;
    let bytes = lab.call(&receiver, "relay", Pattern::Query, &id, |s, c, id| {
        Relay::at(
            &lab.providers,
            s,
            route,
            sender.credential(),
            receiver.credential(),
            2048,
        )
        .pull(c, id)
    })?;
    let c = w.optional.circuit.as_mut().unwrap();
    let mut processed = 0;
    let reply = c.dispatch(&bytes, |ctx, (a, b): (i64, i64)| {
        ctx.for_service(receiver.credential(), Pattern::Query)?;
        processed += 1;
        Ok(a + b)
    })?;
    assert_eq!(c.response::<i64>(Pattern::Query, &reply)?, direct);
    w.optional.processed = processed;
    let lab = w.lab()?;
    lab.call(&receiver, "relay", Pattern::Command, &id, |s, c, id| {
        Relay::at(
            &lab.providers,
            s,
            route,
            sender.credential(),
            receiver.credential(),
            2048,
        )
        .acknowledge(c, id)
    })?;
    assert_eq!(w.optional.processed, 1);
    Ok(())
}

#[given("a reader subscribed to a collection after the first revision")]
fn subscribe(w: &mut World) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let root = Address::of(b"edition one");
    orders::publish_edition(lab, 1, None, root)?;
    let first = lab.call(
        &lab.wallet("reader")?,
        "collection",
        Pattern::Subscribe,
        &0u64,
        |s, c, n| {
            Collection::at(
                &lab.providers,
                lab.attachment.role("network")?,
                s.credential(),
                lab.attachment.role("mira")?,
                lab.attachment.collection,
            )
            .since(c, n)
        },
    )?;
    assert_eq!(first.len(), 1);
    w.optional.cursor = first[0].body.revision;
    w.optional.first = first.into_iter().next();
    Ok(())
}
#[when("the publisher advances the collection twice")]
fn publish(w: &mut World) -> Result<()> {
    let first = w.optional.first.as_ref().unwrap().body.root;
    let second = Address::of(b"edition two");
    let third = Address::of(b"edition three");
    orders::publish_edition(w.lab()?, 2, Some(first), second)?;
    orders::publish_edition(w.lab()?, 3, Some(second), third)?;
    w.optional.new_roots = vec![second, third];
    Ok(())
}
#[then("the reader receives the two later editions in revision order")]
fn observe(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let list = lab.call(
        &lab.wallet("reader")?,
        "collection",
        Pattern::Subscribe,
        &w.optional.cursor,
        |s, c, n| {
            Collection::at(
                &lab.providers,
                lab.attachment.role("network")?,
                s.credential(),
                lab.attachment.role("mira")?,
                lab.attachment.collection,
            )
            .since(c, n)
        },
    )?;
    assert_eq!(
        list.iter().map(|e| e.body.root).collect::<Vec<_>>(),
        w.optional.new_roots
    );
    assert_eq!(
        list.iter().map(|e| e.body.revision).collect::<Vec<_>>(),
        [2, 3]
    );
    Ok(())
}
#[then("a pinned reference still identifies the first edition")]
fn pinned(w: &mut World) -> Result<()> {
    let e = w.optional.first.as_ref().unwrap();
    e.verify(w.lab()?.attachment.role("mira")?)?;
    assert_eq!(e.body.root, Address::of(b"edition one"));
    Ok(())
}
