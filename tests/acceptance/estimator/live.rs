use super::*;
use crate::tn::{tn, with_decisions};
use serde::{Deserialize, Serialize};
use tn_app::estimate::orders::{Action, Host, Outcome, Receipt, Request, ResultCode, SCHEMA};
use trust_network::{Credential, Signed, Statement};

struct Supplier {
    home: std::path::PathBuf,
    pin: Credential,
}
impl Supplier {
    fn new(root: &Path, payer: Credential) -> Result<Self> {
        let home = root.join("desk");
        fs::create_dir(&home)?;
        let seller = Wallet::new()?;
        store::save(&home.join("seller"), &seller)?;
        store::save(&home.join("buyer"), &payer)?;
        Ok(Self {
            home,
            pin: seller.credential(),
        })
    }
    fn call(&self, mode: &str, now: u64, request: &impl Serialize) -> Result<Vec<u8>> {
        let mut child = Command::new("python3")
            .arg("-B")
            .arg(std::env::current_dir()?.join("tests/fixtures/parts.py"))
            .args([mode, &now.to_string()])
            .current_dir(&self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&serde_json::to_vec(request)?)?;
        let out = child.wait_with_output()?;
        ensure!(out.status.success(), "parts desk refused {mode}");
        Ok(out.stdout)
    }
    fn submit(&self, now: u64, claim: &Signed<Record>) -> Result<Option<Signed<Receipt>>> {
        Ok(serde_json::from_slice(&self.call("submit", now, claim)?)?)
    }
    fn status(&self, key: Address) -> Result<Option<Signed<Receipt>>> {
        Ok(serde_json::from_slice(&self.call("status", 0, &key)?)?)
    }
    fn summary(&self) -> Result<Vec<(String, u64)>> {
        Ok(serde_json::from_slice(&self.call("summary", 0, &())?)?)
    }
}

#[derive(Serialize, Deserialize)]
struct Quote {
    part: u32,
    quantity: u32,
    total: u64,
}
impl Statement for Quote {
    const SCHEMA: &'static str = "trial/quote/1";
}

fn compare(supplier: &Supplier) -> Result<()> {
    for projects in [1, 100] {
        let proposals: Vec<_> = (1..=projects)
            .flat_map(|n| [(8u32, 1u32), (7, n)])
            .collect();
        let started = Instant::now();
        let reply = supplier.call("quotes", 0, &proposals)?;
        let answers: Vec<Signed<Quote>> = serde_json::from_slice(&reply)?;
        assert_eq!(answers.len(), proposals.len());
        for (quote, &(part, n)) in answers.iter().zip(&proposals) {
            quote.verify(supplier.pin)?;
            assert_eq!(
                (quote.body.part, quote.body.quantity, quote.body.total),
                (part, n, u64::from(n) * (40 + u64::from(part % 20)))
            );
        }
        println!(
            "{}",
            json!({"baseline_projects":projects,"quotes":answers.len(),"request_bytes":serde_json::to_vec(&proposals)?.len(),
            "reply_bytes":reply.len(),"elapsed_us":started.elapsed().as_micros(),"charge":0})
        );
    }
    Ok(())
}

fn enroll(ops: &Operators) -> Result<Credential> {
    use circuit::Ncs;
    let root = &ops.root;
    let public: Credential = serde_json::from_value(tn(root, &["persona", "create", "jo"])?)?;
    tn(
        root,
        &["network", "attach", "village", "network/attachment.json"],
    )?;
    store::save(&root.join("recovery"), &ops.network.credential())?;
    let proof = tn(
        root,
        &[
            "network",
            "register",
            "jo",
            "--network",
            "village",
            "--recovery",
            "recovery",
        ],
    )?;
    ops.directory.register(
        &ops.network,
        serde_json::from_value(proof)?,
        ops.locator(FIRST),
    )?;
    let ncs = Ncs::at(&root.join("network/providers"), ops.network.credential());
    for id in [ops.network.id(), ops.locator(FIRST).ids.id] {
        ncs.permit(&ops.network, trust_network::Id::new()?, public.id, id, true)?;
    }
    let c = Collection::named(public.id, "orders");
    ops.directory
        .assign(&ops.network, public.id, c.collection, 0, ops.locator(FIRST))?;
    tn(root, &["context", "use", "jo@village"])?;
    tn(root, &["define", "orders", "--schema", SCHEMA])?;
    tn(root, &["collections"])?;
    Ok(public)
}

