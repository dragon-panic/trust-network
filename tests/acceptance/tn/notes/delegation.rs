//! Jo's host also holds Mira's wallet in this fixture. It must never use
//! that broader credential to complete work initiated under Jo's grants.
use super::*;
use serde_json::Value;
use trust_network::{
    Id,
    activity::{
        Capture, Category, Claim, Detail, Evidence, Guest, Operation, Outcome, Recipient, Rule,
        Source,
    },
    agent::{Agent, AgentSigner, task::ReadTask},
    launch::{
        Destination, Request,
        delegation::{Caller, Plan},
    },
};

#[when("Mira previews Friday for Jo and approves two different expiries")]
fn grants(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let root = &ops.root;
    let reader = ops.jo.id().to_string();
    let item = path("Friday");
    let mut args = vec![
        "access",
        "grant",
        &item,
        &reader,
        "--through",
        "2100000000",
        "--preview",
    ];
    let proposal = tn(root, &args)?;
    assert_eq!(proposal["provider_decision"], "not requested");
    assert_eq!(proposal["provider"], ops.locator(FIRST).ids.id.to_string());
    assert_eq!(proposal["reader"], reader);
    assert_eq!(proposal["item"], Address::of(b"Friday").to_string());
    assert_eq!(proposal["operation"], "Read");
    assert_eq!(proposal["profile"], profiles::IDS);
    assert_eq!(proposal["through"], 2100000000);
    args[6] = "--review";
    args.push(proposal["review"].as_str().unwrap());
    args[5] = "2100000001";
    denied(root, &args)?;
    assert_eq!(tn(root, &["access", "list"])?, serde_json::json!([]));
    args[5] = "2100000000";
    let first = tn(root, &args)?;
    assert_eq!(tn(root, &args)?, first);
    args.truncate(6);
    args[5] = "2100000001";
    assert_ne!(first["grant"], tn(root, &args)?["grant"]);
    let notes = Collection::named(ops.mira.id(), "notes");
    ops.directory
        .permit_lookup(&ops.network, Id::new()?, notes, ops.jo.id(), true)?;
    ops.enable_evidence()
}

// A second agent authenticates this fixture's executable. Jo's host has
// permission to request introductions at exactly these two destinations.
fn reader_agent(ops: &Operators) -> Result<(crate::tn::Agent, AgentSigner)> {
    let root = ops.root.join("jo");
    fs::create_dir(&root)?;
    let policy = root.join("policy.json");
    let network = ops.network.id().to_string();
    fs::write(
        &policy,
        serde_json::to_vec(&serde_json::json!({
            "applications": [{
                "name":"viewer",
                "program":std::env::current_exe()?,
                "manager":true,
                "allow":[
                    {"operation":"import","scope":{"identity":"jo"}},
                    {"operation":"connect","scope":{"identity":"jo","network":network,"service":ops.authority.issuer}},
                    {"operation":"connect","scope":{"identity":"jo","network":network,"service":ops.locator(FIRST).ids}},
                ]
            }]
        }))?,
    )?;
    let (process, _) =
        crate::tn::agent_console_with_policy(&root, &"yes\n".repeat(16), Some(&policy))?;
    let wallet = root.join("jo-wallet");
    fs::write(&wallet, serde_json::to_vec(&ops.jo)?)?;
    let signer = Agent::new(root.join("client/agent.sock")).import("jo", "initial", &wallet)?;
    Ok((process, signer))
}

