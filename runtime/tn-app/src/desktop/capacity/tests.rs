use super::*;

#[test]
fn pressure_limits_new_work_and_resume_drops_priority_and_unused_time() {
    assert_eq!(slots(Some(64 * 1024), 2), 2);
    assert_eq!(slots(Some(96 * 1024), 2), 3);
    assert_eq!(slots(None, 2), MAX_PAGES);
    let mut c = Capacity::default();
    let id = Address::of(b"notes");
    let owner = Owner {
        release: id.to_string(),
        instance: 8,
        persona: "Mira".into(),
        context: "home".into(),
    };
    c.admit(id, owner).unwrap();
    let lease = c.accounts[&id].lease;
    c.favored = Some((id, Duration::ZERO));
    c.advance_to(Duration::ZERO);
    assert_eq!(c.pool.report(lease).unwrap().weight, 2);
    c.low = true;
    c.advance_to(Duration::ZERO);
    assert_eq!(c.pool.report(lease).unwrap().grant.cpu_us, 40_000);
    assert!(!c.background());
    c.pool.record_cpu(lease, 45_000).unwrap();
    assert_eq!(c.pool.report(lease).unwrap().pressure.cpu_us, 5000);
    c.low = false;
    c.advance_to(Duration::from_secs(120));
    let report = c.pool.report(lease).unwrap();
    assert_eq!(
        (report.weight, report.used.cpu_us, report.grant.cpu_us),
        (1, 0, 0)
    );
    c.pool.request(lease, cpu(FULL)).unwrap();
    assert_eq!(c.pool.report(lease).unwrap().grant.cpu_us, 80_000);
    c.new_context();
    assert!(c.pool.report(lease).is_none());
}

#[test]
fn a_reopened_installation_keeps_the_debit_even_when_the_delivery_reply_was_lost()
-> anyhow::Result<()> {
    use crate::storage::Installation;
    use app_runtime::resources::{Refusal, quotas::*};
    use trust_network::Id;

    let dir = std::env::temp_dir().join(format!("tn-allocation-{}", Id::new()?));
    let network = crypto::Wallet::new()?.credential();
    let persona = Id::new()?;
    let owner = Owner {
        release: "game".into(),
        instance: 1,
        persona: persona.to_string(),
        context: "home".into(),
    };
    let cap = Budget {
        network: 10,
        ..Budget::default()
    };
    let mode = Mode {
        minimum: cap,
        preferred: cap,
        maximum: cap,
    };
    let debit = |interval, bytes| -> anyhow::Result<_> {
        // Reopen the store with a fresh pool on each call.
        let store = Installation::open(&dir)?;
        let space = store.scope(network, persona, "delivery trial")?;
        let _lock = space.lock()?;
        let mut usage = space
            .load::<TransferUsage>("agreement")?
            .unwrap_or_default();
        let mut pool = Pool::new(cap);
        pool.advance(interval, cap);
        let lease = pool.admit(owner.clone(), &[mode], 1, 1)?;
        let result = usage.reserve(
            &mut pool,
            lease,
            TransferLimits {
                bytes_per_interval: 10,
                burst: 0,
                total: 12,
            },
            Delivery {
                bytes,
                background: false,
                paid: false,
            },
            Approvals {
                delivery: true,
                ..Approvals::default()
            },
            |next| space.save("agreement", next).map_err(|_| Refusal::Invalid),
        );
        Ok((result, usage.consumed))
    };
    assert_eq!(debit(1, 10)?, (Ok(()), 10));
    assert_eq!(debit(1, 1)?, (Err(Refusal::Rate), 10));
    assert_eq!(debit(2, 2)?, (Ok(()), 12));
    assert!(matches!(debit(3, 1)?, (Err(Refusal::Capacity(_)), 12)));
    fs::remove_dir_all(dir)?;
    Ok(())
}