// The trusted host writes the exact reviewed fields through the manager.
// The worker has neither a signing handle nor a way to select a persona.
fn authorize(root: &Path, host: &Host, req: &Request, now: u64) -> Result<()> {
    let address = format!("orders/{}", req.item()?.key);
    let outcome = host.approve(
        req,
        now,
        true,
        |text| {
            assert!(
                text.contains(&req.provider.id.to_string())
                    && text.contains(&format!("part {}", req.part))
                    && text.contains(&format!("price {} · limit {}", req.price, req.ceiling))
            );
            true
        },
        |file| {
            tn(
                root,
                &[
                    "put",
                    &address,
                    file.to_str().unwrap(),
                    "--schema",
                    SCHEMA,
                    "--expected",
                    "0",
                ],
            )?;
            let response = tn(root, &["describe", "item", &address])?;
            Ok(serde_json::from_value(
                response["evidence"]["record"].clone(),
            )?)
        },
    )?;
    assert_eq!(outcome, Outcome::Pending);
    Ok(())
}

fn complete(out: Outcome, want: ResultCode) -> Result<Signed<Receipt>> {
    let Outcome::Completed(r) = out else {
        anyhow::bail!("expected {want:?}, got {out:?}")
    };
    assert_eq!(r.body.result, want);
    Ok(r)
}

