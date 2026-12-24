use super::*;
use std::{
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};
use transport::endpoint::{Input, RoutedChannel};
use trust_network::{
    Channel, ConnectionMethod, Opening, Statement,
    resources::{Content, Query, Target},
};

// Arm only after the welcome and circuit limit. Consume one complete encrypted
// reply, then present EOF before any byte of the reply reaches Channel.
struct InputFilter {
    input: Input,
    discard: Arc<AtomicBool>,
}

impl Read for InputFilter {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.discard.load(SeqCst) {
            let packet = transport::packet(&mut self.input).map_err(io::Error::other)?;
            if packet.is_some() {
                self.discard.store(false, SeqCst);
            }
            return Ok(0);
        }
        self.input.read(buffer)
    }
}

pub(super) struct Wire {
    pub(super) channel: RoutedChannel,
    discard: Arc<AtomicBool>,
}

impl Wire {
    pub(super) fn open(ops: &Operators, actor: &Wallet, route: Route) -> Result<Self> {
        let locator = ops.locator(FIRST);
        assert_eq!(locator.ids, route.provider);
        let (input, output) = transport::routes::Policy::Local(&[])
            .open(
                locator.ids,
                profiles::CONTRIBUTIONS,
                &ConnectionMethod::decode(&locator.access_point)?,
                ops.authority.delivery(),
            )?
            .split();
        let opening = Opening::restricted(
            ops.authority.issuer,
            actor,
            route.provider,
            profiles::CONTRIBUTIONS,
        )?;
        let discard = Arc::new(AtomicBool::new(false));
        let channel = Channel::limited(
            Box::new(InputFilter {
                input,
                discard: discard.clone(),
            }) as Input,
            output,
            opening,
            &limit(route.collection, &["Append"])?,
        )?;
        Ok(Self { channel, discard })
    }

