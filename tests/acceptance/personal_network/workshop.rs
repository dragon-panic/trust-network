//! Measure decisions at both consoles, including a refused publication
//! and a lost local response. All three installations have independent vaults.
use super::*;
use std::collections::BTreeSet;

const WORKSHOP: &[&str] = &[
    "network",
    "create",
    "workshop",
    "--founder",
    "mira-class",
    "--at",
    "n",
    "--invite",
    "jo",
    "--invite",
    "lee",
    "--console-stdin",
];

fn prompts(root: &Path) -> Result<usize> {
    Ok(fs::read_to_string(root.join("console"))?
        .matches("Approve this request?")
        .count())
}

fn create(
    root: &Path,
    args: &[&str],
    decisions: &str,
    count: usize,
    success: bool,
) -> Result<Value> {
    let mut child = client(root)
        .args(args)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(decisions.as_bytes())?;
    let out = child.wait_with_output()?;
    let log = String::from_utf8(out.stderr)?;
    ensure!(
        out.status.success() == success && log.matches("Type yes to approve").count() == count,
        "{log}"
    );
    if !success {
        ensure!(
            log.contains("operator declined") && out.stdout.is_empty(),
            "{log}"
        );
        return Ok(Value::Null);
    }
    ensure!(!String::from_utf8_lossy(&out.stdout).contains("\"seed\""));
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn launch_named(root: &Path, name: &str, decisions: usize, records: bool) -> Result<(Node, Value)> {
    let mut node = Node(
        client(root)
            .args(["network", "start", name, "--console-stdin"])
            .args(records.then_some("--records"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(root.join("named-console"))?)
            .spawn()?,
    );
    node.0
        .stdin
        .take()
        .unwrap()
        .write_all("yes\n".repeat(decisions).as_bytes())?;
    let mut ready = String::new();
    BufReader::new(node.0.stdout.take().unwrap()).read_line(&mut ready)?;
    ensure!(
        ready.contains("ready"),
        "{}",
        fs::read_to_string(root.join("named-console"))?
    );
    Ok((node, serde_json::from_str(&ready)?))
}

#[when("she establishes a workshop and retries a refused second invitation")]
fn workshop(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    denied(
        root,
        &["network", "create", "home", "--founder", "mira-class"],
    )?;
    denied(
        root,
        &["network", "create", "other", "--founder", "personal"],
    )?;
    let before = prompts(root)?;
    create(root, WORKSHOP, "yes\nyes\n\n", 3, false)?;
    let dir = root.join("client/setups/workshop/invitations");
    let first = fs::read(dir.join("jo.json"))?;
    ensure!(!dir.join("lee.json").exists());
    let pins = tn(root, &["network", "status", "workshop"])?;
    assert_eq!(pins["status"], "stopped");
    let mut changed = WORKSHOP.to_vec();
    changed[4] = "another";
    denied(root, &changed)?;
    let setup = create(root, WORKSHOP, "yes\n", 1, true)?;
    assert_eq!(tn(root, WORKSHOP)?, setup);
    assert_eq!(fs::read(dir.join("jo.json"))?, first);
    assert_eq!(prompts(root)? - before, 2);
    assert_eq!(setup["network"], pins["network"]);
    assert_ne!(
        pins["network"]["issuer"],
        w.personal.pins["network"]["issuer"]
    );
    assert_ne!(pins["ids"], w.personal.pins["ids"]);
    assert_eq!(
        setup["founder"],
        tn(root, &["persona", "show", "mira-class"])?
    );
    let home = tn(root, &["persona", "show", "personal"])?;
    for field in ["id", "key"] {
        assert_ne!(setup["founder"][field], home[field]);
    }
    assert_eq!(tn(root, &["whoami"])?, w.personal.identity);
    assert_eq!(tn(root, &["status"])?["status"], "ready");
    assert_eq!(setup["operator"], json!(root.join("n/workshop/operator")));
    Ok(())
}

#[then(
    "Jo and Lee enroll fresh workshop identities and need separate circuit approvals with Home stopped"
)]
fn join(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    let setup = tn(root, WORKSHOP)?;
    let network: Authority = serde_json::from_value(setup["network"].clone())?;
    let ids: Credential = serde_json::from_value(setup["ids"].clone())?;
    let founder: Credential = serde_json::from_value(setup["founder"].clone())?;
    let mut subjects = BTreeSet::from([founder.id]);
    let mut keys = BTreeSet::from([founder.key]);
    let (mut workshop, ready) = launch_named(root, "workshop", 7, true)?;
    assert_eq!(
        tn(root, &["network", "status", "workshop"])?["status"],
        "ready"
    );
    tn(root, &["--context", "mira-class@workshop", "collections"])?;
    let mut agents = Vec::new();
    for label in ["jo", "lee"] {
        let local = root.join(label);
        fs::create_dir(&local)?;
        agents.push(start(&local)?);
        let invite = &setup["invitations"][label];
        let file = invite["file"].as_str().unwrap();
        assert_eq!(fs::metadata(file)?.mode() & 0o777, 0o600);
        tn(
            &local,
            &[
                "network",
                "join",
                file,
                "--name",
                "workshop",
                "--fingerprint",
                invite["fingerprint"].as_str().unwrap(),
            ],
        )?;
        let offer = invite["offer"].as_str().unwrap();
        let enroll = [
            "network",
            "enroll",
            "student",
            "--fresh",
            "--network",
            "workshop",
            "--offer",
            offer,
        ];
        let enrolled = tn(&local, &enroll)?;
        assert_eq!(prompts(&local)?, 3);
        let actor: Credential =
            serde_json::from_value(tn(&local, &["persona", "show", "student"])?)?;
        assert!(subjects.insert(actor.id) && keys.insert(actor.key));
        // Reproduce a client that lost the key reply before caching it.
        fs::remove_file(
            local
                .join("client/enrollments")
                .join(network.issuer.storage_key().to_string())
                .join(offer)
                .join("credential"),
        )?;
        assert_eq!(tn(&local, &enroll)?, enrolled);
        assert_eq!(prompts(&local)?, 5);
        let mut different = enroll;
        different[2] = "other";
        denied(&local, &different)?;
        tn(
            &local,
            &["persona", "use", "student", "--network", "workshop"],
        )?;
        assert_eq!(tn(&local, &["whoami"])?["identity"], actor.id.to_string());
        denied(&local, &["collections"])?;
        for service in [network.issuer.id, ids.id] {
            tn(
                root,
                &[
                    "network",
                    "permit",
                    "workshop",
                    &actor.id.to_string(),
                    &service.to_string(),
                ],
            )?;
        }
        tn(&local, &["collections"])?;
    }
    assert_eq!(
        fs::read_to_string(root.join("named-console"))?
            .matches("Type yes to approve")
            .count(),
        6
    );
    let [first, second]: [String; 2] = subjects
        .into_iter()
        .filter(|id| *id != founder.id)
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let channel = tn(
        root,
        &[
            "--context",
            "mira-class@workshop",
            "channel",
            "create",
            "water",
            "--directory",
            ready["directory"].as_str().unwrap(),
            "--member",
            &first,
            "--member",
            &second,
        ],
    )?;
    assert_eq!(channel["authors"].as_array().unwrap().len(), 3);
    assert_eq!(
        fs::read_to_string(root.join("named-console"))?
            .matches("Type yes to approve")
            .count(),
        7
    );
    assert_eq!(tn(root, &["status"])?["status"], "stopped");
    tn(root, &["network", "stop", "workshop"])?;
    ensure!(workshop.0.wait()?.success());
    let file = setup["invitations"]["jo"]["file"].as_str().unwrap();
    let original = fs::read(file)?;
    fs::remove_file(file)?;
    assert_eq!(tn(root, WORKSHOP)?, setup);
    assert_eq!(fs::read(file)?, original);
    Ok(())
}

#[then("she creates and restarts a second personal network for herself alone")]
fn solo(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let args = [
        "network",
        "create",
        "solo",
        "--founder",
        "only",
        "--console-stdin",
    ];
    let before = prompts(root)?;
    let setup = create(root, &args, "yes\n", 1, true)?;
    assert_eq!(prompts(root)? - before, 2);
    assert_eq!(setup["invitations"], json!({}));
    assert_eq!(setup, tn(root, &args)?);
    let (mut solo, ready) = launch_named(root, "solo", 0, false)?;
    assert!(ready.get("directory").is_none());
    tn(root, &["--context", "only@solo", "collections"])?;
    assert_eq!(tn(root, &["whoami"])?, w.personal.identity);
    tn(root, &["network", "stop", "solo"])?;
    ensure!(solo.0.wait()?.success());
    assert_eq!(tn(root, &["status"])?["status"], "ready");
    Ok(())
}