#[then("a stock check cannot purchase and lost replies reconcile without the estimator")]
fn orders(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = Operators::new(root)?;
    let agent = with_decisions(root, &"yes\n".repeat(900))?;
    let payer = enroll(&ops)?;
    let supplier = Supplier::new(root, payer)?;
    // The batch quote benchmark belongs to the explicit estimator experiment.
    if worker() {
        compare(&supplier)?;
    }
    let home = root.join("dispatch");
    let open = || Host::open(&home, payer, supplier.pin);
    let host = open()?;
    let offer = |h: &Host, action, price, hold| h.offer(action, 7, price, price, 300, hold);
    let item = Collection::named(ops.mira.id(), "applications").item(Address::of(b"panels"));
    let bundle = bundles::Project::estimator()?.build(
        &ops.mira,
        item,
        "1.0",
        None,
        TrackerHint {
            primary: Id::new()?,
            busy: None,
        },
    )?;
    let guest = install(&ops, &bundle.file)?;
    let input = Fields {
        part: 7,
        quantity: 3,
        unit: 47,
        inquire: true,
        available: None,
    };
    let proposal = installed(&guest, &[input])?.remove(0);
    let lookup = host.offer(Action::Stock, proposal.lookup.unwrap(), 1, 1, 300, None)?;
    assert_eq!(
        host.approve(&lookup, 201, false, |_| panic!(), |_| panic!())?,
        Outcome::Unavailable
    );
    assert_eq!(
        host.approve(&lookup, 201, true, |_| false, |_| panic!())?,
        Outcome::Denied
    );
    assert!(supplier.summary()?.is_empty());
    let redraw = installed(
        &guest,
        &[Fields {
            inquire: false,
            ..input
        }],
    )?
    .remove(0);
    assert_eq!((redraw.total, redraw.lookup), (141, None));
    assert!(host.offer(Action::Stock, 7, 1, 0, 300, None).is_err());
    assert!(offer(&host, Action::Buy, 49, None).is_err());
    let mut altered = lookup.clone();
    altered.provider = payer;
    assert!(
        host.approve(&altered, 201, true, |_| panic!(), |_| panic!())
            .is_err()
    );
    altered = lookup.clone();
    altered.persona = supplier.pin;
    assert!(
        host.approve(&altered, 201, true, |_| panic!(), |_| panic!())
            .is_err()
    );
    assert!(
        open()?
            .approve(&lookup, 201, true, |_| panic!(), |_| panic!())
            .is_err()
    );
    let mut spoof = serde_json::to_value(Fields {
        part: 7,
        quantity: 3,
        unit: 47,
        inquire: true,
        available: None,
    })?;
    spoof["persona"] = json!(payer);
    assert!(serde_json::from_value::<Fields>(spoof).is_err());

    authorize(root, &host, &lookup, 201)?;
    let out = host.dispatch(lookup.operation, 201, |signed| {
        let mut purchase = lookup.clone();
        purchase.action = Action::Buy;
        purchase.hold = Some(lookup.operation);
        assert!(purchase.verify(signed).is_err());
        supplier.submit(201, signed)
    })?;
    assert_eq!(out.stock(), Some(12));
    let response = installed(
        &guest,
        &[Fields {
            inquire: false,
            available: out.stock(),
            ..input
        }],
    )?
    .remove(0);
    assert_eq!((response.sufficient, response.lookup), (Some(true), None));
    let stock = complete(out, ResultCode::Stock)?;
    assert_eq!((stock.body.unit, stock.body.charged), (Some(49), 1));
    assert_eq!(supplier.summary()?.len(), 1);
    let run = |h: &Host, action, price, hold, now| -> Result<(Request, Outcome)> {
        let req = offer(h, action, price, hold)?;
        authorize(root, h, &req, now)?;
        let result = h.dispatch(req.operation, now, |claim| supplier.submit(now, claim))?;
        Ok((req, result))
    };
    let (cancelled, out) = run(&host, Action::Reserve, 2, None, 202)?;
    let held = complete(out, ResultCode::Reserved)?;
    assert_eq!(held.body.until, Some(207));
    complete(
        run(&host, Action::Cancel, 0, Some(cancelled.operation), 203)?.1,
        ResultCode::Cancelled,
    )?;
    assert_eq!(
        run(&host, Action::Buy, 49, Some(cancelled.operation), 204)?.1,
        Outcome::Failed(ResultCode::Rejected)
    );
    let (expired, out) = run(&host, Action::Reserve, 2, None, 205)?;
    complete(out, ResultCode::Reserved)?;
    assert_eq!(
        run(&host, Action::Buy, 49, Some(expired.operation), 210)?.1,
        Outcome::Failed(ResultCode::Expired)
    );
    let interrupted = offer(&host, Action::Reserve, 2, None)?;
    authorize(root, &host, &interrupted, 211)?;
    drop(host);
    let host = open()?;
    assert!(
        host.dispatch(interrupted.operation, 211, |_| panic!())
            .is_err()
    );
    assert_eq!(
        host.reconcile(interrupted.operation, |_| panic!())?,
        Outcome::Denied
    );

    let held = offer(&host, Action::Reserve, 2, None)?;
    authorize(root, &host, &held, 212)?;
    let lose = |host: &Host, r: &Request, now| -> Result<()> {
        let out = host.dispatch(r.operation, now, |signed| {
            let receipt = supplier.submit(now, signed)?;
            assert_eq!(supplier.submit(now, signed)?, receipt);
            Ok(None)
        })?;
        assert_eq!(out, Outcome::Pending);
        assert!(host.dispatch(r.operation, now, |_| panic!()).is_err());
        Ok(())
    };
    lose(&host, &held, 212)?;
    let host = open()?;
    complete(
        host.reconcile(held.operation, |k| supplier.status(k))?,
        ResultCode::Reserved,
    )?;
    // The old catalog says 47. A lower approval cannot be silently raised.
    assert_eq!(
        run(&host, Action::Buy, 47, Some(held.operation), 213)?.1,
        Outcome::Failed(ResultCode::Rejected)
    );
    let buy = offer(&host, Action::Buy, 49, Some(held.operation))?;
    assert_eq!(
        host.approve(&buy, 214, true, |_| false, |_| panic!())?,
        Outcome::Denied
    );
    assert!(!supplier.summary()?.iter().any(|(r, _)| r == "Purchased"));
    authorize(root, &host, &buy, 214)?;
    lose(&host, &buy, 214)?;
    drop(agent);
    drop(host);
    let host = open()?;
    let before = supplier.summary()?;
    assert_eq!(
        host.reconcile(buy.operation, |_| Ok(None))?,
        Outcome::Uncertain
    );
    assert_eq!(before, supplier.summary()?);
    let receipt = complete(
        host.reconcile(buy.operation, |k| supplier.status(k))?,
        ResultCode::Purchased,
    )?;
    assert_eq!(receipt.body.charged, 49);
    assert_eq!(
        host.reconcile(buy.operation, |_| panic!())?,
        Outcome::Completed(receipt)
    );
    let total: u64 = before.iter().map(|(_, n)| n).sum();
    assert_eq!(total, 56);
    let count = |suffix: &str| {
        fs::read_dir(&home)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|p| p.path().extension().is_some_and(|e| e == suffix))
            .count()
    };
    assert_eq!(count("request"), before.len() + 1);
    assert_eq!(count("sent"), before.len());
    assert_eq!(count("receipt"), before.len());
    assert_eq!(before.iter().filter(|(s, _)| s == "Purchased").count(), 1);
    println!(
        "{}",
        json!({"orders":before,"approved":count("approval"),"sent":count("sent"),"receipts":count("receipt"),"total":total,
        "balance":100-total,"replayed":2,"unresolved_before_status":1})
    );
    Ok(())
}
