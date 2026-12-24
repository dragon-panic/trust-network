//! Catalog delivery and live orders use separate providers and permissions.
mod catalog;
mod live;
use crate::{
    World,
    application_bundles::{self as bundles, Release},
    archive_trade::start,
    block_market::provision_role,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Result, ensure};
use catalog::Group;
use cucumber::then;
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};
use tn_app::{
    estimate::{self, Catalog, Fields, View, Window},
    kit,
};
use trust_network::{
    Address, Id, Wallet,
    archive::{self, Pool},
    authorization::{Grant, Rights},
    data::Blocks,
    directory::TrackerHint,
    profiles,
    resources::{Collection, Exact, Record, Target},
};

fn submit(ops: &Operators, r: &Release) -> Result<Exact> {
    let item = r.link.record.body.item;
    let mut route = ops.authority.open_collection(&ops.mira, item.collection)?;
    let rev = route.revision();
    route
        .client()
        .submit_data(rev, r.link.record.clone(), &r.file[..])
}

fn prices(
    ops: &Operators,
    r: &Release,
    cache: &mut BTreeMap<Address, Vec<u8>>,
    pool: &Pool,
    supplier: Id,
) -> Result<(Catalog, usize, usize)> {
    let item = r.link.record.body.item;
    let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
    let mut client = route.client();
    let reader = client.open_item(item, estimate::SCHEMA)?;
    assert_eq!(reader.metadata().record, r.link.record);
    let (mut transferred, mut requests) = (0, 0);
    let checked = Catalog::open(ops.mira.credential(), item, &r.link, |h| {
        if let Some(data) = cache.get(&h) {
            return Ok(data.clone());
        }
        let data = pool.fetch(supplier, h)?;
        ensure!(Address::of(&data) == h);
        transferred += data.len();
        requests += 1;
        cache.insert(h, data.clone());
        Ok(data)
    })?;
    assert_eq!(&checked.edition, reader.pin());
    Ok((checked, transferred, requests))
}

fn install(ops: &Operators, file: &[u8]) -> Result<std::path::PathBuf> {
    let home = ops.root.join("estimator");
    crate::portable::install(&home, file, ops.mira.credential(), worker(), true)?;
    Ok(home)
}

fn worker() -> bool {
    std::env::var("TN_ESTIMATE").as_deref() == Ok("1")
}

