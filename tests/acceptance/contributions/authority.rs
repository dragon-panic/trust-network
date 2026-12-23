use super::*;
use directory::{ChangeProof, KeyChange};
use trust_network::resources::Definition;

#[when("the writers try the wrong caller, a delegate signature, a gap and a malformed member")]
fn invalid(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    t.prepare(ops, 0, 4)?;
    let first = saved(ops, 0, 1)?;
    let mut a = t.writer(ops, 0)?;
    let mut b = t.writer(ops, 1)?;
    assert_eq!(refused(append(&mut b, &first)), "writer not authorized");
    let delegate = &t.writers[0].actor;
    let mut body = first.body.clone();
    body.records[0] = delegate.sign(body.records[0].body.clone())?;
    assert!(refused(append(&mut a, &delegate.sign(body.clone())?)).contains("unrecognized signer"));
    assert!(refused(append(&mut a, &ops.mira.sign(body)?)).contains("unrecognized signer"));
    assert_eq!(refused(append(&mut a, &saved(ops, 0, 2)?)), "sequence gap");
    let mut malformed = first.body;
    malformed.records.push(malformed.records[0].clone());
    refused(append(&mut a, &ops.mira.sign(malformed)?));
    let collection = t.route.collection;
    let mut owner = ops.authority.open_collection(&ops.mira, collection)?;
    refused(owner.client().define(Definition {
        collection,
        metadata: Default::default(),
        schemas: vec![private::SCHEMA.into()],
    }));
    assert_eq!(page(ops, t.route, 0)?.head, 3);
    Ok(())
}

#[then("only the approved caller and exact batch consume sequence 1")]
fn admit(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let first = saved(ops, 0, 1)?;
    let mut a = t.writer(ops, 0)?;
    let receipt = append(&mut a, &first)?;
    assert_eq!(append(&mut a, &first)?, receipt);
    let p = page(ops, t.route, 0)?;
    assert_eq!(p.head, 4);
    assert_eq!(
        p.entries,
        [Entry {
            accepted_at: p.entries[0].accepted_at,
            index: 4,
            batch: first,
            receipt
        }]
    );
    Ok(())
}

#[when("Mira and the first writer rotate their keys")]
fn rotate(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let producer = &mut t.writers[0].actor;
    let previous = ops.authority.resolve(producer.id())?;
    let next = Wallet::for_id(producer.id())?;
    let rotation = KeyChange {
        network: ops.network.id(),
        previous: previous.credential,
        next: next.credential(),
        expected_revision: previous.credential_revision,
    };
    ops.directory.change(
        &ops.network,
        ChangeProof {
            approval: producer.sign(rotation.clone())?,
            possession: next.sign(rotation)?,
        },
    )?;
    assert!(open(ops, producer, t.route, &["Append"]).is_err());
    *producer = next;
    ops.rotate_mira()?;
    Ok(())
}

// The producer evidence is already sealed. Mira reviews the queued records
// and signs each exact ciphertext again under her new credential.
fn renewed(ops: &Operators, sequence: u64) -> Result<Signed<Batch>> {
    let mut body = saved(ops, 0, sequence)?.body;
    for record in &mut body.records {
        *record = ops.mira.sign(record.body.clone())?;
    }
    let signed = ops.mira.sign(body)?;
    store::install_or_compare(
        &ops.root.join(format!("renewed-{sequence}")),
        &serde_json::to_vec(&signed)?,
    )?;
    Ok(signed)
}

#[then("the live grant still works with current credentials")]
fn current(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let mut a = t.writer(ops, 0)?;
    let old = saved(ops, 0, 2)?;
    assert!(refused(append(&mut a, &old)).contains("unrecognized signer"));
    let partial = ops.mira.sign(old.body)?;
    assert!(refused(append(&mut a, &partial)).contains("unrecognized signer"));
    append(&mut a, &renewed(ops, 2)?)?;
    let p = page(ops, t.route, 0)?;
    assert_eq!(p.head, 5);
    assert_eq!(p.entries[0].batch, saved(ops, 0, 1)?);
    assert_eq!(p.entries[1].batch.issuer, ops.mira.credential());
    Ok(())
}

#[when("the first writer races a signed append against Mira withdrawing its grant")]
fn withdraw(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let third = renewed(ops, 3)?;
    let fourth = renewed(ops, 4)?;
    let close = change(ops, t.route, Action::Withdraw(third.body.grant))?;
    let mut a = t.writer(ops, 0)?;
    let mut owner = open(ops, &ops.mira, t.route, &["WithdrawStream"])?;
    let (result, withdrawal) = race(|| append(&mut a, &third), || apply(&mut owner, &close));
    let decision = withdrawal?;
    assert_eq!(apply(&mut owner, &close)?, decision);
    let p = page(ops, t.route, 0)?;
    assert_eq!(p.head, decision.body.index);
    if let Ok(receipt) = result {
        assert_eq!(p.head, 7);
        assert_eq!(
            p.entries[2],
            Entry {
                accepted_at: p.entries[2].accepted_at,
                index: 6,
                batch: third,
                receipt
            }
        );
    } else {
        assert_eq!(refused(result), "writer not authorized");
        assert_eq!(p.head, 6);
        assert_eq!(p.entries.len(), 2);
    }
    assert_eq!(refused(append(&mut a, &fourth)), "writer not authorized");
    assert_eq!(
        refused(append(&mut a, &renewed(ops, 2)?)),
        "writer not authorized"
    );
    t.before = p.entries;
    Ok(())
}

#[then("the committed order settles the race and the open circuit loses all append rights")]
fn result(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let p = page(ops, t.route, 0)?;
    assert_eq!(p.entries, t.before);
    assert_eq!(p.head, 4 + p.entries.len() as u64);
    Ok(())
}

#[then("a fresh grant cannot reopen that stream after restart")]
fn closed(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let approval = approve(
        ops,
        &t.writers[0].actor,
        t.route,
        Terms {
            stream: saved(ops, 0, 1)?.body.stream,
            bytes: 65536,
            per_minute: 6,
        },
    )?;
    let mut owner = open(ops, &ops.mira, t.route, &["GrantStream"])?;
    assert_eq!(
        refused(apply(&mut owner, &approval)),
        "stream or issuance already used"
    );
    assert_eq!(
        refused(append(&mut t.writer(ops, 0)?, &renewed(ops, 2)?)),
        "writer not authorized"
    );
    result(w)
}
