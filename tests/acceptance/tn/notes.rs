use super::{attach, denied, start, tn};
use crate::{
    World,
    resource_operators::{FIRST, Operators},
};
use anyhow::Result;
use cucumber::{given, then, when};
use std::fs;
use trust_network::{
    Address, Opening, Pattern, Refusal, Signed,
    authorization::CircuitLimit,
    profiles,
    resolution::{Lookup, Resolution},
    resources::{Collection, Content, Query, Record, Target},
};

mod delegation;
pub(crate) mod edits;
mod launch;
mod retry;
pub(crate) use retry::{discard_reply, discard_reply_on};

const SCHEMA: &str = "personal/note/1";
const NOTES: [(&str, &str); 2] = [
    ("Friday", "Meet at the orchard"),
    ("Saturday", "Bring the spare key"),
];

fn path(day: &str) -> String {
    format!("notes/{}", Address::of(day.as_bytes()))
}

#[given("Mira has Friday and Saturday notes in one catalogued collection")]
fn provision(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.agent = Some(start(root)?);
    let ops = Operators::new(root)?;
    attach(&ops)?;
    let notes = Collection::named(ops.mira.id(), "notes");
    ops.directory.assign(
        &ops.network,
        notes.subject,
        notes.collection,
        0,
        ops.locator(FIRST),
    )?;
    tn(root, &["define", "notes", "--schema", SCHEMA])?;
    tn(root, &["collections"])?;
    for (day, value) in NOTES {
        fs::write(root.join(day), value)?;
        let pin = tn(
            root,
            &[
                "put",
                &path(day),
                day,
                "--schema",
                SCHEMA,
                "--expected",
                "0",
            ],
        )?;
        fs::write(root.join(format!("{day}.json")), serde_json::to_vec(&pin)?)?;
    }
    w.operators = Some(ops);
    Ok(())
}

#[when("Mira asks tn for Friday alone")]
fn friday(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let result = tn(root, &["get", &path("Friday")])?;
    assert_eq!(result["value"], NOTES[0].1);
    assert!(!result.to_string().contains(NOTES[1].1));
    assert_eq!(result["digest"], pin(w, "Friday")?["digest"]);
    fs::write(root.join("ordinary.json"), serde_json::to_vec(&result)?)?;
    Ok(())
}

#[when("Mira limits the lookup to notes and the read to Friday")]
fn limited(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ordinary: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("ordinary.json"))?)?;
    let traffic = root.join("traffic");
    let start = fs::metadata(&traffic)?.len() as usize;
    assert_eq!(tn(root, &["get", &path("Friday"), "--limited"])?, ordinary);
    let trace = fs::read_to_string(traffic)?;
    let calls = &trace[start..];
    // Key recognition, then separate private lookups by Mira and the provider.
    assert_eq!(calls.matches("directory_calls public 1\n").count(), 1);
    assert_eq!(calls.matches("directory_calls private 1\n").count(), 2);
    denied(
        root,
        &["get", &path("Friday"), "--limited", "--export", "copy"],
    )?;
    assert!(!root.join("copy").exists());
    Ok(())
}

#[then("the confined worker returns the same verified Friday note")]
fn confined(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ordinary: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("ordinary.json"))?)?;
    assert_eq!(tn(root, &["get", "--confined", &path("Friday")])?, ordinary);
    denied(
        root,
        &[
            "get",
            "--confined",
            &path("Friday"),
            "--schema",
            "wrong/schema/1",
        ],
    )?;
    denied(
        root,
        &["get", "--confined", &path("Friday"), "--export", "copy"],
    )?;
    assert!(!root.join("copy").exists());
    Ok(())
}

fn refused<T>(result: Result<T>, reason: &str) {
    let error = result.err().expect("service unexpectedly allowed request");
    assert_eq!(
        error
            .downcast_ref::<Refusal>()
            .expect("expected a service refusal")
            .to_string(),
        reason
    );
}

