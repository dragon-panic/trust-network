use super::{
    World, binary,
    resource_operators::{FIRST, Operators, SECOND},
    share_bin,
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::MetadataExt, path::Path, process::Command};

use trust_network::{
    Address, Id, Inventory, Signed, Wallet,
    audit::{Audit, Observation},
    authorization::{Grant, Revoke, Rights},
    resolution::{ASSIGNMENT_PAGE, ListAssignments},
    resources::{Collection, Content, Definition, Metadata, Record, Target, schema::Schema},
};

pub(crate) mod notes;

pub(super) struct Agent(std::process::Child);
impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn start(root: &Path) -> Result<Agent> {
    with_decisions(root, &"yes\n".repeat(128))
}

pub(super) fn with_decisions(root: &Path, decisions: &str) -> Result<Agent> {
    Ok(agent_console(root, decisions)?.0)
}

pub(super) fn agent_console(
    root: &Path,
    decisions: &str,
) -> Result<(Agent, std::process::ChildStdin)> {
    agent_console_with_policy(root, decisions, None)
}

fn agent_console_with_policy(
    root: &Path,
    decisions: &str,
    policy: Option<&Path>,
) -> Result<(Agent, std::process::ChildStdin)> {
    use std::{
        io::{BufRead, BufReader, Write},
        process::Stdio,
    };
    let home = root.join("client");
    let spawn = |cmd: &str| {
        let mut agent = Command::new(binary("tn-agent"));
        agent.env("TN_HOME", &home).args(["--console-stdin", cmd]);
        if let Some(policy) = policy.filter(|_| cmd == "serve") {
            agent.arg("--policy").arg(policy);
        }
        agent
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(root.join("console")).unwrap())
            .spawn()
    };
    if !home.join("vault.json").exists() {
        let mut init = spawn("init")?;
        init.stdin
            .take()
            .unwrap()
            .write_all(b"test fixture\ntest fixture\n")?;
        ensure!(init.wait()?.success(), "initializing test vault");
    }
    let mut agent = Agent(spawn("serve")?);
    let answers = format!("test fixture\n{decisions}");
    let mut console = agent.0.stdin.take().unwrap();
    console.write_all(answers.as_bytes())?;
    let mut ready = String::new();
    BufReader::new(agent.0.stdout.take().unwrap()).read_line(&mut ready)?;
    ensure!(ready == "ready\n", "starting test agent");
    Ok((agent, console))
}

