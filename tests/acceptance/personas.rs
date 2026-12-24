use super::{
    World,
    resource_operators::{FIRST, Operators},
    share_bin,
    tn::{attach, client, denied, photo, rating, start, tn, with_decisions},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};
use trust_network::{
    Address, Credential, Inventory, Signed, Statement,
    audit::{Audit, Observation},
    resources::{Collection, Record},
};

#[given("a second persona enrolled at the village")]
fn second(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = w.operators.as_ref().unwrap();
    let public = tn(root, &["persona", "create", "nightingale"])?;
    let first = tn(root, &["persona", "show", "mira"])?;
    assert_ne!(public["id"], first["id"]);
    assert_ne!(public["key"], first["key"]);
    assert_eq!(
        tn(root, &["persona", "list"])?,
        tn(root, &["identity", "list"])?
    );
    denied(root, &["persona", "use", "nightingale"])?;
    tn(
        root,
        &["persona", "use", "nightingale", "--network", "village"],
    )?;
    denied(root, &["whoami"])?;
    fs::write(
        root.join("recovery"),
        serde_json::to_vec(&ops.network.credential())?,
    )?;
    let proof = tn(
        root,
        &[
            "network",
            "register",
            "nightingale",
            "--network",
            "village",
            "--recovery",
            "recovery",
        ],
    )?;
    assert_eq!(proof["issuer"], public);
    ops.directory.register(
        &ops.network,
        serde_json::from_value(proof)?,
        ops.locator(FIRST),
    )?;
    tn(root, &["persona", "use", "mira"])?;
    Ok(())
}

const SCHEMA: &str = "private/note/1";
fn notes(root: &Path, ops: &Operators, context: &str) -> Result<String> {
    let name = context.split_once('@').unwrap().0;
    let credential: Credential = serde_json::from_value(tn(root, &["persona", "show", name])?)?;
    let network = &ops.network;
    let ncs = circuit::Ncs::at(&ops.root.join("network/providers"), network.credential());
    for service in [network.id(), ops.locator(FIRST).ids.id] {
        ncs.permit(
            network,
            trust_network::Id::new()?,
            credential.id,
            service,
            true,
        )?;
    }
    let c = Collection::named(credential.id, "notes");
    ops.directory
        .assign(network, credential.id, c.collection, 0, ops.locator(FIRST))?;
    tn(root, &["context", "use", context])?;
    tn(root, &["define", "notes", "--schema", SCHEMA])?;
    tn(root, &["collections"])?;
    let key = Address::of(context.as_bytes());
    let path = format!("notes/{key}");
    fs::write(root.join("value"), context)?;
    tn(
        root,
        &["put", &path, "value", "--schema", SCHEMA, "--expected", "0"],
    )?;
    let reference = tn(root, &["address", &path])?;
    tn(root, &["bookmark", "@here", reference.as_str().unwrap()])?;
    tn(root, &["group", "mine", "notes"])?;
    tn(root, &["default", "notes", "--schema", SCHEMA])?;
    Ok(format!("{}/{}/{key}", credential.id, c.collection))
}

#[then("the second persona retains its own credential and separate access")]
fn independent(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = w.operators.as_ref().unwrap();
    let mira = notes(root, ops, "mira@village")?;
    let pen = notes(root, ops, "nightingale@village")?;
    assert_eq!(tn(root, &["whoami"])?["revision"], 1);
    let credential: Credential =
        serde_json::from_value(tn(root, &["persona", "show", "nightingale"])?)?;
    assert_eq!(credential, ops.authority.resolve(credential.id)?.credential);
    denied(root, &["get", &mira])?;
    denied(root, &["get", &pen, "--context", "mira@village"])?;
    assert_eq!(tn(root, &["get", "@here"])?["value"], "nightingale@village");
    Ok(())
}

#[when("both personas reuse names for collections, groups, defaults and bookmarks")]
fn reuse(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    notes(root, w.operators.as_ref().unwrap(), "mira@village")?;
    notes(root, w.operators.as_ref().unwrap(), "nightingale@village")?;
    notes(root, w.second_network.as_ref().unwrap(), "mira@library")?;
    tn(root, &["key", "rotate", "--to", "summer"])?;
    Ok(())
}