#[then("the IRS refuses other collections and unsupported limits")]
fn lookup(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let notes = Collection::named(ops.mira.id(), "notes");
    let other = Collection::named(ops.mira.id(), "calendar");
    ops.directory.assign(
        &ops.network,
        other.subject,
        other.collection,
        0,
        ops.locator(FIRST),
    )?;
    let network = ops.authority.issuer;
    let stream = || {
        transport::routes::Policy::Local(&[]).open(
            network,
            profiles::IRS,
            &ops.authority.endpoint,
            ops.authority.delivery(),
        )
    };
    let opening = || Opening::restricted(network.id, &ops.mira, network, profiles::IRS);
    let open = |limit: CircuitLimit| {
        let (input, output) = stream()?.split();
        transport::Channel::limited(input, output, opening()?, &limit)
    };
    let selected = Lookup::new(notes.subject, Some(notes.collection))?;
    let outside = Lookup::new(other.subject, Some(other.collection))?;
    ops.authority.private_lookup(&ops.mira, &outside)?;
    let mut irs = open(CircuitLimit::lookup(notes)?)?;
    let answer: Signed<Resolution> = irs.call(Pattern::Query, &selected)?;
    selected.verify(&answer, network)?;
    refused(
        irs.call::<_, Signed<Resolution>>(Pattern::Query, &outside),
        "outside circuit limit",
    );
    drop(irs);
    // Bypass client validation. A valid IDS limit is invalid for this IRS
    // opening, even though Mira could make the requested lookup herself.
    let (mut input, mut output) = stream()?.split();
    let intro = opening()?;
    transport::send(&mut output, &serde_json::to_vec(&intro.request)?)?;
    let welcome: Result<Signed<circuit::Welcome>, String> =
        serde_json::from_slice(&transport::packet(&mut input)?.unwrap())?;
    let mut session = intro.finish(&welcome.unwrap())?;
    let wrong = trust_network::authorization::LimitRequest::new(
        profiles::IDS,
        &CircuitLimit::item(notes.item(Address::of(b"Friday")))?,
    )?;
    transport::send(&mut output, &session.request(Pattern::Command, &wrong)?)?;
    let denied: Result<trust_network::authorization::LimitRequest, String> =
        session.response(Pattern::Command, &transport::packet(&mut input)?.unwrap())?;
    assert_eq!(denied.unwrap_err(), "unsupported circuit limit");
    drop(output);
    drop(input);
    let mut empty = open(CircuitLimit {
        capabilities: vec![],
    })?;
    refused(
        empty.call::<_, Signed<Resolution>>(Pattern::Query, &selected),
        "outside circuit limit",
    );
    Ok(())
}

#[then("the IDS returns Friday but refuses Saturday, listing, watching and writing")]
fn read(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let notes = Collection::named(ops.mira.id(), "notes");
    let friday = notes.item(Address::of(b"Friday"));
    let saturday = notes.item(Address::of(b"Saturday"));
    let revision = ops.mira.sign(Record {
        item: friday,
        schema: SCHEMA.into(),
        revision: 2,
        content: Content::Value(b"Meet by the gate".to_vec()),
    })?;
    let mut route = ops.authority.open_item_read(&ops.mira, friday)?;
    let assignment = route.revision();
    {
        let mut client = route.client();
        let original = client.read(friday, SCHEMA)?;
        assert_eq!(
            original.record.reference()?.to_string(),
            pin(w, "Friday")?["digest"]
        );
        const DENIAL: &str = "outside circuit limit";
        refused(client.read(saturday, SCHEMA), DENIAL);
        refused(
            client.list(Query {
                collection: notes,
                schema: None,
                after: None,
                linked_to: None,
                limit: 2,
            }),
            DENIAL,
        );
        refused(client.snapshot(Target::Item(friday)), DENIAL);
        refused(client.submit(assignment, revision.clone()), DENIAL);
        assert_eq!(client.read(friday, SCHEMA)?, original);
    }
    drop(route);
    // Prove the very same signed change was valid under current authority.
    let mut ordinary = ops.authority.open_collection(&ops.mira, notes)?;
    let mut client = ordinary.client();
    assert_eq!(client.read(friday, SCHEMA)?.record.body.revision, 1);
    assert_eq!(client.submit(assignment, revision)?.revision, 2);
    Ok(())
}

#[then("a fresh limited invocation returns the original Saturday note")]
fn saturday(w: &mut World) -> Result<()> {
    let result = tn(&w.temp.0, &["get", "--limited", &path("Saturday")])?;
    assert_eq!(result["digest"], pin(w, "Saturday")?["digest"]);
    assert_eq!(result["value"], NOTES[1].1);
    Ok(())
}

fn pin(w: &World, day: &str) -> Result<serde_json::Value> {
    Ok(serde_json::from_slice(&fs::read(
        w.temp.0.join(format!("{day}.json")),
    )?)?)
}