// Kill the waiting caller before the decision. The authority can still
// commit but there is no process left to acknowledge its reply.
pub(super) fn approve_without_caller(
    root: &Path,
    args: &[&str],
    log: &str,
    prompt: &str,
    mut console: std::process::ChildStdin,
) -> Result<()> {
    use std::{
        io::Write,
        time::{Duration, Instant},
    };
    let mut caller = client(root).args(args).spawn()?;
    let limit = Instant::now() + Duration::from_secs(10);
    while !fs::read_to_string(root.join(log))?.contains(prompt) {
        ensure!(
            caller.try_wait()?.is_none(),
            "caller exited before approval"
        );
        if Instant::now() >= limit {
            caller.kill()?;
            caller.wait()?;
            anyhow::bail!("missing console prompt {prompt:?}")
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    caller.kill()?;
    caller.wait()?;
    console.write_all(b"yes\n")?;
    Ok(())
}

pub(super) fn text_client(root: &Path) -> Command {
    let mut cmd = Command::new(binary("tn"));
    cmd.current_dir(root)
        .env("TN_HOME", root.join("client"))
        .env_remove("TN_AGENT_SOCKET");
    cmd
}

pub(super) fn client(root: &Path) -> Command {
    let mut cmd = text_client(root);
    cmd.args(["-o", "json"]);
    cmd
}

pub(super) fn tn(root: &Path, args: &[&str]) -> Result<Value> {
    let out = client(root).args(args).output()?;
    ensure!(
        out.status.success(),
        "tn {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    ensure!(
        !String::from_utf8_lossy(&out.stdout).contains("\"seed\""),
        "private key in output"
    );
    let result: Value = serde_json::from_slice(&out.stdout)?;
    if result.get("signature").is_some() {
        let canonical = match args[0] {
            "network" if args[1] == "withdraw" => {
                let signed = serde_json::from_value::<Signed<trust_network::invitation::Offer>>(
                    result.clone(),
                )?;
                let net: trust_network::Authority =
                    serde_json::from_slice(&fs::read(root.join("client/networks").join(args[2]))?)?;
                signed.verify(net.issuer)?;
                serde_json::to_string(&signed)?
            }
            "network" => serde_json::to_string(&serde_json::from_value::<
                Signed<trust_network::resolution::Registration>,
            >(result.clone())?)?,
            "audit" => {
                serde_json::to_string(&serde_json::from_value::<Signed<Audit>>(result.clone())?)?
            }
            "sign-schema" => {
                serde_json::to_string(&serde_json::from_value::<Signed<Schema>>(result.clone())?)?
            }
            _ => anyhow::bail!("unexpected signed response"),
        };
        assert_eq!(canonical, String::from_utf8(out.stdout)?.trim_end());
    }
    Ok(result)
}

pub(super) fn denied(root: &Path, args: &[&str]) -> Result<()> {
    let out = client(root).args(args).output()?;
    ensure!(
        !out.status.success() && out.stdout.is_empty(),
        "unexpected result for {args:?}"
    );
    Ok(())
}

#[given("a new tn identity enrolled independently at two networks")]
fn enroll(w: &mut World) -> Result<()> {
    w.agent = Some(start(&w.temp.0)?);
    let root = &w.temp.0;
    let public = tn(root, &["identity", "create", "mira"])?;
    denied(root, &["identity", "create", "mira"])?;
    assert_eq!(public, tn(root, &["identity", "show", "mira"])?);
    assert_eq!(fs::metadata(root.join("client"))?.mode() & 0o777, 0o700);
    assert!(!root.join("client/identities").exists());
    assert_eq!(
        fs::metadata(root.join("client/vault.json"))?.mode() & 0o777,
        0o600
    );
    let mut networks = vec![];
    for net in ["village", "library"] {
        let ops = Operators::new(&root.join(net))?;
        let file = format!("{net}/network/attachment.json");
        let mut pins: Value = serde_json::from_slice(&fs::read(root.join(&file))?)?;
        pins["roles"]["network"] = public.clone();
        fs::write(root.join("bad.json"), serde_json::to_vec(&pins)?)?;
        denied(root, &["network", "attach", net, "bad.json"])?;
        tn(root, &["network", "attach", net, &file])?;
        fs::write(
            root.join("recovery"),
            serde_json::to_vec(&ops.network.credential())?,
        )?;
        let proof = tn(
            root,
            &[
                "network",
                "register",
                "mira",
                "--network",
                net,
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
        networks.push(ops);
    }
    w.second_network = networks.pop();
    w.operators = networks.pop();
    tn(root, &["context", "use", "mira@village"])?;
    assert_eq!(tn(root, &["whoami"])?["revision"], 1);
    assert_eq!(
        tn(root, &["context", "list"])?,
        json!(["mira@library", "mira@village"])
    );
    Ok(())
}

#[when("the participant rotates only the village key and loses the result")]
fn rotate(w: &mut World) -> Result<()> {
    // Discard the entire first process result. Only the vault and the IRS
    // can tell the next process whether the key changed.
    let _ = client(&w.temp.0)
        .args(["key", "rotate", "--to", "winter"])
        .output()?;
    assert_eq!(tn(&w.temp.0, &["whoami"])?["revision"], 2);
    Ok(())
}

#[then("retrying the same rotation preserves both network contexts")]
fn retry(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.agent = None;
    w.agent = Some(start(root)?);
    let next = tn(root, &["key", "rotate", "--to", "winter"])?;
    assert_eq!(
        next,
        tn(root, &["identity", "show", "mira", "--key", "winter"])?
    );
    let other = tn(root, &["whoami", "--context", "mira@library"])?;
    let active = tn(root, &["whoami"])?;
    assert_eq!(other["identity"], active["identity"]);
    assert_eq!(other["key"], "initial");
    assert_eq!(other["revision"], 1);
    assert_eq!(active["key"], "winter");
    assert_eq!(active["revision"], 2);
    tn(root, &["key", "rotate", "--to", "spring"])?;
    denied(root, &["key", "rotate", "--to", "winter"])?;
    assert_eq!(tn(root, &["whoami"])?["key"], "spring");
    Ok(())
}

pub(super) fn attach(ops: &Operators) -> Result<()> {
    let root = &ops.root;
    fs::write(root.join("mira-wallet"), serde_json::to_vec(&ops.mira)?)?;
    tn(root, &["identity", "import", "mira", "mira-wallet"])?;
    tn(
        root,
        &["network", "attach", "village", "network/attachment.json"],
    )?;
    tn(root, &["context", "use", "mira@village"])?;
    Ok(())
}

#[given("a fresh tn client with two calendars on different providers")]
fn calendars(w: &mut World) -> Result<()> {
    w.agent = Some(start(&w.temp.0)?);
    let ops = Operators::new(&w.temp.0)?;
    for (name, host) in [("household", FIRST), ("studio", SECOND)] {
        let collection = Collection::named(ops.mira.id(), name);
        ops.directory.assign(
            &ops.network,
            ops.mira.id(),
            collection.collection,
            0,
            ops.locator(host),
        )?;
        let mut route = ops.authority.open_collection(&ops.mira, collection)?;
        route.client().define(Definition {
            collection,
            schemas: vec!["calendar/event/1".into()],
            metadata: Metadata {
                name: name.into(),
                description: format!("Events for {name}"),
                ..Default::default()
            },
        })?;
    }
    attach(&ops)?;
    let list = tn(&ops.root, &["collections"])?;
    assert_eq!(list["collections"].as_array().unwrap().len(), 3);
    for name in ["household", "studio"] {
        assert_eq!(
            tn(&ops.root, &["describe", "collection", name])?["name"],
            name
        );
    }
    let request = ListAssignments {
        nonce: Id::new()?,
        subject: ops.mira.id(),
        after: None,
    };
    assert!(
        ops.directory
            .assignments(&ops.network, ops.jo.credential(), &request)
            .is_err()
    );
    w.operators = Some(ops);
    Ok(())
}
#[when("the studio is unavailable during discovery")]
fn partial(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.stop(SECOND)?;
    let out = client(&ops.root).arg("collections").output()?;
    assert_eq!(out.status.code(), Some(2));
    let rows: Value = serde_json::from_slice(&out.stdout)?;
    let items = rows["collections"].as_array().unwrap();
    assert!(items.iter().any(|row| row["name"] == "household"));
    assert!(items.iter().any(|row| row["status"] == "unavailable"));
    Ok(())
}
#[then("the household remains visible and a subsequent move preserves its description")]
fn moved(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let args = ["describe", "collection", "household"];
    let before = tn(&ops.root, &args)?;
    ops.start(SECOND)?;
    let package = ops.export("household", Some(SECOND))?;
    let handoff = ops.stage("household", SECOND, &package)?;
    ops.switch(&handoff)?;
    tn(&ops.root, &["collections"])?;
    let after = tn(&ops.root, &args)?;
    assert_eq!(after["description"], before["description"]);
    assert_eq!(after["assignment_revision"], 2);
    assert_ne!(after["provider"], before["provider"]);
    for _ in 0..ASSIGNMENT_PAGE {
        ops.directory.assign(
            &ops.network,
            ops.mira.id(),
            Id::new()?,
            0,
            ops.locator(FIRST),
        )?;
    }
    let first = ops.authority.assignments(&ops.mira, None)?.body;
    assert_eq!(first.entries.len(), ASSIGNMENT_PAGE);
    let last = ops.authority.assignments(&ops.mira, first.next)?.body;
    assert_eq!(last.entries.len(), 3);
    assert!(last.next.is_none());
    assert!(first.next.unwrap() < last.entries[0].id());
    Ok(())
}

const EVENT: &str = "calendar/event/1";

#[when("Mira queries more than a page of events across both calendars")]
fn pages(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let root = &ops.root;
    for (name, count) in [("household", 7), ("studio", 1)] {
        let c = Collection::named(ops.mira.id(), name);
        let mut route = ops.authority.open_collection(&ops.mira, c)?;
        for i in 0..count {
            let record = Record {
                item: c.item(Address::of(&[i])),
                schema: EVENT.into(),
                revision: 1,
                content: Content::Value(format!(r#"{{"event":{i}}}"#).into_bytes()),
            };
            route.client().submit(1, ops.mira.sign(record)?)?;
        }
    }
    let page = tn(root, &["ls", "household"])?;
    let tail = tn(
        root,
        &["ls", "household", "--after", page["next"].as_str().unwrap()],
    )?;
    assert_eq!(tail["records"].as_array().unwrap().len(), 1);
    tn(root, &["default", "studio", "--schema", EVENT])?;
    assert_eq!(
        tn(root, &["query", "--default", "--schema", EVENT])?["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let all = tn(root, &["query", "--schema", EVENT])?;
    let rows = all["sources"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .map(|s| s["records"].as_array().unwrap().len())
            .sum::<usize>(),
        8
    );
    tn(root, &["group", "scheduling", "household", "studio"])?;
    assert_eq!(
        tn(root, &["query", "--schema", EVENT, "--group", "scheduling"])?,
        all
    );
    ops.stop(SECOND)?;
    let out = client(&ops.root)
        .args(["query", "--schema", EVENT])
        .output()?;
    assert_eq!(out.status.code(), Some(2));
    let partial: Value = serde_json::from_slice(&out.stdout)?;
    assert!(
        partial["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["records"].as_array().is_some_and(|r| r.len() == 7))
    );
    Ok(())
}

#[then("Jo can resume an item watch until withdrawal and keep reading only that event")]
fn watch(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let root = &ops.root;
    fs::write(root.join("jo-wallet"), serde_json::to_vec(&ops.jo)?)?;
    tn(root, &["identity", "import", "jo", "jo-wallet"])?;
    tn(root, &["context", "use", "jo@village"])?;
    let c = Collection::named(ops.mira.id(), "household");
    let key = Address::of(&[0]);
    let target = Target::Item(c.item(key));
    let src = format!("{}/{}", c.subject, c.collection);
    let item = format!("{src}/{key}");
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        c,
        ops.jo.id(),
        true,
    )?;
    let mut route = ops.authority.open_collection(&ops.mira, c)?;
    let mut owner = route.client();
    let grant = |permission| {
        ops.mira.sign(Grant {
            issuance: Id::new()?,
            network: ops.network.credential(),
            subject: ops.jo.id().into(),
            service: ops.locator(FIRST).ids.id,
            profile: "ids/2".into(),
            scope: target.scope()?,
            rights: Rights::Direct(vec![permission]),
            through: u64::MAX,
        })
    };
    let subscription = owner.grant(target, grant(target.subscribe())?)?;
    let snapshot = tn(root, &["watch", &src, "--key", &key.to_string(), "--once"])?;
    assert_eq!(snapshot["notice_only"], true);
    denied(root, &["get", &item])?;
    owner.grant(target, grant(target.read())?)?;
    let new_value = br#"{"event":42}"#;
    owner.submit(
        1,
        ops.mira.sign(Record {
            item: c.item(key),
            schema: EVENT.into(),
            revision: 2,
            content: Content::Value(new_value.to_vec()),
        })?,
    )?;
    let key = key.to_string();
    let poll = [
        "watch",
        &src,
        "--key",
        &key,
        "--once",
        "--cursor",
        snapshot["cursor"].as_str().unwrap(),
    ];
    let batch = tn(root, &poll)?;
    assert_eq!(batch["notices"][0]["revision"], 2);
    assert_eq!(tn(root, &poll)?, batch);
    owner.withdraw(
        c,
        ops.mira.sign(Revoke {
            grant: subscription,
        })?,
    )?;
    denied(root, &poll)?;
    assert_eq!(
        tn(root, &["get", &item, "--export", "saved"])?["value"]["event"],
        42
    );
    assert_eq!(fs::read(root.join("saved"))?, new_value);
    denied(root, &["ls", &src])?;
    denied(root, &["describe", "collection", &src])?;
    Ok(())
}

fn event_path() -> String {
    format!("events/{}", Address::of(b"Friday"))
}

#[given("Mira accepts a signed schema from an offline publisher")]
fn portable(w: &mut World) -> Result<()> {
    w.agent = Some(start(&w.temp.0)?);
    let ops = Operators::new(&w.temp.0)?;
    let root = &ops.root;
    attach(&ops)?;
    let events = Collection::named(ops.mira.id(), "events");
    ops.directory.assign(
        &ops.network,
        ops.mira.id(),
        events.collection,
        0,
        ops.locator(FIRST),
    )?;
    let schema: Schema = serde_json::from_value(json!({"name":EVENT,"encoding":{"Json":{
        "type":"object","properties":{"title":{"type":"string","description":"Event name"}},"required":["title"],"additionalProperties":false
    }}}))?;
    fs::write(root.join("schema.json"), serde_json::to_vec(&schema)?)?;
    let owner_doc: Signed<Schema> =
        serde_json::from_value(tn(root, &["sign-schema", "schema.json"])?)?;
    owner_doc.verify(ops.mira.credential())?;
    let doc = Wallet::new()?.sign(schema.clone())?;
    fs::write(root.join("doc"), serde_json::to_vec(&doc)?)?;
    let mut bad = doc.clone();
    bad.body.name = "calendar/bad/1".into();
    fs::write(root.join("bad"), serde_json::to_vec(&bad)?)?;
    denied(root, &["define", "events", "--document", "bad"])?;
    tn(root, &["define", "events", "--document", "doc"])?;
    tn(root, &["collections"])?;
    let mut route = ops.authority.open_collection(&ops.mira, events)?;
    let mut client = route.client();
    for (pin, value) in [
        (doc.reference()?, b"{}".to_vec()),
        (
            Wallet::new()?.sign(schema)?.reference()?,
            br#"{"title":"test"}"#.to_vec(),
        ),
    ] {
        let record = Record {
            item: events.item(Address::of(b"Friday")),
            schema: EVENT.into(),
            revision: 1,
            content: Content::Document {
                links: vec![],
                definition: Some(pin),
                value,
            },
        };
        assert!(client.submit(1, ops.mira.sign(record)?).is_err());
    }
    fs::write(root.join("event"), br#"{"title":"Friday"}"#)?;
    tn(
        root,
        &[
            "put",
            &event_path(),
            "event",
            "--schema",
            EVENT,
            "--expected",
            "0",
        ],
    )?;
    w.operators = Some(ops);
    Ok(())
}
#[when("a replacement verifies the event and its portable schema")]
fn move_schema(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let package = ops.export("events", Some(SECOND))?;
    let mut damaged = package.clone();
    damaged.definition.metadata.documents.clear();
    assert!(ops.stage("events", SECOND, &damaged).is_err());
    let handoff = ops.stage("events", SECOND, &package)?;
    assert!(!serde_json::to_string(&handoff)?.contains(EVENT));
    ops.switch(&handoff)?;
    ops.rotate_mira()?;
    Ok(())
}
#[then("a new client reads the original record after key rotation")]
fn clean(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let root = &ops.root;
    w.agent = None;
    fs::rename(root.join("client"), root.join("first-client"))?;
    w.agent = Some(start(root)?);
    attach(ops)?;
    tn(root, &["collections"])?;
    let schema = tn(root, &["describe", "schema", EVENT])?;
    let got = tn(root, &["get", &event_path()])?;
    assert_eq!(got["definition"], schema["digest"]);
    assert_eq!(got["value"]["title"], "Friday");
    assert_eq!(got["accepted_by"], ops.locator(FIRST).ids.id.to_string());
    assert_eq!(
        got["schema_document"]["body"]["encoding"]["Json"]["properties"]["title"]["description"],
        "Event name"
    );
    Ok(())
}

const RATING: &str = "reviews/rating/1";
const PHOTO: &str = "media/photo/1";
pub(super) fn photo(ops: &Operators) -> trust_network::resources::Item {
    Collection::named(ops.mira.id(), "photos").item(Address::of(b"sunset"))
}
pub(super) fn rating(ops: &Operators) -> String {
    format!(
        "{}/{}",
        Collection::named(ops.jo.id(), "ratings").collection,
        Address::of(b"rating")
    )
}
fn share_photo(ops: &Operators, host: &str) -> Result<Address> {
    let item = photo(ops);
    let target = Target::Item(item);
    ops.authority
        .open_collection(&ops.mira, item.collection)?
        .client()
        .grant(
            target,
            ops.mira.sign(Grant {
                issuance: Id::new()?,
                network: ops.network.credential(),
                subject: ops.jo.id().into(),
                service: ops.locator(host).ids.id,
                profile: "ids/2".into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read()]),
                through: u64::MAX,
            })?,
        )
}
#[given("Jo has bookmarked Mira's photo and pinned its first revision")]
fn relations(w: &mut World) -> Result<()> {
    w.agent = Some(start(&w.temp.0)?);
    let ops = Operators::new(&w.temp.0)?;
    let root = &ops.root;
    let item = photo(&ops);
    ops.define(&ops.mira, item.collection, vec![PHOTO.into()], FIRST)?;
    ops.define(
        &ops.jo,
        Collection::named(ops.jo.id(), "ratings"),
        vec![RATING.into()],
        SECOND,
    )?;
    ops.authority
        .open_collection(&ops.mira, item.collection)?
        .client()
        .submit(
            1,
            ops.mira.sign(Record {
                item,
                schema: PHOTO.into(),
                revision: 1,
                content: Content::Value(b"first".to_vec()),
            })?,
        )?;
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        item.collection,
        ops.jo.id(),
        true,
    )?;
    share_photo(&ops, FIRST)?;
    attach(&ops)?;
    fs::write(root.join("jo-wallet"), serde_json::to_vec(&ops.jo)?)?;
    tn(root, &["identity", "import", "jo", "jo-wallet"])?;
    tn(root, &["context", "use", "jo@village"])?;
    let path = format!(
        "{}/{}/{}",
        ops.mira.id(),
        item.collection.collection,
        item.key
    );
    let live = tn(root, &["address", &path])?;
    let pin = tn(root, &["address", &path, "--pin"])?;
    tn(
        root,
        &["bookmark", "@mira/photos/sunset", live.as_str().unwrap()],
    )?;
    tn(root, &["bookmark", "@first", pin.as_str().unwrap()])?;
    fs::write(root.join("stars"), b"5")?;
    tn(
        root,
        &[
            "put",
            &rating(&ops),
            "stars",
            "--schema",
            RATING,
            "--expected",
            "0",
            "--link",
            "photo=@mira/photos/sunset",
            "--link",
            "original=@first",
        ],
    )?;
    assert_eq!(
        tn(root, &["follow", &rating(&ops), "--rel", "original"])?["value"],
        "first"
    );
    use std::io::Write;
    use std::process::Stdio;
    let mut browser = client(root)
        .arg("browse")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    writeln!(
        browser.stdin.take().unwrap(),
        "open {}\nlinks\nfollow photo\nactions\nback\nquit",
        rating(&ops)
    )?;
    let out = browser.wait_with_output()?;
    ensure!(out.status.success(), "scripted browser failed");
    let rows = String::from_utf8(out.stdout)?
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<Vec<Value>, _>>()?;
    assert_eq!(rows[0], tn(root, &["get", &rating(&ops)])?);
    assert_eq!(rows[1], tn(root, &["links", &rating(&ops)])?);
    assert_eq!(
        rows[2],
        tn(root, &["follow", &rating(&ops), "--rel", "photo"])?
    );
    assert_eq!(rows[3], tn(root, &["actions", "--schema", PHOTO])?);
    assert_eq!(rows[4], rows[0]);
    w.operators = Some(ops);
    Ok(())
}
#[when("Mira moves and edits her photo then withdraws access")]
fn edit_photo(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let root = &ops.root;
    let item = photo(ops);
    let package = ops.export("photos", Some(SECOND))?;
    ops.switch(&ops.stage("photos", SECOND, &package)?)?;
    denied(root, &["get", "@first"])?;
    let grant = share_photo(ops, SECOND)?;
    let mut route = ops.authority.open_collection(&ops.mira, item.collection)?;
    route.client().submit(
        2,
        ops.mira.sign(Record {
            item,
            schema: PHOTO.into(),
            revision: 2,
            content: Content::Value(b"second".to_vec()),
        })?,
    )?;
    assert_eq!(
        tn(root, &["follow", &rating(ops), "--rel", "photo"])?["value"],
        "second"
    );
    denied(root, &["follow", &rating(ops), "--rel", "original"])?;
    route
        .client()
        .withdraw(item.collection, ops.mira.sign(Revoke { grant })?)?;
    denied(root, &["get", "@mira/photos/sunset"])?;
    Ok(())
}

#[then("Jo can still retarget his own links and observe departures without reading the photo")]
fn departures(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.stop(FIRST)?;
    let root = ops.root.clone();
    let root = &root;
    let path = rating(ops);
    let (collection, _) = path.split_once('/').unwrap();
    let target = "@mira/photos/sunset";
    let reverse = ["backlinks", target, "--in", collection];
    let lookups = || -> Result<usize> {
        Ok(fs::read_to_string(root.join("traffic"))?
            .lines()
            .filter(|s| s.starts_with("directory_calls private "))
            .count())
    };
    let before = lookups()?;
    assert_eq!(
        tn(root, &reverse)?["sources"][0]["records"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // The selected source has one caller lookup and one host recheck.
    assert_eq!(lookups()? - before, 2);
    let watch = [
        "watch",
        collection,
        "--schema",
        RATING,
        "--linked-to",
        target,
        "--once",
    ];
    let snapshot = tn(root, &watch)?;
    let me = tn(root, &["address", &path])?;
    let link = format!("self={}", me.as_str().unwrap());
    tn(
        root,
        &[
            "put",
            &path,
            "stars",
            "--schema",
            RATING,
            "--expected",
            "1",
            "--link",
            &link,
        ],
    )?;
    assert_eq!(
        tn(root, &["follow", &path, "--rel", "self"])?["revision"],
        2
    );
    let mut poll = watch.to_vec();
    poll.extend(["--cursor", snapshot["cursor"].as_str().unwrap()]);
    assert_eq!(tn(root, &poll)?["notices"][0]["change"], "Left");
    assert_eq!(tn(root, &watch)?["records"], json!([]));
    assert_eq!(tn(root, &reverse)?["sources"][0]["records"], json!([]));
    ops.stop(SECOND)?;
    ops.start(SECOND)?;
    assert_eq!(tn(root, &reverse)?["sources"][0]["records"], json!([]));
    tn(
        root,
        &["remove", &path, "--schema", RATING, "--expected", "2"],
    )?;
    denied(root, &["get", &path])?;
    Ok(())
}

fn sample(root: &Path, who: &str, execute: bool) -> Result<Value> {
    let deadline = (files::sharing::now()? + 120).to_string();
    let mut args = vec![
        "audit",
        "--file",
        "inventory",
        "--identity",
        who,
        "--attachment",
        "village/attachment.json",
        "--deadline",
        &deadline,
    ];
    if execute {
        args.extend(["--execute", "--", share_bin(), "serve", "village"]);
    }
    tn(root, &args)
}

#[when("tn previews the audit for both admitted buyers")]
fn preview(w: &mut World) -> Result<()> {
    w.agent = Some(start(&w.temp.0)?);
    let root = &w.temp.0;
    for name in ["auditor", "reader"] {
        tn(
            root,
            &[
                "identity",
                "import",
                name,
                &format!("village/wallets/{name}.json"),
            ],
        )?;
    }
    let menu = tn(root, &["actions", "--schema", "archive/inventory/1"])?;
    assert_eq!(menu[0]["adapter"], "audit");
    assert_eq!(sample(root, "auditor", false)?["executed"], false);
    assert_eq!(sample(root, "reader", false)?["executed"], false);
    Ok(())
}

#[then("tn verifies both purchases and counts the sampled bytes")]
fn charged(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let lab = w.lab()?;
    let mut status = files::sharing::status(lab)?;
    let receipt: Signed<Inventory> = store::load(&root.join("inventory"))?;
    let report: Signed<Audit> = serde_json::from_value(sample(root, "auditor", true)?)?;
    report.verify(lab.attachment.role("auditor")?)?;
    assert_eq!(report.body.inventory, receipt.reference()?);
    let sample = &report.body.samples[0];
    assert_eq!(sample.outcome, Observation::Matched);
    assert!(sample.bytes > 0);
    status["archive"]["dispatched_bytes"] =
        (status["archive"]["dispatched_bytes"].as_u64().unwrap() + sample.bytes).into();
    assert_eq!(status, files::sharing::status(lab)?);
    let other: Signed<Audit> = serde_json::from_value(self::sample(root, "reader", true)?)?;
    other.verify(lab.attachment.role("reader")?)?;
    assert_eq!(other.body.samples[0].outcome, Observation::Matched);
    Ok(())
}

#[when("Mira selects the library and checks the village for one call")]
fn override_once(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["context", "use", "mira@library"])?;
    let village = tn(root, &["--context", "mira@village", "whoami"])?;
    assert_eq!(
        village["network"],
        w.operators.as_ref().unwrap().network.id().to_string()
    );
    Ok(())
}

#[then("both persona use and the current context resume the library")]
fn resume(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    assert_eq!(tn(root, &["whoami"])?["context"], "mira@library");
    assert_eq!(tn(root, &["persona", "use", "mira"])?, "mira@library");
    Ok(())
}

pub(super) fn installation(
    root: &Path,
    alias: &str,
) -> Result<(super::personal_network::Node, Agent)> {
    use std::io::Write;
    use std::{os::unix::fs::DirBuilderExt, process::Stdio};
    fs::DirBuilder::new().mode(0o700).create(root)?;
    let mut child = client(root)
        .args(["init", "--network", alias, "--console-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"test fixture\ntest fixture\n")?;
    ensure!(child.wait()?.success());
    let node = super::personal_network::launch(root, &"yes\n".repeat(64))?;
    let agent = start(root)?;
    tn(root, &["persona", "create", "host"])?;
    tn(root, &["network", "enroll", "host", "--network", alias])?;
    tn(root, &["persona", "use", "host", "--network", alias])?;
    Ok((node, agent))
}
pub(super) fn join_network(root: &Path, alias: &str, destination: &Path) -> Result<()> {
    let file = root.join("invitation");
    let result = tn(
        root,
        &["network", "invite", alias, "--out", file.to_str().unwrap()],
    )?;
    tn(
        destination,
        &[
            "network",
            "join",
            file.to_str().unwrap(),
            "--name",
            alias,
            "--fingerprint",
            result["fingerprint"].as_str().unwrap(),
        ],
    )?;
    Ok(())
}
pub(super) fn friday() -> String {
    format!("notes/{}", Address::of(b"Friday"))
}
#[when("she checks the home note and service before joining an independent family network")]
fn family(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let original = tn(root, &["describe", "item", &friday()])?;
    assert_eq!(
        tn(root, &["get", &friday()])?["value"],
        "Meet at the orchard"
    );
    fs::write(root.join("original"), serde_json::to_vec(&original)?)?;
    let status = tn(root, &["status"])?;
    tn(
        root,
        &[
            "service",
            "add",
            "desk",
            status["storage"].as_str().unwrap(),
            "--profile",
            "ids/2",
        ],
    )?;
    tn(root, &["service", "default", "desk", "--profile", "ids/2"])?;
    let family = root.join("family");
    w.family = Some(installation(&family, "family")?);
    join_network(&family, "family", root)
}
#[then("attachment leaves home active and discloses no local persona to family")]
fn independent(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    assert_eq!(tn(root, &["whoami"])?["context"], "personal@home");
    assert_eq!(tn(&family, &["persona", "list"])?, json!(["host"]));
    denied(root, &["--context", "personal@family", "whoami"])?;
    assert_eq!(tn(root, &["whoami"])?["context"], "personal@home");
    Ok(())
}
pub(super) fn family_note(root: &Path, reader: &str) -> Result<String> {
    tn(
        root,
        &[
            "collection",
            "create",
            "notes",
            "--schema",
            "personal/note/1",
        ],
    )?;
    tn(root, &["collections"])?;
    fs::write(root.join("meal"), "Supper at seven")?;
    tn(
        root,
        &[
            "put",
            &friday(),
            "meal",
            "--schema",
            "personal/note/1",
            "--expected",
            "0",
        ],
    )?;
    tn(root, &["access", "lookup", "notes", reader, "--allow"])?;
    tn(
        root,
        &[
            "access",
            "grant",
            &friday(),
            reader,
            "--through",
            "2100000000",
        ],
    )?;
    Ok(tn(root, &["address", &friday()])?.as_str().unwrap().into())
}
#[when("family enrolls her chosen persona and grants a single family note")]
fn enroll_family(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let result = tn(
        root,
        &["network", "enroll", "personal", "--network", "family"],
    )?;
    let address = family_note(&root.join("family"), result["subject"].as_str().unwrap())?;
    assert_eq!(tn(root, &["whoami"])?["context"], "personal@home");
    tn(root, &["context", "use", "personal@family"])?;
    assert_eq!(tn(root, &["get", &address])?["value"], "Supper at seven");
    fs::write(root.join("family-note"), address)?;
    denied(root, &["service", "show", "desk"])?;
    Ok(())
}
#[then("delayed retries recover permission receipts without restoring access to the note")]
fn retry_permissions(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    let address = fs::read_to_string(root.join("family-note"))?;
    let reader = tn(root, &["whoami"])?;
    let reader = reader["identity"].as_str().unwrap();
    let status = tn(&family, &["status"])?;
    let service = status["storage"].as_str().unwrap();
    for (command, allow) in [
        (vec!["network", "permit", "family", reader, service], vec![]),
        (vec!["access", "lookup", "notes", reader], vec!["--allow"]),
    ] {
        let mut args = command.clone();
        args.extend(allow);
        // An independent no-op while admission is still in force.
        let receipt = tn(&family, &args)?;
        let id = receipt["operation"].as_str().unwrap();
        assert!(family.join("client/permissions").join(id).is_file());
        let mut revoke = command;
        revoke.push("--deny");
        tn(&family, &revoke)?;
        args.extend(["--operation", id]);
        assert_eq!(tn(&family, &args)?, receipt);
        denied(root, &["get", &address])?;
        revoke.extend(["--operation", id]);
        denied(&family, &revoke)?;
        args.truncate(args.len() - 2);
        let fresh = tn(&family, &args)?;
        assert_ne!(fresh["operation"], id);
        assert_eq!(tn(root, &["get", &address])?["value"], "Supper at seven");
    }
    Ok(())
}

#[then("family can go offline while the same home note and preferred service remain available")]
fn leave_family(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(&root.join("family"), &["stop"])?;
    ensure!(w.family.take().unwrap().0.0.wait()?.success());
    let out = client(root).arg("whoami").output()?;
    ensure!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("unavailable"));
    tn(root, &["context", "use", "personal@home"])?;
    assert_eq!(
        tn(root, &["service", "show", "desk", "--refresh"])?["status"],
        "verified"
    );
    let original: Value = serde_json::from_slice(&fs::read(root.join("original"))?)?;
    assert_eq!(tn(root, &["describe", "item", &friday()])?, original);
    Ok(())
}