#[then("concurrent browsers, overrides and restarts preserve the selected state")]
fn contexts(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.agent = None;
    w.agent = Some(start(root)?);
    let mut browsers = vec![];
    for context in ["mira@library", "nightingale@village", "mira@village"] {
        let mut browser = client(root)
            .args(["browse", "--context", context])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        writeln!(browser.stdin.as_mut().unwrap(), "whoami")?;
        let mut output = BufReader::new(browser.stdout.take().unwrap());
        let mut line = String::new();
        output.read_line(&mut line)?;
        assert_eq!(serde_json::from_str::<Value>(&line)?["context"], context);
        browsers.push((browser, output, context));
        let expected = Address::of(context.as_bytes()).to_string();
        for option in [vec!["--default"], vec!["--group", "mine"], vec![]] {
            let mut args = vec!["query", "--schema", SCHEMA, "--context", context];
            args.extend(option);
            assert_eq!(
                tn(root, &args)?["sources"][0]["records"][0]["key"],
                expected
            );
        }
    }
    assert_eq!(tn(root, &["whoami"])?["context"], "mira@library");
    tn(root, &["persona", "use", "nightingale"])?;
    for (mut browser, mut output, context) in browsers {
        writeln!(browser.stdin.take().unwrap(), "open @here\nquit")?;
        let mut line = String::new();
        output.read_line(&mut line)?;
        assert!(browser.wait()?.success());
        assert_eq!(serde_json::from_str::<Value>(&line)?["value"], context);
    }
    assert_eq!(tn(root, &["persona", "use", "mira"])?, "mira@library");
    let pin = root.join("client/networks/library");
    fs::rename(&pin, root.join("old"))?;
    denied(root, &["persona", "use", "mira"])?;
    fs::copy(root.join("client/networks/village"), &pin)?;
    denied(root, &["persona", "use", "mira"])?;
    denied(root, &["get", "@here"])?;
    let other = root.join("other");
    fs::create_dir(&other)?;
    let _agent = start(&other)?;
    tn(&other, &["persona", "create", "mira"])?;
    fs::rename(root.join("old"), &pin)?;
    for args in [vec!["persona", "use", "mira"], vec!["get", "@here"]] {
        let out = client(root)
            .env("TN_AGENT_SOCKET", other.join("client/agent.sock"))
            .args(args)
            .output()?;
        assert!(!out.status.success() && out.stdout.is_empty());
    }
    Ok(())
}

#[given("separate calendar and publisher executables")]
fn programs(w: &mut World) -> Result<()> {
    let path = super::record_directory::consumer()?;
    fs::hard_link(&path, w.temp.0.join("client-bin"))
        .or_else(|_| fs::copy(path, w.temp.0.join("client-bin")).map(|_| ()))?;
    Ok(())
}

fn trial(w: &World, case: &str) -> Result<()> {
    let output = Command::new("python3")
        .arg("tests/architecture/personas.py")
        .env("TN_TEST_DECISIONS", "1")
        .arg(Path::new(share_bin()).parent().unwrap())
        .arg(w.temp.0.join("client-bin"))
        .arg(case)
        .output()?;
    fs::write(w.temp.0.join("result"), output.stdout)?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
// Independently check the agent's durable decisions after each client trial.
fn decisions(w: &World, expected: &[(&str, &str)]) -> Result<()> {
    let log = fs::read_to_string(w.temp.0.join("result"))?;
    let events = log
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<Result<Vec<_>, _>>()?;
    for (operation, decision) in expected {
        ensure!(
            events
                .iter()
                .any(|e| e["operation"] == *operation && e["decision"] == *decision),
            "missing {operation} {decision}"
        );
    }
    Ok(())
}
#[when("each asks the participant to select a persona")]
fn choose(w: &mut World) -> Result<()> {
    trial(w, "independent")
}
#[then("each signs only as its selection within its policy")]
fn selected(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[
            ("connect", "deny"),
            ("connect", "allow"),
            ("lock", "allow"),
            ("idle", "allow"),
        ],
    )
}
#[when("the calendar requests two concurrent signatures for different editors")]
fn editors(w: &mut World) -> Result<()> {
    trial(w, "observed")
}

