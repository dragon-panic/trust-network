use super::*;

fn owner(release: &str) -> Owner {
    Owner {
        release: release.to_owned(),
        instance: 1,
        persona: "Mira".to_owned(),
        context: "Personal".to_owned(),
    }
}

fn fixed(minimum: Budget) -> Mode {
    Mode {
        minimum,
        preferred: minimum,
        maximum: minimum,
    }
}

fn cpu(ms: u64) -> Budget {
    Budget {
        cpu_us: ms * 1000,
        ..Budget::default()
    }
}

fn memory(mib: u64) -> Budget {
    Budget {
        memory: mib << 20,
        ..Budget::default()
    }
}

#[test]
fn the_desktop_meets_floors_then_lends_cpu_across_releases() {
    let mut pool = Pool::new(Budget::available(cpu(140), cpu(120), cpu(130), cpu(20)));
    let mode = Mode {
        minimum: cpu(20),
        ..fixed(cpu(100))
    };
    let editor = pool.admit(owner("editor"), &[mode], 2, 10).unwrap();
    let game = pool.admit(owner("game"), &[mode], 1, 10).unwrap();
    let split = |pool: &Pool| [editor, game].map(|l| pool.report(l).unwrap().grant);
    assert_eq!(split(&pool), [cpu(60), cpu(40)]);
    for instance in 2..=11 {
        let window = Owner {
            instance,
            ..owner("game")
        };
        assert_eq!(pool.admit(window, &[mode], 1, 10), Err(Refusal::Duplicate));
        pool.charge(game, cpu(4)).unwrap();
    }
    assert_eq!(pool.report(game).unwrap().used, cpu(40));
    assert!(pool.charge(game, cpu(1)).is_err());
    pool.request(game, cpu(0)).unwrap();
    assert_eq!(split(&pool), [cpu(60), cpu(0)]); // already consumed
    pool.advance(1, cpu(100));
    assert_eq!(split(&pool), [cpu(100), cpu(0)]);
    pool.request(game, cpu(100)).unwrap();
    pool.advance(2, cpu(100));
    assert_eq!(split(&pool), [cpu(60), cpu(40)]);
    pool.advance(3, cpu(30));
    assert_eq!(split(&pool), [cpu(15), cpu(15)]);
    for lease in [editor, game] {
        let report = pool.report(lease).unwrap();
        assert_eq!(report.reservation, cpu(20));
        assert_eq!(report.shortfall, cpu(5));
    }
    assert!(pool.admit(owner("third"), &[fixed(cpu(1))], 8, 1).is_err());
}

#[test]
fn ceilings_are_applied_before_redistributing_and_priority_stays_with_the_host() {
    let mut pool = Pool::new(cpu(100));
    let a = pool
        .admit(
            owner("a"),
            &[Mode {
                minimum: cpu(10),
                ..fixed(cpu(40))
            }],
            4,
            5,
        )
        .unwrap();
    let b = pool
        .admit(
            owner("b"),
            &[Mode {
                minimum: cpu(10),
                ..fixed(cpu(100))
            }],
            1,
            5,
        )
        .unwrap();
    for _ in 0..8 {
        pool.request(a, cpu(500)).unwrap();
    }
    assert_eq!(pool.request(a, cpu(0)), Err(Refusal::Rate));
    assert_eq!(pool.report(a).unwrap().grant, cpu(40));
    assert_eq!(pool.report(b).unwrap().grant, cpu(60));
    pool.weight(b, 12).unwrap();
    assert_eq!(pool.report(a).unwrap().grant, cpu(30));
    pool.advance(1, cpu(100));
    pool.request(a, cpu(20)).unwrap();
    assert_eq!(pool.report(b).unwrap().grant, cpu(80));
}

