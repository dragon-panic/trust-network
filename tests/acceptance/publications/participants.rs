//! Disposable desktop installations. The ordinary feature run exercises both
//! online inspections and subscriptions. IPC apps distribution adds workers.
use super::releases::Studio;
use crate::{
    World, binary,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Context, Result, ensure};
use cucumber::then;
use serde_json::{Value, json};
use service_host::directory_host::{Enrollment, enroll};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
};
use trust_network::{
    Address, Id, Wallet,
    resolution::Registration,
    resources::{Collection, Content, Query},
};

struct Desk {
    root: PathBuf,
    supplier: String,
    agent: Child,
}
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = self.agent.kill();
        let _ = self.agent.wait();
    }
}

fn output(cmd: &mut Command, input: &str) -> Result<Output> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child.stdin.take().unwrap().write_all(input.as_bytes())?;
    Ok(child.wait_with_output()?)
}

fn run(cmd: &mut Command, input: &str) -> Result<String> {
    let out = output(cmd, input)?;
    let text = String::from_utf8(out.stdout)?;
    ensure!(
        out.status.success(),
        "{cmd:?}: {}\n{text}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(text)
}

impl Desk {
    fn new(
        ops: &Operators,
        name: &str,
        reader: &Wallet,
        supplier: Id,
        workers: bool,
    ) -> Result<Self> {
        let root = ops.root.join(name);
        fs::create_dir(&root)?;
        fs::create_dir(root.join("packages"))?;
        for program in ["tn", "tn-agent", "tn-app", "tn-worker"] {
            if !workers && program == "tn-worker" {
                continue;
            }
            let src = binary(program);
            let path = root.join(program);
            if fs::hard_link(&src, &path).is_err() {
                fs::copy(src, path)?;
            }
        }
        let inventory = root.join("admissions.json");
        fs::write(&inventory, "[]")?;
        fs::set_permissions(inventory, fs::Permissions::from_mode(0o400))?;
        let agent = || {
            let mut cmd = Command::new(root.join("tn-agent"));
            cmd.current_dir(&root)
                .env_clear()
                .env("TN_HOME", root.join("client"))
                .arg("--console-stdin");
            cmd
        };
        let password = "disposable fixture\n";
        run(agent().arg("init"), &password.repeat(2))?;
        let process = agent()
            .args(["serve", "--desktop"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(root.join("agent.log"))?)
            .spawn()?;
        let mut desk = Self {
            root,
            supplier: supplier.to_string(),
            agent: process,
        };
        write!(
            desk.agent.stdin.take().unwrap(),
            "{password}{}",
            "yes\n".repeat(64)
        )?;
        let mut ready = String::new();
        BufReader::new(desk.agent.stdout.take().unwrap()).read_line(&mut ready)?;
        ensure!(
            ready == "ready\n",
            "agent startup failed: {}",
            fs::read_to_string(desk.root.join("agent.log"))?
        );
        desk.tn(&["network", "attach", "village", "../network/attachment.json"])?;
        desk.bind(name, reader)?;
        Ok(desk)
    }

    fn bind(&self, name: &str, reader: &Wallet) -> Result<()> {
        let wallet = self.root.join("import.json");
        fs::write(&wallet, serde_json::to_vec(reader)?)?;
        self.tn(&["identity", "import", name, "import.json"])?;
        fs::remove_file(wallet)?;
        self.tn(&["program", "--network", "village", "bind", "tn-app", name])
    }

    fn command(&self, bin: &str) -> Command {
        let mut cmd = Command::new(self.root.join(bin));
        cmd.current_dir(&self.root)
            .env_clear()
            .env("TN_HOME", self.root.join("client"));
        cmd
    }

    fn tn(&self, args: &[&str]) -> Result<()> {
        run(self.command("tn").args(args), "")?;
        Ok(())
    }

    fn app(&self, args: &[&str]) -> Command {
        let mut cmd = self.command("tn");
        cmd.args(["app", "--profile", "profile", "--network", "village"]);
        if args.first() != Some(&"--offline") {
            cmd.args(["--supplier", &self.supplier]);
        }
        cmd.args(args);
        cmd
    }

    fn read(&self, args: &[&str]) -> Result<Value> {
        let text = run(&mut self.app(args), "")?;
        serde_json::from_str(&text).with_context(|| format!("{args:?}: {text}"))
    }

    fn act(&self, args: &[&str]) -> Result<()> {
        run(&mut self.app(args), "")?;
        Ok(())
    }

    fn denied(&self, args: &[&str]) -> Result<()> {
        let result = output(&mut self.app(args), "")?;
        ensure!(!result.status.success(), "unexpected success {args:?}");
        Ok(())
    }

    fn desktop(&self, args: &[&str], events: &str) -> Result<String> {
        let text = run(&mut self.app(args), &format!("{events}quit\n"))?;
        ensure!(
            text.contains("Text:")
                && ![
                    "Worker lost",
                    "No matching control",
                    "Expired or invalid control"
                ]
                .iter()
                .any(|s| text.contains(s)),
            "unexpected desktop trace: {text}"
        );
        Ok(text)
    }

    fn review(&self, bundle: &[u8]) -> Result<()> {
        // The review file is gone before any download, install or offline restart.
        let input = self.root.join("review.tnapp");
        fs::write(&input, bundle)?;
        let digest = Address::of(bundle).to_string();
        run(
            self.command("tn-app")
                .args(["releases", "review", "review.tnapp", &digest]),
            "",
        )?;
        fs::remove_file(input)?;
        assert_eq!(fs::read(self.root.join("admissions.json"))?, b"[]");
        assert!(fs::read_dir(self.root.join("packages"))?.next().is_none());
        Ok(())
    }

    fn inspect(&self, link: &str, expected: &str, sequence: u64) -> Result<String> {
        let report = self.read(&["inspect", link])?;
        assert_eq!(report["digest"], expected, "{report}");
        assert_eq!(report["sequence"], sequence);
        Ok(report["token"]
            .as_str()
            .context("no inspection token")?
            .into())
    }

    fn selected(&self, expected: &str, offline: bool) -> Result<()> {
        let inventory = self.read(&["--offline", "list"])?;
        let rows = inventory.as_array().context("expected array")?;
        assert_eq!(rows.len(), 1, "{inventory}");
        assert_eq!(rows[0]["app"], "Notes");
        assert_eq!(rows[0]["digest"], expected);
        assert_eq!(rows[0]["offline"], offline);
        Ok(())
    }

    fn reopen(&self, digest: &str, draft: &str) -> Result<()> {
        let text = self.desktop(&["--offline", "launch", digest], "")?;
        ensure!(
            text.contains(&format!("Text: {draft}")),
            "lost private draft: {text}"
        );
        Ok(())
    }

    fn edit_existing(&self) -> Result<()> {
        // A private draft carries no handle into the next process. Select the
        // IDS item afresh through the operator's ordinary Resources guest.
        let package = include_bytes!("../../../applications/fixtures/resources.tnapp");
        let path = "resources.tnapp";
        fs::write(self.root.join(path), package)?;
        let digest = Address::of(package).to_string();
        let releases = |args: &[&str]| run(self.command("tn-app").arg("releases").args(args), "");
        releases(&["approve", path, &digest, "application"])?;
        releases(&["install", path])?;
        let edit = run(
            self.command("tn-app").args([
                "--profile",
                "profile",
                "--network",
                "village",
                "--shortcut",
                "Resources",
                "--line",
            ]),
            "nav\nenter\nactivate 1\nyes\nactivate 2\nenter\nchange 7 Friday at seven\nactivate 9\nquit\n",
        )?;
        ensure!(
            edit.contains("Saved") && !edit.contains("remember this operation"),
            "{edit}"
        );
        releases(&["remove", "Resources"])?;
        Ok(())
    }
}

fn announcement(report: &Value, sequence: u64) -> Result<&Value> {
    report["announcements"]
        .as_array()
        .context("missing announcements")?
        .iter()
        .find(|a| a["sequence"] == sequence)
        .with_context(|| format!("no release {sequence}: {report}"))
}

#[then("Jo and Lee inspect the same Notes release and decide independently after a key rotation")]
fn participants(w: &mut World) -> Result<()> {
    let workers = std::env::var("TN_PHOTO_TRIAL").as_deref() == Ok("1");
    let mut ops = Operators::new(&w.temp.0)?;
    // A second persona can use the same services and supplier as Jo.
    let club = Wallet::new()?;
    enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![club.sign(Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?],
            permissions: vec![
                (club.id(), ops.network.id()),
                (club.id(), ops.locator(FIRST).ids.id),
            ],
            identity: None,
        },
    )?;
    let mut studio = Studio::new(&ops, &[club.id()])?;
    let first = studio.publish(&ops, 1)?;
    let catalog = studio.review(&ops, &first, 0)?;
    let owner = studio.owner.id().to_string();
    let jo = Desk::new(&ops, "jo", &ops.jo, studio.archive.id, workers)?;
    // The operator fixture already admitted two independent reader credentials.
    let mut lee = Desk::new(&ops, "lee", &ops.mira, studio.archive.id, workers)?;
    let bundle = studio.bundle(&ops, 1)?;
    let original = Address::of(&bundle).to_string();
    let link = first.exact_link();
    let content = format!("sha256:{original}");
    jo.denied(&["inspect", &content])?;
    jo.denied(&[
        "inspect",
        &format!("sha256:{}", Address::of(b"different")),
        &link,
    ])?;
    assert_eq!(jo.read(&["inspect", &content, &link])?["exact"], link);
    let jo_token = jo.inspect(&link, &original, 1)?;
    let feed = studio.feed_link(&ops);
    assert_eq!(lee.read(&["feed", &owner])?["feed"], feed);
    let listing = lee.read(&["browse", &catalog])?;
    assert_eq!(listing["entries"][0]["target"], link);
    assert_eq!(listing["entries"][0]["review"]["exact"], link);
    assert_eq!(
        listing["entries"][0]["review"]["text"],
        "Notes kept my captions when I lost reception."
    );
    let preview = run(
        lee.command("tn-app").args([
            "--profile",
            "profile",
            "--network",
            "village",
            "--line",
            "--open-release",
            &catalog,
        ]),
        "yes\nenter\nno\nquit\n",
    )?;
    ensure!(
        preview
            .lines()
            .collect::<String>()
            .contains(listing["entries"][0]["review"]["text"].as_str().unwrap())
            && preview.contains("Inspect target 1 online"),
        "{preview}"
    );
    assert_eq!(lee.read(&["updates"])?["sources"], json!([]));
    lee.act(&["subscribe", &catalog])?;
    let pending = lee.read(&["check"])?;
    assert_eq!(pending["announcements"], json!([]));
    assert_eq!(pending["sources"][0]["pending"], json!([studio.owner.id()]));
    lee.act(&["subscribe", &catalog, &owner])?;
    let approved = lee.read(&["check"])?;
    let chosen = announcement(&approved, 1)?;
    assert_eq!(chosen["recommendations"][0]["reviewed"], true);
    assert_eq!(chosen["exact"], link);
    let lee_token = lee.inspect(chosen["exact"].as_str().unwrap(), &original, 1)?;
    lee.act(&["subscribe", &feed])?;
    let both = lee.read(&["check"])?;
    assert_eq!(both["announcements"].as_array().unwrap().len(), 1);
    assert_eq!(
        announcement(&both, 1)?["recommendations"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(both["startup"], false);
    lee.act(&["startup", "on"])?;
    assert_eq!(jo.read(&["updates"])?["sources"], json!([]));
    for desk in [&jo, &lee] {
        assert_eq!(desk.read(&["list"])?, json!([]));
    }
    if workers {
        jo.review(&bundle)?;
        lee.review(&bundle)?;
        let preview = jo.desktop(&["run-once", &jo_token], "change 7 Temporary address\n")?;
        assert!(preview.contains("Temporary address"));
        jo.denied(&["install", &jo_token])?;
        assert_eq!(jo.read(&["list"])?, json!([]));
        let install = jo.inspect(&link, &original, 1)?;
        jo.act(&["install", &install])?;
        let draft = jo.desktop(&["launch", &original], "change 7 Train letter\n")?;
        assert!(!draft.contains("Temporary address") && draft.contains("Train letter"));
        let run = jo.inspect(&link, &original, 1)?;
        let again = jo.desktop(&["run-once", &run], "change 7 Another trial\n")?;
        assert!(!again.contains("Train letter"));
        jo.act(&["evict"])?;
        jo.reopen(&original, "Train letter")?;
        let private = jo.inspect(&link, &original, 1)?;
        jo.bind("club", &club)?;
        jo.tn(&["program", "--network", "village", "use", "tn-app", "club"])?;
        let replay = output(&mut jo.app(&["install", &private]), "")?;
        let error = String::from_utf8(replay.stderr)?;
        ensure!(
            !replay.status.success() && error.contains("stale review or changed context"),
            "{error}"
        );
        let club = jo.desktop(
            &["--offline", "launch", &original],
            "change 7 Club minutes\n",
        )?;
        assert!(!club.contains("Train letter") && club.contains("Club minutes"));
        jo.tn(&["program", "--network", "village", "use", "tn-app", "jo"])?;
        jo.reopen(&original, "Train letter")?;

        ops.define(
            &ops.mira,
            Collection::named(ops.mira.id(), "notes"),
            vec!["personal/note/1".into()],
            FIRST,
        )?;
        lee.act(&["install", &lee_token])?;
        let trace = lee.desktop(&["launch", &original],
            "change 7 Friday\nactivate 9\nyes\nchange 7 Friday at six\nactivate 9\nremember\nchange 7 Unsent correction\n")?;
        ensure!(
            trace.contains("Saved") && trace.contains("remember this operation"),
            "{trace}"
        );
        let grants = lee.read(&["permissions"])?;
        assert_eq!(grants[0]["rules"].as_array().unwrap().len(), 1, "{trace}");
        assert!(
            grants[0]["rules"][0][0]
                .as_str()
                .unwrap()
                .starts_with("Allow Notes Submit item")
        );
        let before = lee.read(&["updates"])?;
        let (archive, replacement) =
            super::recovery::dedicated(&ops, &studio, Address::of(&bundle))?;
        lee.supplier = replacement.id.to_string();
        assert_eq!(grants, lee.read(&["permissions"])?);
        assert_eq!(before, lee.read(&["updates"])?);
        lee.act(&["offload", &original])?;
        lee.selected(&original, false)?;
        lee.denied(&["--offline", "launch", &original])?;
        lee.act(&["restore", &original])?;
        drop(archive);
        lee.supplier = studio.archive.id.to_string();
        assert_eq!(grants[0]["rules"], lee.read(&["permissions"])?[0]["rules"]);
        lee.reopen(&original, "Unsent correction")?;
    } else {
        // The ordinary suite deliberately supplies no reviewed worker or code.
        jo.denied(&["install", &jo_token])?;
        assert_eq!(jo.read(&["list"])?, json!([]));
    }

    // A different profile of Jo's has explicitly requested compatible updates.
    let auto = workers
        .then(|| Desk::new(&ops, "commuter", &ops.jo, studio.archive.id, true))
        .transpose()?;
    if let Some(desk) = &auto {
        desk.review(&bundle)?;
        let token = desk.inspect(&link, &original, 1)?;
        desk.act(&["install", &token])?;
        desk.desktop(&["launch", &original], "change 7 Timetable\n")?;
        desk.act(&["subscribe", &feed])?;
        desk.act(&["automatic", &original, "on"])?;
    }
    studio.rotate(&ops)?;
    let second = studio.publish(&ops, 2)?;
    let correction = studio.bundle(&ops, 2)?;
    let updated = Address::of(&correction).to_string();
    if let Some(desk) = &auto {
        desk.review(&correction)?;
        let report = desk.read(&["check"])?;
        assert_eq!(report["activated"][0]["digest"], updated, "{report}");
        desk.reopen(&updated, "Timetable")?;
    }
    let startup = run(
        lee.command("tn-app")
            .args(["--profile", "profile", "--network", "village", "--line"]),
        "quit\n",
    )?;
    ensure!(
        startup.contains("Application announcements available"),
        "{startup}"
    );
    let news = lee.read(&["updates"])?;
    assert_eq!(announcement(&news, 2)?["exact"], second.exact_link());
    assert_eq!(announcement(&news, 1)?["older"], true);
    let offer = lee.read(&["inspect", &second.exact_link()])?;
    assert_eq!(offer["digest"], updated);
    assert_eq!(offer["key_revision"], 2);
    if workers {
        jo.selected(&original, true)?;
        lee.selected(&original, true)?;
        assert_eq!(offer["key_changes"], json!(["Rotation"]));
        assert_eq!(offer["comparison"]["expanded"], false);
        lee.review(&correction)?;
        lee.act(&["offload", &original])?;
        let stale = output(
            &mut lee.app(&["install", offer["token"].as_str().unwrap()]),
            "",
        )?;
        let error = String::from_utf8(stale.stderr)?;
        ensure!(
            !stale.status.success() && error.contains("installation changed"),
            "{error}"
        );
        lee.selected(&original, false)?;
        lee.act(&["restore", &original])?;
        let small = lee.inspect(&second.exact_link(), &updated, 2)?;
        let full = output(
            &mut lee.app(&["--quota", "1", "install", &small, "--copy-drafts"]),
            "",
        )?;
        let error = String::from_utf8(full.stderr)?;
        ensure!(!full.status.success() && error.contains("quota"), "{error}");
        lee.selected(&original, true)?;
        lee.reopen(&original, "Unsent correction")?;
        let fresh = lee.inspect(&second.exact_link(), &updated, 2)?;
        let token = fresh.as_str();
        let interrupted = output(
            lee.app(&["install", token, "--copy-drafts"])
                .env("TN_INTERRUPT_APPLICATION_SWITCH", "1"),
            "",
        )?;
        let error = String::from_utf8(interrupted.stderr)?;
        ensure!(
            !interrupted.status.success() && error.contains("interrupted before selection"),
            "{error}"
        );
        lee.selected(&original, true)?;
        lee.reopen(&original, "Unsent correction")?;
        lee.denied(&["install", token])?;
        let retry = lee.inspect(&second.exact_link(), &updated, 2)?;
        lee.act(&["install", &retry, "--copy-drafts"])?;
        lee.selected(&updated, true)?;
        lee.reopen(&updated, "Unsent correction")?;
        let after = lee.read(&["permissions"])?;
        assert_eq!(after[0]["previous"], original);
        assert_eq!(after[0]["rules"], offer["rules"]);
        lee.edit_existing()?;
        lee.desktop(&["launch", &updated], "change 7 Revised draft\n")?;
    }

    let third = studio.publish(&ops, 3)?;
    if let Some(desk) = &auto {
        desk.review(&studio.bundle(&ops, 3)?)?;
        let report = desk.read(&["check"])?;
        assert_eq!(announcement(&report, 3)?["exact"], third.exact_link());
        assert_eq!(report["activated"], json!([]));
        desk.selected(&updated, true)?;
    }
    assert_eq!(studio.review(&ops, &third, 1)?, catalog);
    let revised = lee.read(&["check"])?;
    assert_eq!(
        announcement(&revised, 3)?["recommendations"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    for (desk, installed) in [(&jo, &original), (&lee, &updated)] {
        let wider = desk.read(&["inspect", &third.exact_link()])?;
        assert_eq!(wider["sequence"], 3);
        if workers {
            assert_eq!(wider["installed"], *installed);
            assert_eq!(wider["comparison"]["expanded"], true);
            assert_eq!(wider["comparison"]["added"][0]["operation"], "list-items");
            // Close the review without using its token.
            desk.selected(installed, true)?;
            desk.act(&["evict"])?;
        }
    }
    drop(studio);
    ops.stop(FIRST)?;
    ops.stop("network")?;
    if workers {
        jo.reopen(&original, "Train letter")?;
        lee.reopen(&updated, "Revised draft")?;
        lee.act(&["--offline", "rollback", &updated])?;
        lee.reopen(&original, "Unsent correction")?;
        lee.denied(&["--offline", "delete", &original])?;
        lee.act(&["--offline", "delete", &original, "--all-personas"])?;
        assert_eq!(lee.read(&["--offline", "list"])?, json!([]));
        assert_eq!(
            lee.read(&["--offline", "updates"])?["sources"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        jo.reopen(&original, "Train letter")?;
        if let Some(desk) = &auto {
            desk.reopen(&updated, "Timetable")?;
        }
        ops.start("network")?;
        ops.start(FIRST)?;
        let notes = Collection::named(ops.mira.id(), "notes");
        let mut route = ops.authority.open_collection(&ops.mira, notes)?;
        let page = route.client().list(Query {
            collection: notes,
            schema: Some("personal/note/1".into()),
            after: None,
            linked_to: None,
            limit: 2,
        })?;
        assert_eq!(page.records.len(), 1);
        let saved = &page.records[0].record.body;
        assert_eq!(saved.revision, 3);
        assert_eq!(saved.content, Content::Value(b"Friday at seven".to_vec()));
    }
    Ok(())
}

#[then("Jo controls what the inventory probe sees and restores it without Home")]
fn manage(w: &mut World) -> Result<()> {
    let workers = std::env::var("TN_PHOTO_TRIAL").as_deref() == Ok("1");
    let ops = Operators::new(&w.temp.0)?;
    let studio = Studio::new(&ops, &[])?;
    let bundle = studio.inventory_probe(&ops)?;
    let digest = Address::of(&bundle).to_string();
    let published = studio
        .publisher(&ops, &studio.journal(&ops)?)
        .publish(&bundle, &studio.options(0))?;
    let jo = Desk::new(&ops, "jo", &ops.jo, studio.archive.id, workers)?;
    let link = published.exact_link();
    let host = |args: &[&str], events: &str| {
        run(
            jo.command("tn-app")
                .args([
                    "--profile",
                    "profile",
                    "--network",
                    "village",
                    "--supplier",
                    &jo.supplier,
                    "--line",
                ])
                .args(args),
            &format!("{events}quit\n"),
        )
    };
    let request = ["--open-release", link.as_str()];
    let preview = host(&request, "yes\nnext\nenter\nno\n")?;
    ensure!(
        preview.contains("Inspect this release online?")
            && preview.contains("Install this release")
            && preview.contains("list-applications")
            && preview.contains("review-application"),
        "{preview}"
    );
    assert_eq!(jo.read(&["list"])?, json!([]));
    if workers {
        jo.review(&bundle)?;
        let accepted = host(&request, "yes\nnext\nenter\nyes\n")?;
        ensure!(
            accepted.contains("Application selection saved"),
            "{accepted}"
        );
        let rows = jo.read(&["list"])?;
        assert_eq!(rows[0]["digest"], digest);
        let start = ["launch", &digest];
        // Asking for a private view returns no inventory or lasting authority.
        let refused = run(
            &mut jo.app(&start),
            "activate 2\nback\nactivate 1\nno\nquit\n",
        )?;
        ensure!(
            refused.contains("System Manager · Running")
                && refused.contains("Acknowledgement only.")
                && refused.contains("Show this instance the Installed list")
                && refused.contains("Access denied.")
                && !refused.contains("· offline"),
            "{refused}"
        );
        let allowed = run(
            &mut jo.app(&start),
            "activate 1\nyes\nactivate 100\nnext\nenter\nyes\nquit\n",
        )?;
        ensure!(
            allowed.contains("· offline")
                && allowed.contains(&digest[..12])
                && allowed.contains("Offload and stop automatic updates")
                && allowed.contains("Application selection saved"),
            "{allowed}"
        );
        assert_eq!(jo.read(&["list"])?[0]["offline"], false);
        // From Exit, pass Desktop budget, System Manager and Network connection to reach Manage applications.
        let restored = host(
            &[],
            "host\nprevious\nprevious\nprevious\nprevious\nprevious\nenter\nenter\nenter\nyes\n",
        )?;
        ensure!(
            restored.contains("Manage applications")
                && restored.contains("Restore this exact release")
                && restored.contains("System Manager · Installed")
                && restored.contains(&format!("{} · offline", &digest[..12])),
            "{restored}"
        );
        let again = jo.read(&["list"])?;
        assert_eq!(again[0]["digest"], digest);
        assert_eq!(again[0]["offline"], true);
    }
    Ok(())
}
