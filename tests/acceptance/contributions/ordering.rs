use super::*;
use crate::resource_operators::SECOND;

#[given("Mira brings the activity and weather logs independently to index 41")]
fn advance(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let original = t.policy.clone();
    let weather = define(ops, "weather", &original)?;
    t.weather = Some(weather);
    for (route, initial) in [(t.route, 3), (weather, 1)] {
        let mut admin = open(ops, &ops.mira, route, &["ChangePolicy"])?;
        let mut policy = original.clone();
        let noop = change(
            ops,
            route,
            Action::Policy {
                expected: 1,
                policy: policy.clone(),
            },
        )?;
        let unchanged = apply(&mut admin, &noop)?;
        assert_eq!(unchanged.body.index, initial);
        for index in (initial + 1)..=41 {
            policy.capacity += 1;
            let edit = change(
                ops,
                route,
                Action::Policy {
                    expected: index - initial,
                    policy: policy.clone(),
                },
            )?;
            let result = apply(&mut admin, &edit)?;
            assert_eq!(result.body.index, index);
            assert_eq!(result.body.policy_revision, index - initial + 1);
        }
        assert_eq!(apply(&mut admin, &noop)?, unchanged);
        let stale = change(ops, route, noop.body.action)?;
        refused(apply(&mut admin, &stale));
        assert_eq!(page(ops, route, 0)?.head, 41);
        if route == t.route {
            assert_eq!(page(ops, weather, 0)?.head, 1);
            t.policy = policy;
        }
    }
    Ok(())
}

#[when("the writers race to append to activity and both replies disappear")]
fn append_race(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    t.prepare(ops, 0, 1)?;
    t.prepare(ops, 1, 1)?;
    let a = retry::Wire::open(ops, &t.writers[0].actor, t.route)?;
    let b = retry::Wire::open(ops, &t.writers[1].actor, t.route)?;
    let first = saved(ops, 0, 1)?;
    let second = saved(ops, 1, 1)?;
    let (ra, rb) = race(|| a.lose(first), || b.lose(second));
    ra?;
    rb
}

#[then("they recover commits 42 and 43 without advancing either log")]
fn order(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let p = page(ops, t.route, 41)?;
    assert_eq!(p.head, 43);
    assert_eq!(p.entries.len(), 2);
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    for (position, entry) in p.entries.iter().enumerate() {
        assert_eq!(entry.index, 42 + position as u64);
        let i = usize::from(entry.batch != saved(ops, 0, 1)?);
        let receipt = append(&mut t.writer(ops, i)?, &saved(ops, i, 1)?)?;
        assert_eq!(receipt, entry.receipt);
    }
    assert_ne!(p.entries[0].batch, p.entries[1].batch);
    assert_eq!(page(ops, t.route, 41)?, p);
    assert_eq!(page(ops, t.weather.unwrap(), 0)?.head, 41);
    Ok(())
}

#[when("two instructions race to freeze weather at 41")]
fn freeze(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let route = t.weather.unwrap();
    let mut a = open(ops, &ops.mira, route, &["FreezeLog"])?;
    let mut b = open(ops, &ops.mira, route, &["FreezeLog"])?;
    let freeze = |destination| {
        change(
            ops,
            route,
            Action::Freeze {
                expected: 41,
                destination,
            },
        )
    };
    let first = freeze(None)?;
    let second = freeze(Some(ops.locator(SECOND)))?;
    let (ra, rb) = race(|| apply(&mut a, &first), || apply(&mut b, &second));
    let (winner, decision, loser) = match (ra, rb) {
        (Ok(d), Err(e)) => (first, d, e),
        (Err(e), Ok(d)) => (second, d, e),
        other => anyhow::bail!("expected exactly one freeze: {other:?}"),
    };
    assert!(refused(Err::<(), _>(loser)).contains("stale"));
    store::save(&ops.root.join("frozen"), &(winner, decision))
}

#[then("one freezes at 42 and changing its precondition conflicts")]
fn frozen(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let (mut winner, decision): (Signed<Change>, Signed<Decision>) =
        store::load(&ops.root.join("frozen"))?;
    assert_eq!(decision.body.index, 42);
    let route = t.weather.unwrap();
    let mut admin = open(ops, &ops.mira, route, &["FreezeLog"])?;
    assert_eq!(apply(&mut admin, &winner)?, decision);
    let Action::Freeze { expected, .. } = &mut winner.body.action else {
        unreachable!()
    };
    *expected = 42;
    assert!(refused(apply(&mut admin, &ops.mira.sign(winner.body)?)).contains("conflict"));
    assert_eq!(page(ops, route, 0)?.head, 42);
    assert_eq!(page(ops, t.route, 41)?.head, 43);
    Ok(())
}