#[test]
fn cpu_policy_stays_within_the_selected_mode_and_preserves_request_limits() {
    let mut pool = Pool::new(cpu(100));
    let mode = Mode {
        minimum: cpu(10),
        preferred: cpu(40),
        maximum: cpu(60),
    };
    let app = pool
        .admit(owner("editor"), &[fixed(cpu(120)), mode], 1, 2)
        .unwrap();
    pool.request(app, cpu(0)).unwrap();
    pool.cpu_ceiling(app, 10_000).unwrap();
    assert_eq!(pool.report(app).unwrap().grant, cpu(0));
    for invalid in [9_999, 60_001] {
        assert_eq!(pool.cpu_ceiling(app, invalid), Err(Refusal::Invalid));
    }
    assert_eq!(pool.report(app).unwrap().ceiling, cpu(10));
    for _ in 1..8 {
        pool.request(app, cpu(100)).unwrap();
    }
    assert_eq!(pool.report(app).unwrap().grant, cpu(10));
    pool.cpu_ceiling(app, 60_000).unwrap();
    assert_eq!(pool.report(app).unwrap().grant, cpu(60));
    assert_eq!(pool.request(app, cpu(0)), Err(Refusal::Rate));
    pool.advance(2, cpu(100));
    assert_eq!(pool.cpu_ceiling(app, 40_000), Err(Refusal::Stale));
}

#[test]
fn reducing_a_busy_release_lends_only_its_unspent_cpu() {
    let mut pool = Pool::new(cpu(100));
    let mode = Mode {
        minimum: cpu(10),
        ..fixed(cpu(100))
    };
    let editor = pool.admit(owner("editor"), &[mode], 1, 4).unwrap();
    let game = pool.admit(owner("game"), &[mode], 1, 4).unwrap();
    let split = |pool: &Pool| [editor, game].map(|l| pool.report(l).unwrap().grant);
    pool.record_cpu(game, 35_000).unwrap();
    pool.cpu_ceiling(game, 20_000).unwrap();
    assert_eq!(split(&pool), [cpu(65), cpu(20)]);
    let report = pool.report(game).unwrap();
    assert_eq!(report.used, cpu(35));
    assert_eq!(report.pressure, cpu(15));
    assert_eq!(pool.charge(game, cpu(1)), Err(Refusal::Capacity(cpu(1))));
    pool.advance(1, cpu(100));
    assert_eq!(split(&pool), [cpu(80), cpu(20)]);
    pool.cpu_ceiling(game, 100_000).unwrap();
    assert_eq!(split(&pool), [cpu(50), cpu(50)]);
}

#[test]
fn the_editor_cannot_use_promised_returns_or_partially_admit() {
    let mut pool = Pool::new(memory(768));
    let game = pool
        .admit(
            owner("game"),
            &[Mode {
                minimum: memory(192),
                ..fixed(memory(448))
            }],
            1,
            10,
        )
        .unwrap();
    pool.charge(game, memory(448)).unwrap();
    let offer = [fixed(memory(512)), fixed(memory(448))];
    pool.request(game, memory(192)).unwrap();
    assert_eq!(pool.report(game).unwrap().pressure, memory(256));
    assert_eq!(
        pool.admit(owner("editor"), &offer, 1, 1),
        Err(Refusal::Capacity(memory(128)))
    );
    pool.refund(game, memory(128)).unwrap();
    assert!(pool.admit(owner("editor"), &offer[..1], 1, 1).is_err());
    let editor = pool.admit(owner("editor"), &offer, 1, 1).unwrap();
    assert_eq!(pool.report(editor).unwrap().mode, 1);
    pool.charge(editor, memory(448)).unwrap();
    pool.advance(1, memory(768));
    assert!(pool.report(editor).is_none());
    assert_eq!(pool.renew(editor, 9), Err(Refusal::Stale));
    assert!(
        pool.admit(owner("film"), &[fixed(memory(1))], 1, 1)
            .is_err()
    );
    assert!(pool.release(editor));
    assert!(!pool.release(editor));
    pool.request(game, memory(448)).unwrap();
    pool.charge(game, memory(128)).unwrap();
}