fn installed(home: &Path, fields: &[Fields]) -> Result<Vec<View>> {
    ensure!((1..=256).contains(&fields.len()));
    let batch = serde_json::to_vec(fields)?;
    ensure!(batch.len() <= 65536);
    let expected = fields
        .iter()
        .map(Fields::expected)
        .collect::<Result<Vec<_>>>()?;
    if !worker() {
        return Ok(expected);
    }
    let commands = fields
        .iter()
        .map(|f| {
            format!(
                "change 100 {}\nchange 101 {}\nchange 102 {}\n",
                f.part, f.quantity, f.unit
            )
        })
        .collect();
    let text = crate::portable::desktop(home, "Panels", &[], commands)?;
    let frames: Vec<_> = text.split("Frame ").skip(1).collect();
    ensure!(
        frames.len() >= fields.len() * 3,
        "missing edits: {}",
        frames.len()
    );
    let results = &frames[frames.len() - fields.len() * 3..];
    for ([_, _, total], view) in results.as_chunks::<3>().0.iter().zip(&expected) {
        ensure!(
            total.contains(&format!("Total {} credits", view.total)),
            "wrong total: {total}"
        );
    }
    if fields.iter().any(|f| f.inquire || f.available.is_some()) {
        // Drive typed replies from the independent order exercise, including
        // the signed stock count checked by the host in live.rs.
        let mut child = Command::new("python3")
            .args(["-B", "tests/application-runtime/panels.py"])
            .arg(home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        child.stdin.take().unwrap().write_all(&batch)?;
        let out = child.wait_with_output()?;
        ensure!(out.status.success(), "order controls failed");
        let views: Vec<View> = serde_json::from_slice(&out.stdout)?;
        assert_eq!(views, expected);
        return Ok(views);
    }
    Ok(expected)
}

fn apply_price(home: &Path, ops: &Operators, r: &Release, total: u64) -> Result<()> {
    if !worker() {
        return Ok(());
    }
    let price = home.join("prices");
    let data = json!({"supplier":ops.mira.credential(),"link":r.link,"objects":r.objects.iter().collect::<Vec<_>>()});
    let run = |events: &str| {
        crate::portable::desktop(home, "Panels", &["--import", "prices"], events.into())
    };
    fs::write(&price, serde_json::to_vec(&data)?)?;
    let out = run("change 100 7\nchange 101 3\nactivate 1\nyes\nno\n")?;
    ensure!(
        out.contains("Outside validity") && out.contains("Denied"),
        "missing confirmation: {out}"
    );
    let out = run("activate 1\nyes\nyes\n")?;
    let label = format!("Total {total} credits");
    ensure!(
        out.contains(&label) && out.contains("Catalog r"),
        "missing signed quote: {out}"
    );
    fs::write(&price, b"{}")?;
    let reopened = run("activate 1\nyes\n")?;
    ensure!(
        reopened.contains("Failed") && reopened.contains("Catalog r") && reopened.contains(&label),
        "lost pin: {reopened}"
    );
    Ok(())
}

fn group(n: u32, revision: u64) -> Result<Group> {
    Group::new((1024 * n..1024 * (n + 1)).map(|part| (part, 34 + u64::from(part % 20) + revision)))
}

#[then(
    "the installed estimator preserves prices across a partial catalog update without per-project inquiries"
)]
fn trial(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let archive = Wallet::new()?;
    provision_role(
        &ops,
        "local",
        "archive",
        &archive,
        &[ops.mira.id(), ops.jo.id()],
    )?;
    let service = start(&ops, "local", "archive", &[])?;
    let hint = TrackerHint {
        primary: Id::new()?,
        busy: None,
    };
    let apps = Collection::named(ops.mira.id(), "applications");
    ops.define(&ops.mira, apps, vec![kit::SCHEMA.into()], FIRST)?;
    let app = apps.item(Address::of(b"panels"));
    let bundle = bundles::Project::estimator()?.build(&ops.mira, app, "1.0", None, hint.clone())?;
    let app_pin = submit(&ops, &bundle)?;
    let deposit = |release: &Release| -> Result<()> {
        archive::open(&ops.authority, &ops.mira, archive.credential())?.deposit(
            Id::new()?,
            &release.objects,
            u64::MAX,
        )?;
        Ok(())
    };
    deposit(&bundle)?;
    let connect = || Pool::connect(&ops.authority, &ops.jo, archive.id(), &[archive.id()], &());
    let pool = connect()?;
    let file = bundle
        .link
        .recover(ops.mira.credential(), app, |h| pool.fetch(archive.id(), h))?;
    assert_eq!(file, bundle.file);
    let home = install(&ops, &file)?;
    drop(pool);

    let catalog = Collection::named(ops.mira.id(), "prices");
    ops.define(&ops.mira, catalog, vec![estimate::SCHEMA.into()], FIRST)?;
    let item = catalog.item(Address::of(b"catalog"));
    let groups = [group(0, 0)?, group(1, 0)?, group(2, 0)?];
    let r = catalog::publish(
        &ops.mira,
        item,
        None,
        Window {
            from: 100,
            until: 200,
        },
        &groups.each_ref(),
        hint.clone(),
    )?;
    let pin = submit(&ops, &r)?;
    deposit(&r)?;
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        catalog,
        ops.jo.id(),
        true,
    )?;
    assert!(
        ops.authority
            .open_collection(&ops.jo, catalog)?
            .client()
            .open_item(item, estimate::SCHEMA)
            .is_err()
    );
    let target = Target::Item(item);
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: ops.jo.id().into(),
        service: ops.locator(FIRST).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })?;
    ops.authority
        .open_collection(&ops.mira, catalog)?
        .client()
        .grant(target, grant)?;
    let mut cache = BTreeMap::new();
    let start_full = Instant::now();
    let (first, cold, calls) = prices(&ops, &r, &mut cache, &connect()?, archive.id())?;
    let full_ms = start_full.elapsed().as_millis();
    let saved = first.edit("private account".into(), 7, 3, 150)?;
    assert_eq!(saved.total, 123);
    store::save(&home.join("work"), &saved)?;
    let correction = group(0, 6)?;
    let next = catalog::publish(
        &ops.mira,
        item,
        Some(&pin),
        Window {
            from: 200,
            until: 300,
        },
        &[&correction, &groups[1], &groups[2]],
        hint,
    )?;
    let revised = submit(&ops, &next)?;
    deposit(&next)?;
    let start_update = Instant::now();
    let (latest, delta, changed) = prices(&ops, &next, &mut cache, &connect()?, archive.id())?;
    let update_ms = start_update.elapsed().as_millis();
    let reused: usize = next
        .objects
        .iter()
        .filter(|(h, _)| r.objects.contains_key(*h))
        .map(|(_, v)| v.len())
        .sum();
    assert!(reused > 0 && delta + reused == next.objects.values().map(Vec::len).sum::<usize>());
    assert_eq!(revised, latest.edition);
    assert_eq!(
        app_pin,
        Record::verify(&bundle.link.record, ops.mira.credential(), app, kit::SCHEMA)?
    );
    drop(service);
    let mut ops = ops;
    for name in ["network", FIRST, crate::resource_operators::SECOND] {
        ops.stop(name)?;
    }
    let traces = || -> Result<_> {
        Ok((
            fs::read(ops.root.join("traffic"))?,
            fs::read(ops.root.join("local.traffic"))?,
        ))
    };
    let before = traces()?;
    apply_price(&home, &ops, &r, 123)?;
    apply_price(&home, &ops, &next, 141)?;
    let old: estimate::Estimate = store::load(&home.join("work"))?;
    assert_eq!(old.catalog, pin);
    assert!(!old.needs_confirmation(old.prepared) && old.needs_confirmation(200));
    assert_eq!(
        (
            old.total,
            latest.edit(old.customer.clone(), 7, 3, 201)?.total
        ),
        (123, 141)
    );
    assert!(
        first
            .edit(old.customer.clone(), 7, 3, 200)?
            .needs_confirmation(200)
    );
    let mut samples = vec![];
    for projects in [1, 100] {
        let start = Instant::now();
        let mut batch = vec![];
        for n in 1..=projects {
            let customer = format!("Customer {n}");
            batch.push(
                latest
                    .edit(customer.clone(), 8, 1, 201)?
                    .fields(false, None),
            );
            batch.push(latest.edit(customer, 7, n, 201)?.fields(false, None));
        }
        let views = installed(&home, &batch)?;
        assert!(views.iter().all(|v| v.lookup.is_none()));
        assert_eq!(views.last().unwrap().total, u64::from(projects) * 47);
        assert_eq!(before, traces()?);
        samples.push(json!({"projects":projects,"edits":views.len(),"elapsed_us":start.elapsed().as_micros(),"requests":0}));
    }
    let views = installed(&home, &[old.fields(true, None), old.fields(false, Some(2))])?;
    assert_eq!(
        (views[0].lookup, views[1].sufficient),
        (Some(7), Some(false))
    );
    println!(
        "{}",
        json!({"app_bytes":file.len(),"worker":std::env::var("TN_ESTIMATE").is_ok(),
        "supplier":ops.mira.id().to_string(),"catalog":pin.digest.to_string(),"revision":revised.digest.to_string(),
        "first":[100,200],"second":[200,300],"part":7,"old":old.total,"new":141,"expired":"confirm",
        "cold":cold,"calls":calls,"full_ms":full_ms,"update":delta,"update_calls":changed,"update_ms":update_ms,"reuse":reused,"local":samples})
    );
    Ok(())
}