#[then("only Jo's named job receives Friday and a stopped parent withholds a late reply")]
fn nested(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let caller = |name: &[u8]| -> Result<_> {
        Ok(Caller {
            release: Address::of(name),
            instance: Id::new()?,
        })
    };
    let initiator = caller(b"notes")?;
    let intermediary = caller(b"scheduler")?;
    let viewer = caller(b"viewer")?;
    let notes = Collection::named(ops.mira.id(), "notes");
    let friday = notes.item(Address::of(b"Friday"));
    let parent = Plan {
        initiator,
        recipient: intermediary,
        onward: Some(viewer),
        network: ops.authority.issuer,
        actor: ops.jo.credential(),
        provider: ops.locator(FIRST).ids,
        destination: Destination::Task,
        through: types::now()? + 600,
        items: vec![friday, notes.item(Address::of(b"Saturday"))],
    };
    let child = Plan {
        recipient: viewer,
        onward: None,
        through: parent.through - 1,
        items: vec![friday],
        ..parent.clone()
    };
    let capture = Capture::new(Source::SdkTrial, 512);
    let queue = || -> Result<_> {
        let trace = capture.action_for_release(
            Some(Guest::Notes),
            Some(initiator.release),
            Operation::StartJob,
            Some(parent.network.id),
            Some(parent.actor.id),
        );
        let (root, job) = parent
            .clone()
            .approve(&trace, |proposal| *proposal == parent)?;
        let (leaf, job) = job.pass(intermediary, child.clone(), |proposal| *proposal == child)?;
        Ok((root, leaf, job, trace))
    };
    let (root, _leaf, job, _) = queue()?;
    root.withdraw();
    assert!(
        job.prepare(viewer, friday, &ops.authority, &ops.jo, |_, _| true)
            .is_err()
    );
    let (_root, _leaf, job, _) = queue()?;
    assert!(
        job.prepare(viewer, friday, &ops.authority, &ops.mira, |_, _| true)
            .is_err()
    );
    let (_root, _leaf, job, _) = queue()?;
    assert!(
        job.prepare(viewer, parent.items[1], &ops.authority, &ops.jo, |_, _| {
            true
        })
        .is_err()
    );
    assert!(
        capture
            .snapshot()
            .events
            .iter()
            .all(|e| !matches!(e.detail, Detail::Sent { .. }))
    );
    let (_process, signer) = reader_agent(ops)?;
    for late in [false, true] {
        let (root, _leaf, job, trace) = queue()?;
        let mut checked = vec![];
        let signer = signer.observed(&trace).read_task(ReadTask {
            issuer: parent.network,
            provider: Some(parent.provider),
        })?;
        let mut task = job.prepare(viewer, friday, &ops.authority, &signer, |plan, request| {
            if let Request::Open {
                service,
                profile,
                limit,
            } = request
            {
                checked.push((plan.recipient, service, profile, limit.clone()));
            }
            true
        })?;
        let mut expected = vec![];
        for (service, profile, limit) in [
            (parent.network, profiles::IRS, CircuitLimit::lookup(notes)?),
            (parent.provider, profiles::IDS, CircuitLimit::item(friday)?),
        ] {
            for recipient in [intermediary, viewer] {
                expected.push((recipient, service, profile, limit.clone()));
            }
        }
        assert_eq!(checked, expected);
        let mut root = Some(root);
        let reference = task.reference();
        let result = task.read(viewer, reference, Some(SCHEMA), |plan, request| {
            if late && plan == &child && matches!(request, Request::Deliver(_)) {
                root.take().unwrap().withdraw();
            }
            signer.check().is_ok()
        });
        if late {
            assert!(result.is_err() && root.is_none());
        } else {
            let Content::Value(bytes) = result?.record.body.content else {
                panic!()
            };
            fs::write(ops.root.join("jo-copy"), bytes)?;
            trace.handoff(Guest::Viewer, Category::Text);
        }
        assert!(task.read(viewer, reference, None, |_, _| true).is_err());
    }
    let reads = ops.evidence()?;
    assert_eq!(reads.len(), 2);
    assert!(
        reads
            .iter()
            .all(|e| e.caller == ops.jo.id() && e.limited && e.operation == "Read" && e.ok)
    );
    let events = capture.snapshot().events;
    let handoff = events
        .iter()
        .filter(|e| e.recipient == Recipient::Guest(Guest::Viewer))
        .collect::<Vec<_>>();
    assert_eq!(handoff.len(), 1);
    let action = events
        .iter()
        .filter(|e| e.action == handoff[0].action)
        .collect::<Vec<_>>();
    assert!(
        action
            .iter()
            .all(|e| e.guest == Some(Guest::Notes) && e.release == Some(initiator.release))
    );
    assert_eq!(
        action
            .iter()
            .filter(|e| e.operation == Operation::StartJob
                && e.detail
                    == Detail::Permission {
                        rule: Rule::HostPolicy,
                        allowed: true
                    })
            .count(),
        2
    );
    assert_eq!(
        action
            .iter()
            .filter(|e| e.recipient == Recipient::Agent
                && e.operation == Operation::SignIntroduction
                && e.detail == Detail::Outcome(Outcome::Acknowledged))
            .count(),
        2
    );
    for (claim, evidence) in [
        (Claim::Assignment, Evidence::SignedResolution),
        (Claim::Limit, Evidence::CircuitReply),
        (Claim::Record, Evidence::OwnerSignature),
        (Claim::Record, Evidence::Acceptance),
    ] {
        assert!(
            action
                .iter()
                .any(|e| e.detail == Detail::Trust { claim, evidence })
        );
    }
    Ok(())
}

#[then("withdrawal stays pending offline and each IDS receipt retires only its own grant")]
fn withdraw(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let root = ops.root.clone();
    let list = || tn(&root, &["access", "list"]);
    let grants = list()?;
    let rows = grants.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let first = rows[0]["grant"].as_str().unwrap();
    let other = rows[1]["grant"].as_str().unwrap();
    let args = ["access", "withdraw", first];
    ops.stop(FIRST)?;
    denied(&root, &args)?;
    let pending = list()?;
    assert_eq!(pending[0]["withdrawal_pending"], true);
    assert_eq!(pending[0]["withdrawn"], false);
    assert_eq!(pending[1]["withdrawal_pending"], false);
    ops.start(FIRST)?;
    let receipt = tn(&root, &args)?;
    assert_eq!(tn(&root, &args)?, receipt);
    let confirmed = list()?;
    assert_eq!(confirmed[0]["withdrawal_pending"], false);
    assert_eq!(confirmed[0]["withdrawn"], true);
    assert_eq!(confirmed[1]["withdrawn"], false);
    let friday = Collection::named(ops.mira.id(), "notes").item(Address::of(b"Friday"));
    let mut route = ops.authority.open_item_read(&ops.jo, friday)?;
    assert_eq!(route.client().read(friday, SCHEMA)?.record.body.revision, 1);
    tn(&root, &["access", "withdraw", other])?;
    refused(
        route.client().read(friday, SCHEMA),
        "resource permission denied",
    );
    assert_eq!(fs::read(root.join("jo-copy"))?, NOTES[0].1.as_bytes());
    assert!(
        list()?
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["withdrawn"] == true && row["earlier_copies"] == "unknown")
    );
    // A genuine receipt for another grant cannot confirm this one.
    let directory = fs::read_dir(root.join("client/contexts"))?
        .next()
        .unwrap()?
        .path()
        .join("reader-grants");
    fs::write(
        directory.join(format!("withdrawn-{other}")),
        serde_json::to_vec::<Value>(&receipt["receipt"])?,
    )?;
    denied(&root, &["access", "list"])?;
    Ok(())
}