#[test]
fn a_stale_reply_or_restart_cannot_buy_an_extra_turn() {
    let mut pool = Pool::new(cpu(100));
    let mode = Mode {
        minimum: cpu(1),
        ..fixed(cpu(100))
    };
    let old = pool.admit(owner("editor"), &[mode], 1, 1).unwrap();
    assert!(pool.owns(old, &owner("editor")));
    for other in [
        Owner {
            release: "rollback".into(),
            ..owner("editor")
        },
        Owner {
            instance: 2,
            ..owner("editor")
        },
        Owner {
            persona: "Jo".into(),
            ..owner("editor")
        },
        Owner {
            context: "Work".into(),
            ..owner("editor")
        },
    ] {
        assert!(!pool.owns(old, &other));
    }
    pool.renew(old, 5).unwrap();
    pool.advance(3, cpu(100));
    pool.record_cpu(old, 60_000).unwrap();
    assert_eq!(pool.refund(old, cpu(60)), Err(Refusal::Invalid));
    assert!(pool.release(old));
    let new = pool.admit(owner("editor"), &[mode], 1, 5).unwrap();
    assert!(!pool.owns(old, &owner("editor")));
    assert_ne!(new, old);
    assert!(!pool.release(old));
    assert_eq!(pool.charge(old, cpu(1)), Err(Refusal::Stale));
    pool.advance(2, cpu(200));
    assert_eq!(pool.report(new).unwrap().used, cpu(60));
    assert_eq!(pool.report(new).unwrap().grant, cpu(100));
    pool.record_cpu(new, 45_000).unwrap();
    assert_eq!(pool.report(new).unwrap().pressure, cpu(5));
    assert!(pool.charge(new, cpu(1)).is_err());
    pool.advance(4, cpu(100));
    pool.charge(new, cpu(100)).unwrap();
}

#[test]
fn exhaustion_is_atomic_and_only_consumables_reset() {
    let unit = Budget {
        cpu_us: 1,
        memory: 1,
        storage: 1,
        ipc: 1,
        pixels: 1,
        audio_us: 1,
        network: 1,
        jobs: 1,
    };
    let zero = Budget::default();
    for only in [
        Budget { cpu_us: 1, ..zero },
        Budget { memory: 1, ..zero },
        Budget { storage: 1, ..zero },
        Budget { ipc: 1, ..zero },
        Budget { pixels: 1, ..zero },
        Budget {
            audio_us: 1,
            ..zero
        },
        Budget { network: 1, ..zero },
        Budget { jobs: 1, ..zero },
    ] {
        let mut pool = Pool::new(unit);
        let lease = pool.admit(owner("busy"), &[fixed(unit)], 1, 2).unwrap();
        pool.charge(lease, only).unwrap();
        assert_eq!(pool.charge(lease, unit), Err(Refusal::Capacity(only)));
        assert_eq!(pool.report(lease).unwrap().used, only);
        pool.advance(1, unit);
        assert_eq!(pool.report(lease).unwrap().used, only.held());
    }
}

#[test]
fn simultaneous_requests_cannot_hold_the_last_slot_twice() {
    let pool = std::sync::Mutex::new(Pool::new(memory(1)));
    let start = std::sync::Barrier::new(2);
    let result = std::thread::scope(|s| {
        ["a", "b"]
            .map(|id| {
                s.spawn(|| {
                    start.wait();
                    pool.lock()
                        .unwrap()
                        .admit(owner(id), &[fixed(memory(1))], 1, 1)
                })
            })
            .map(|t| t.join().unwrap())
    });
    assert_eq!(result.iter().filter(|r| r.is_ok()).count(), 1);
    let mut pool = pool.into_inner().unwrap();
    pool.advance(1, memory(1));
    assert!(
        pool.admit(owner("third"), &[fixed(memory(1))], 1, 1)
            .is_ok()
    );
}