#[when("the same host remembers separate personas under two different issuer keys")]
fn two_pins(w: &mut World) -> Result<()> {
    trial(w, "networks")
}

#[then("each selection survives restart and refuses the other directory and task route")]
fn isolated_handles(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[
            ("choose", "deny"),
            ("choose", "allow"),
            ("connect", "deny"),
            ("connect", "allow"),
            ("read_task", "deny"),
            ("read_task", "allow"),
        ],
    )
}

#[then("the host can attribute each result and the agent records only the program")]
fn unlinked(w: &mut World) -> Result<()> {
    use trust_network::activity::{Detail, Operation, Peer, Rule, Source};
    let log = fs::read(w.temp.0.join("result"))?;
    let view = trust_network::agent::activity_from_audit(&log, 128).snapshot();
    assert_eq!((view.gaps, view.truncated), (0, 0));
    let records = view
        .events
        .iter()
        .filter(|e| e.operation == Operation::SignRecord)
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    for (event, allowed) in records.into_iter().zip([true, false]) {
        assert_eq!(
            event.detail,
            Detail::Permission {
                rule: Rule::Confirmation,
                allowed
            }
        );
        assert_eq!(event.source, Source::Agent);
        assert_eq!(event.peer, Some(Peer::Other));
        assert_eq!(event.guest, None);
        assert_eq!(event.action, event.sequence);
        assert_eq!(
            (event.attempt, event.parent, event.network, event.subject),
            (None, None, None, None)
        );
    }
    Ok(())
}
#[when("the participant creates, declines, times out and remembers choices")]
fn create(w: &mut World) -> Result<()> {
    trial(w, "choices")
}
#[then("only remembered access survives restart")]
fn remembered(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[("choose", "deny"), ("choose", "allow"), ("idle", "allow")],
    )
}
#[when("the agent blocks one provider and asks about the other")]
fn agent_controls(w: &mut World) -> Result<()> {
    trial(w, "controls")
}
#[then("one use and an unlocked session expire while signature confirmation remains")]
fn control_decisions(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[
            ("connect", "allow"),
            ("connect", "deny"),
            ("choose", "allow"),
        ],
    )
}

#[when("the manager switches and unbinds the publisher's pen names")]
fn switch(w: &mut World) -> Result<()> {
    trial(w, "switch")
}
#[then("Notes and Quill lose their handles and the calendar keeps its access")]
fn stale(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[
            ("manage", "deny"),
            ("manage", "allow"),
            ("choose", "deny"),
            ("connect", "allow"),
        ],
    )
}
#[when("a caller supplies names, pinned credentials and another program's handle")]
fn guess(w: &mut World) -> Result<()> {
    trial(w, "guesses")
}
#[then("hidden identities stay private and unknown programs cannot prompt")]
fn hidden(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[
            ("list", "deny"),
            ("import", "deny"),
            ("manage", "deny"),
            ("connect", "deny"),
        ],
    )
}

#[when("the participant declines then approves a rating linking both personas")]
fn disclosure(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let root = &ops.root;
    w.agent = None;
    w.agent = Some(with_decisions(root, "no\nyes\n")?);
    let path = rating(ops);
    let args = [
        "put",
        &path,
        "stars",
        "--schema",
        "reviews/rating/1",
        "--expected",
        "1",
        "--link",
        "photo=@mira/photos/sunset",
        "--link",
        "original=@first",
    ];
    denied(root, &args)?;
    assert_eq!(tn(root, &["get", &path])?["revision"], 1);
    assert_eq!(tn(root, &args)?["revision"], 2);
    let prompt = fs::read_to_string(root.join("console"))?;
    for text in [
        "jo/initial",
        "photo -> ids:",
        "original -> ids:",
        "&rev=1",
        "another locally controlled identity",
        &ops.mira.id().to_string(),
    ] {
        assert!(prompt.contains(text), "{text} missing from {prompt}");
    }
    Ok(())
}
#[then("the rating exposes only its links and following requires separate access")]
fn relationship(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let path = rating(ops);
    let detail = tn(&ops.root, &["describe", "item", &path])?;
    let signed: Signed<Record> = serde_json::from_value(detail["evidence"]["record"].clone())?;
    signed.verify(ops.jo.credential())?;
    assert_eq!(signed.body.content.links().count(), 2);
    assert!(
        signed
            .body
            .content
            .links()
            .all(|(_, link)| link.item() == photo(ops))
    );
    let bytes = serde_json::to_string(&signed)?;
    for label in [
        "mira",
        "jo",
        "village",
        "persona",
        "application",
        "locally controlled",
    ] {
        assert!(!bytes.contains(label));
    }
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        photo(ops).collection,
        ops.jo.id(),
        false,
    )?;
    denied(&ops.root, &["follow", &path, "--rel", "photo"])?;
    Ok(())
}