    pub(super) fn lose(mut self, batch: Signed<Batch>) -> Result<()> {
        self.discard.store(true, SeqCst);
        let request = Request::Append(Box::new(batch));
        let e = self
            .channel
            .call::<_, Reply>(request.pattern(), &request)
            .unwrap_err();
        assert_eq!(
            e.downcast::<io::Error>()?.kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert!(!self.discard.load(SeqCst));
        Ok(())
    }
}

#[when("both writers send their first observation at once with opposite clock offsets")]
fn first_pair(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    t.prepare(ops, 0, 9)?;
    t.prepare(ops, 1, 2)?;
    let mut a = t.writer(ops, 0)?;
    let mut b = t.writer(ops, 1)?;
    let first = saved(ops, 0, 1)?;
    let second = saved(ops, 1, 1)?;
    let (ra, rb) = race(|| append(&mut a, &first), || append(&mut b, &second));
    let results = [ra?, rb?];
    let p = page(ops, t.route, 0)?;
    assert_eq!(p.head, 5);
    assert_eq!(p.entries.len(), 2);
    for (position, e) in p.entries.iter().enumerate() {
        assert_eq!(e.index, 4 + position as u64);
        assert!(results.contains(&e.receipt));
    }
    assert_ne!(p.entries[0].receipt, p.entries[1].receipt);
    t.before = p.entries;
    Ok(())
}

#[then("each gets its own receipt and neither can inspect or edit the other's contribution")]
fn narrow(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let collection = t.route.collection;
    for (i, writer) in t.writers.iter().enumerate() {
        let other = saved(ops, 1 - i, 1)?;
        let mut reader = open(ops, &writer.actor, t.route, &["History"])?;
        refused(reader.call(history(t.route, 0)));
        refused(append(&mut t.writer(ops, i)?, &other));
        let mut ordinary = ops.authority.open_collection(&writer.actor, collection)?;
        let mut client = ordinary.client();
        let record = &other.body.records[0].body;
        refused(client.read(record.item, private::SCHEMA));
        refused(client.snapshot(Target::Collection(collection)));
        refused(client.list(Query {
            collection,
            schema: None,
            after: None,
            linked_to: None,
            limit: 1,
        }));
        for content in [record.content.clone(), Content::Removed] {
            let edit = ops.mira.sign(trust_network::resources::Record {
                revision: 2,
                content,
                ..record.clone()
            })?;
            refused(client.submit(t.route.assignment, edit));
        }
        private::decrypt(&t.writers[1 - i].key, record, Observation::SCHEMA)?;
        assert!(private::decrypt(&writer.key, record, Observation::SCHEMA).is_err());
    }
    let mut owner = Wire::open(ops, &ops.mira, t.route)?;
    let request = history(t.route, 0);
    assert_eq!(
        refused(owner.channel.call::<_, Reply>(request.pattern(), &request)),
        "outside circuit limit"
    );
    assert_eq!(page(ops, t.route, 0)?.entries, t.before);
    Ok(())
}

#[then("the second writer cannot exceed its byte or rate allowance")]
fn budget(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let mut b = t.writer(ops, 1)?;
    let second = saved(ops, 1, 2)?;
    let mut large = second.body.clone();
    let item = Batch::item(t.route, large.stream, 2, 1)?;
    let extra = private::encrypt(&t.writers[1].key, 1, item, 0, t.inner, &[0; 8192])?;
    large.records.push(ops.mira.sign(extra)?);
    assert_eq!(
        refused(append(&mut b, &ops.mira.sign(large)?)),
        "writer byte limit"
    );
    assert_eq!(refused(append(&mut b, &second)), "writer rate limit");
    assert_eq!(page(ops, t.route, 0)?.entries, t.before);
    Ok(())
}

#[when("the first writer confirms through batch 6 and loses the answer to batch 7")]
fn lost(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let mut a = t.writer(ops, 0)?;
    let mut confirmed = vec![];
    for sequence in 1..=6 {
        confirmed.push(append(&mut a, &saved(ops, 0, sequence)?)?);
    }
    store::save(&ops.root.join("confirmed"), &confirmed)?;
    Wire::open(ops, &t.writers[0].actor, t.route)?.lose(saved(ops, 0, 7)?)
}

#[when("the provider restarts and accepts batch 8")]
fn eight(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let prefix: Vec<Signed<Receipt>> = store::load(&ops.root.join("confirmed"))?;
    assert_eq!(prefix.len(), 6);
    for (n, receipt) in prefix.iter().enumerate() {
        assert_eq!(
            receipt.body.batch,
            saved(ops, 0, n as u64 + 1)?.reference()?
        );
    }
    let seventh = page(ops, t.route, 10)?;
    assert_eq!(seventh.entries.len(), 1);
    assert_eq!(seventh.entries[0].batch, saved(ops, 0, 7)?);
    t.before = seventh.entries;
    let eighth = append(&mut t.writer(ops, 0)?, &saved(ops, 0, 8)?)?;
    assert_eq!(page(ops, t.route, 11)?.entries[0].receipt, eighth);
    Ok(())
}

#[then("two concurrent retries recover the original receipt for batch 7")]
fn recover(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let mut a = t.writer(ops, 0)?;
    let mut b = t.writer(ops, 0)?;
    let seventh = saved(ops, 0, 7)?;
    let (ra, rb) = race(|| append(&mut a, &seventh), || append(&mut b, &seventh));
    assert_eq!(ra?, t.before[0].receipt);
    assert_eq!(rb?, t.before[0].receipt);
    let after = page(ops, t.route, 10)?;
    assert_eq!(after.head, 12);
    assert_eq!(after.entries.len(), 2);
    assert_eq!(after.entries[0], t.before[0]);
    Ok(())
}

#[then("changing one member conflicts and batch 9 finds the log full")]
fn conflict(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let mut a = t.writer(ops, 0)?;
    let mut batch = saved(ops, 0, 7)?.body;
    let record = &mut batch.records[1];
    let Content::Value(value) = &mut record.body.content else {
        unreachable!()
    };
    *value.last_mut().unwrap() ^= 1;
    *record = ops.mira.sign(record.body.clone())?;
    assert!(refused(append(&mut a, &ops.mira.sign(batch)?)).contains("conflict"));
    assert!(refused(append(&mut a, &saved(ops, 0, 9)?)).contains("full"));
    t.before = read_all(ops, t)?;
    Ok(())
}

fn read_all(ops: &Operators, t: &Trial) -> Result<Vec<Entry>> {
    let mut entries = vec![];
    let mut after = 3;
    while after < 12 {
        let page = page(ops, t.route, after)?;
        assert_eq!(page.head, 12);
        ensure!(!page.entries.is_empty(), "incomplete replay");
        for e in page.entries {
            after += 1;
            assert_eq!(e.index, after);
            entries.push(e);
        }
    }
    Ok(entries)
}

#[then("Mira recovers both streams in the same order after another restart")]
fn replay(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let entries = read_all(ops, t)?;
    assert_eq!(entries, t.before);
    let recipient = crypto::EphemeralKey::from_seed(&t.recovery)?;
    for (i, writer) in t.writers.iter().enumerate() {
        let key = recipient.receive(&writer.backup)?;
        let signer = ContributionSigner::new(
            &ops.mira,
            t.route.pin(ops.network.credential())?,
            &t.policy,
            &writer.approval,
            writer.actor.credential(),
            t.inner,
            &key,
        )?;
        let stream = saved(ops, i, 1)?.body.stream;
        let mut seen = 0;
        for e in entries.iter().filter(|e| e.batch.body.stream == stream) {
            seen += 1;
            assert_eq!(e.batch, saved(ops, i, seen)?);
            assert_eq!(signer.open(&e.batch)?, t.values(i, seen)?);
        }
        assert_eq!(seen, if i == 0 { 8 } else { 1 });
    }
    Ok(())
}