#[test]
fn combined_pressure_keeps_review_and_recovery_outside_the_worker_pool() {
    let active = Budget {
        memory: 100,
        ipc: 2,
        cpu_us: 100,
        ..Budget::default()
    };
    let reserve = Budget {
        memory: 10,
        ipc: 1,
        cpu_us: 10,
        ..Budget::default()
    };
    let hard = active.zip(reserve, u64::saturating_add);
    let mut pool = Pool::new(Budget::available(hard, hard, hard, reserve));
    let mode = Mode {
        minimum: Budget {
            memory: 20,
            ipc: 1,
            cpu_us: 20,
            ..Budget::default()
        },
        ..fixed(active)
    };
    let editor = pool.admit(owner("editor"), &[mode], 2, 10).unwrap();
    let game = pool.admit(owner("game"), &[mode], 1, 10).unwrap();
    for lease in [editor, game] {
        let allotted = pool.report(lease).unwrap().grant;
        pool.charge(lease, allotted).unwrap();
        assert!(pool.charge(lease, mode.minimum).is_err());
    }
    let mut pressure = Pressure::new(active);
    let low = Budget {
        memory: 40,
        ..active
    };
    for sample in [low, active, low, active] {
        pool.advance(0, pressure.sample(sample));
        assert!(pool.report(game).unwrap().pressure.memory > 0);
        assert!(pool.admit(owner("helper"), &[mode], 1, 1).is_err());
    }
    // The display still holds every guest IPC byte. Review uses a separate
    // host path. Cancelling must not activate another Save proposal.
    use crate::{Control, Effect, Frame, Input, Outcome, accepts};
    let shown = Frame {
        controls: vec![Control::Button((1, "Save".into()))],
        ..Frame::default()
    };
    let cancel = Input::Reply(Outcome::Refused("cancelled".into()));
    let mut save = Frame {
        proposal: Some(Effect::SaveText {
            previous: None,
            value: "Friday".into(),
        }),
        ..Frame::default()
    };
    assert!(accepts(&shown.controls, 1, 1, true, &cancel));
    assert!(!save.prepare(&shown, &cancel, &Default::default()));
    assert!(pool.release(game));
    let cooperative = pool.report(editor).unwrap().pressure;
    pool.refund(editor, cooperative).unwrap();
    assert_eq!(pool.report(editor).unwrap().pressure, Budget::default());
    pool.advance(1, pressure.sample(active));
    assert_eq!(pool.report(editor).unwrap().grant, active);
    assert_eq!(pool.report(editor).unwrap().used.ipc, 1);
    let activate = Input::Activate(1);
    assert!(accepts(&shown.controls, 2, 2, false, &activate));
    pool.charge(
        editor,
        Budget {
            ipc: 1,
            cpu_us: 1,
            ..Budget::default()
        },
    )
    .unwrap();
    assert!(save.prepare(&shown, &activate, &Default::default()));
}

#[test]
fn only_unprotected_physical_blocks_can_be_reclaimed() {
    use quotas::{Kind::*, Storage};
    let a = owner("game");
    let b = owner("editor");
    let inventory = |keep: bool| {
        let mut snapshot = Storage::default();
        for (id, kind) in [
            (1, Cache),
            (1, Pin),
            (2, Draft),
            (3, Confirmed),
            (4, Pending),
        ] {
            snapshot.count([id; 32], 10, a.clone(), kind).unwrap();
        }
        snapshot.count([1; 32], 10, b.clone(), Pin).unwrap();
        if keep {
            snapshot.count([5; 32], 10, b.clone(), Scratch).unwrap();
            snapshot.count([6; 32], 10, b.clone(), Cache).unwrap();
        }
        snapshot
    };
    let mut full = inventory(true);
    assert_eq!(full.logical(&a, Pin), 10);
    assert_eq!(full.logical(&b, Pin), 10);
    assert_eq!(full.logical(&b, Draft), 0);
    assert!(full.count([1; 32], 1, b.clone(), Cache).is_err());
    full.require(60, 0).unwrap();
    assert_eq!(full.disposable().collect::<Vec<_>>(), [[5; 32], [6; 32]]);
    assert!(full.require(60, 20).is_err());
    inventory(false).require(60, 20).unwrap();
    assert!(inventory(false).require(60, 21).is_err());
}