fn audit_args() -> Vec<String> {
    [
        "audit",
        "--item",
        "@inventory",
        "--identity",
        "auditor",
        "--attachment",
        "village/attachment.json",
        "--deadline",
        &(files::sharing::now().unwrap() + 120).to_string(),
    ]
    .map(String::from)
    .to_vec()
}
#[when("the inventory reader declines cross-persona dispatch")]
fn decline(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = Operators::new(root)?;
    let collection = Collection::named(ops.mira.id(), "receipts");
    ops.define(&ops.mira, collection, vec![Inventory::SCHEMA.into()], FIRST)?;
    w.agent = Some(start(root)?);
    attach(&ops)?;
    tn(
        root,
        &[
            "identity",
            "import",
            "auditor",
            "village/wallets/auditor.json",
        ],
    )?;
    let item = format!("{}/{}", collection.collection, Address::of(b"receipt"));
    tn(
        root,
        &[
            "put",
            &item,
            "inventory",
            "--schema",
            Inventory::SCHEMA,
            "--expected",
            "0",
        ],
    )?;
    let address = tn(root, &["address", &item])?;
    tn(root, &["bookmark", "@inventory", address.as_str().unwrap()])?;
    let owned = audit_args();
    let mut args: Vec<_> = owned.iter().map(String::as_str).collect();
    let preview = tn(root, &args)?;
    assert_eq!(preview["reader"], ops.mira.id().to_string());
    assert_eq!(
        preview["auditor"],
        w.lab()?.attachment.role("auditor")?.id.to_string()
    );
    assert_eq!(
        preview["provider"],
        w.lab()?.attachment.role("archive")?.id.to_string()
    );
    assert_eq!(preview["cross_persona"], true);
    args.extend(["--execute", "--", share_bin(), "serve", "village"]);
    let out = client(root).args(args).output()?;
    assert!(
        !out.status.success() && String::from_utf8(out.stderr)?.contains("--allow-cross-persona")
    );
    w.operators = Some(ops);
    Ok(())
}
#[then("explicit cross-persona dispatch charges only the auditor")]
fn dispatch(w: &mut World) -> Result<()> {
    let owned = audit_args();
    let mut args: Vec<_> = owned.iter().map(String::as_str).collect();
    args.extend([
        "--execute",
        "--allow-cross-persona",
        "--",
        share_bin(),
        "serve",
        "village",
    ]);
    let mut status = files::sharing::status(w.lab()?)?;
    let report: Signed<Audit> = serde_json::from_value(tn(&w.temp.0, &args)?)?;
    report.verify(w.lab()?.attachment.role("auditor")?)?;
    let sample = &report.body.samples[0];
    assert_eq!(sample.outcome, Observation::Matched);
    assert!(sample.bytes > 0);
    status["archive"]["dispatched_bytes"] =
        (status["archive"]["dispatched_bytes"].as_u64().unwrap() + sample.bytes).into();
    assert_eq!(status, files::sharing::status(w.lab()?)?);
    Ok(())
}

#[when("one host starts concurrent read and edit tasks and switches persona")]
fn concurrent_tasks(w: &mut World) -> Result<()> {
    trial(w, "tasks")
}

#[then("the agent enforces each task and records the edit confirmations")]
fn task_decisions(w: &mut World) -> Result<()> {
    decisions(
        w,
        &[
            ("read_task", "allow"),
            ("edit_task", "allow"),
            ("activate_task", "allow"),
            ("activate_task", "deny"),
            ("connect", "deny"),
            ("record", "deny"),
            ("record", "allow"),
        ],
    )
}