#[then("one ordinary IDS circuit for Mira can read both original notes")]
fn control(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let notes = Collection::named(ops.mira.id(), "notes");
    // One routed client holds one authenticated channel across both reads.
    let mut route = ops.authority.open_collection(&ops.mira, notes)?;
    let mut client = route.client();
    for (day, value) in NOTES {
        let item = notes.item(Address::of(day.as_bytes()));
        let stored = client.read(item, SCHEMA)?;
        assert_eq!(stored.receipt.issuer, ops.locator(FIRST).ids);
        assert_eq!(
            stored.record.body.content,
            Content::Value(value.as_bytes().to_vec())
        );
        assert_eq!(
            stored.record.reference()?.to_string(),
            pin(w, day)?["digest"]
        );
    }
    Ok(())
}

#[when("Mira requests limited pages and separate notice and snapshot sessions")]
fn scoped(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = w.operators.as_mut().unwrap();
    let all = tn(root, &["ls", "notes", "--all"])?;
    assert_eq!(all["records"].as_array().unwrap().len(), 2);
    ops.enable_evidence()?;
    let pages = tn(root, &["ls", "notes", "--limited", "--limit", "1", "--all"])?;
    assert_eq!(pages, all);
    let watch = |options: &[&str]| {
        let mut args = vec!["watch", "notes", "--limited", "--once"];
        args.extend_from_slice(options);
        tn(root, &args)
    };
    let key = Address::of(b"Friday").to_string();
    let notices = watch(&[])?;
    let single = watch(&["--key", &key])?;
    for snapshot in [&notices, &single] {
        assert_eq!(snapshot["records"], serde_json::json!([]));
        assert_eq!(snapshot["notice_only"], true);
    }
    let page = watch(&["--bodies"])?;
    assert_eq!(page["records"], all["records"]);
    assert_eq!(page["notice_only"], false);
    let one = watch(&["--key", &key, "--bodies"])?;
    assert_eq!(one["records"].as_array().unwrap().len(), 1);
    assert_eq!(one["records"][0]["key"], key);
    let evidence = ops.evidence()?;
    assert!(
        evidence
            .iter()
            .all(|e| e.caller == ops.mira.id() && e.ok && e.limited)
    );
    assert_eq!(
        evidence
            .iter()
            .map(|e| e.operation.as_str())
            .collect::<Vec<_>>(),
        [
            "List", "List", "Snapshot", "Snapshot", "Snapshot", "Snapshot"
        ]
    );
    store::save(&root.join("notice-cursors.json"), &[notices, single])?;
    Ok(())
}

#[then("she can submit Friday without listing and resume only the selected notices")]
fn resume(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = w.operators.as_ref().unwrap();
    let snapshots: [serde_json::Value; 2] = store::load(&root.join("notice-cursors.json"))?;
    let previous = ops.evidence()?.len();
    fs::write(root.join("Friday"), "Meet by the gate")?;
    let friday = path("Friday");
    let put = [
        "put",
        &friday,
        "Friday",
        "--schema",
        SCHEMA,
        "--expected",
        "1",
        "--limited",
    ];
    let mut stream = put.to_vec();
    stream.push("--stream");
    denied(root, &stream)?;
    let pin = tn(root, &put)?;
    assert_eq!(tn(root, &put)?, pin);
    let key = Address::of(b"Friday").to_string();
    for (index, snapshot) in snapshots.iter().enumerate() {
        let cursor = snapshot["cursor"].as_str().unwrap();
        let mut args = vec!["watch", "notes", "--limited", "--once", "--cursor", cursor];
        if index == 1 {
            args.extend(["--key", &key]);
        }
        let batch = tn(root, &args)?;
        let notices = batch["notices"].as_array().unwrap();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0]["revision"], 2);
        assert_eq!(notices[0]["key"], key);
        assert!(batch.get("records").is_none());
    }
    let evidence = ops.evidence()?;
    let sent = &evidence[previous..];
    assert!(
        sent.iter()
            .all(|e| e.limited && e.ok && e.caller == ops.mira.id())
    );
    assert_eq!(
        sent.iter()
            .map(|e| e.operation.as_str())
            .collect::<Vec<_>>(),
        ["Submit", "Submit", "Poll", "Poll"]
    );
    let read = tn(root, &["get", &friday, "--limited"])?;
    assert_eq!(read["digest"], pin["digest"]);
    assert_eq!(read["value"], "Meet by the gate");
    Ok(())
}