#[test]
fn background_delivery_needs_authority_and_persistent_burst_and_total_debits() {
    use quotas::*;
    let limits = TransferLimits {
        bytes_per_interval: 10,
        burst: 5,
        total: 28,
    };
    let task = |bytes| Delivery {
        bytes,
        background: true,
        paid: true,
    };
    let approved = Approvals {
        delivery: true,
        background: true,
        spending: true,
    };
    let job = Budget {
        jobs: 1,
        ..Budget::default()
    };
    let budget = Budget { network: 15, ..job };
    let mut pool = Pool::new(budget);
    pool.advance(1, budget);
    let lease = pool.admit(owner("game"), &[fixed(budget)], 1, 600).unwrap();
    let mut meter = TransferUsage::default();
    for missing in [
        Approvals {
            delivery: false,
            ..approved
        },
        Approvals {
            background: false,
            ..approved
        },
        Approvals {
            spending: false,
            ..approved
        },
    ] {
        assert_eq!(
            meter.reserve(&mut pool, lease, limits, task(1), missing, |_| panic!()),
            Err(Refusal::Permission)
        );
    }
    let mut journal = Vec::new();
    let commit = |usage: &TransferUsage| {
        journal = serde_json::to_vec(usage).unwrap();
        Ok(())
    };
    meter
        .reserve(&mut pool, lease, limits, task(15), approved, commit)
        .unwrap();
    // Simulate a restart between provider dispatch and its reply.
    let mut next: TransferUsage = serde_json::from_slice(&journal).unwrap();
    assert_eq!(
        next.reserve(&mut pool, lease, limits, task(1), approved, |_| panic!()),
        Err(Refusal::Rate)
    );
    pool.advance(2, budget);
    assert_eq!(
        next.reserve(&mut pool, lease, limits, task(1), approved, |_| panic!()),
        Err(Refusal::Capacity(job))
    );
    pool.refund(lease, job).unwrap();
    assert!(
        next.reserve(&mut pool, lease, limits, task(10), approved, |_| Err(
            Refusal::Invalid
        ))
        .is_err()
    );
    assert_eq!(next, meter);
    assert_eq!(pool.report(lease).unwrap().used, Budget::default());
    next.reserve(&mut pool, lease, limits, task(10), approved, |_| Ok(()))
        .unwrap();
    pool.refund(lease, job).unwrap();
    pool.advance(500, budget);
    assert_eq!(
        next.reserve(&mut pool, lease, limits, task(4), approved, |_| panic!()),
        Err(Refusal::Capacity(Budget {
            network: 1,
            ..Budget::default()
        }))
    );
    next.reserve(&mut pool, lease, limits, task(3), approved, |_| Ok(()))
        .unwrap();
    assert_eq!(next.consumed, 28);
}

#[test]
fn a_restarted_worker_keeps_its_share_and_its_debit() {
    let mut pool = Pool::new(cpu(100));
    let mode = Mode {
        minimum: cpu(20),
        ..fixed(cpu(100))
    };
    let game = pool.admit(owner("game"), &[mode], 1, 1).unwrap();
    let editor = pool.admit(owner("editor"), &[mode], 2, 1).unwrap();
    pool.record_cpu(game, 40_000).unwrap();
    assert!(pool.release(game));
    let next = pool.admit(owner("game"), &[mode], 1, 1).unwrap();
    assert_eq!(pool.report(next).unwrap().used, cpu(40));
    assert_eq!(pool.report(next).unwrap().grant, cpu(40));
    assert_eq!(pool.report(editor).unwrap().grant, cpu(60));
    assert_eq!(pool.charge(next, cpu(1)), Err(Refusal::Capacity(cpu(1))));
}

#[test]
fn a_failed_mode_cannot_claim_a_partial_hold() {
    let capacity = Budget {
        memory: 1,
        jobs: 1,
        ..cpu(10)
    };
    let mut pool = Pool::new(capacity);
    let expensive = Budget {
        jobs: 2,
        ..capacity
    };
    assert_eq!(
        pool.admit(owner("editor"), &[fixed(expensive)], 1, 4),
        Err(Refusal::Capacity(Budget {
            jobs: 1,
            ..Budget::default()
        }))
    );
    let guest = pool.admit(owner("game"), &[fixed(capacity)], 1, 4).unwrap();
    pool.charge(guest, capacity).unwrap();
    assert!(pool.release(guest));
    assert!(
        pool.admit(owner("editor"), &[fixed(capacity)], 1, 4)
            .is_err()
    );
    pool.advance(1, capacity);
    assert!(
        pool.admit(owner("editor"), &[fixed(capacity)], 1, 4)
            .is_ok()
    );
}
