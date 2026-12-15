mod actions;
mod library;
mod retention;
mod shares;
use crate::{
    release,
    storage::{Installation, Space, cache::Local},
    worker::Worker,
};
use anyhow::{Context, Result, ensure};
use library::{Account, Entry, Personal, Secret, safe_name};
use serde::{Deserialize, Serialize};
use shares::{Description, Published, Ticket};
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    rc::Rc,
};
use trust_network::{Authority, Id, Signer, agent::Agent, resources::Exact};

fn input(message: &str) -> Result<String> {
    print!("{message} > ");
    io::stdout().flush()?;
    let mut line = String::new();
    ensure!(io::stdin().read_line(&mut line)? > 0, "input closed");
    let value = line.trim();
    ensure!(
        value.len() <= 4096 && !value.chars().any(char::is_control),
        "invalid input"
    );
    Ok(value.into())
}
fn confirm(message: &str) -> Result<()> {
    ensure!(input(&format!("{message} [yes/no]"))? == "yes", "declined");
    Ok(())
}
fn label(value: &str) -> Result<()> {
    ensure!(
        value.len() <= 64
            && !value.is_empty()
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)),
        "invalid local name"
    );
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    heading: String,
    rows: Vec<String>,
    actions: Vec<String>,
    invoke: Option<(String, Option<u64>)>,
}
#[derive(Serialize)]
struct Row {
    handle: u64,
    label: String,
    status: String,
}
#[derive(Serialize, Deserialize, Clone)]
struct Draft {
    id: Id,
    name: String,
    bytes: u64,
}
struct Desk {
    account: Account,
    home: PathBuf,
    worker: Worker,
    app: String,
    key: Option<Secret>,
    space: Space,
    cache: Local,
    library: Vec<Personal>,
    shares: Vec<Published>,
    saved: Vec<(Id, Exact, Entry)>,
    drafts: Vec<Draft>,
    received: Option<(Ticket, Exact, Description)>,
    page: String,
    filter: String,
    selected: usize,
    skip: usize,
    offline: bool,
    keyboard: bool,
    unavailable: bool,
    checked: std::collections::BTreeSet<(trust_network::Address, Id)>,
}
const PAGE: usize = 12;
impl Desk {
    fn live(&self) -> Result<()> {
        ensure!(self.worker.idle(), "worker lost");
        ensure!(
            self.account
                .agent
                .keys()?
                .iter()
                .any(|key| key.credential == self.account.signer.credential()),
            "persona locked or changed"
        );
        Ok(())
    }
    fn approve(&self, message: &str) -> Result<()> {
        self.live()?;
        confirm(&format!(
            "{} · {} @ {} · {message}",
            self.app,
            self.account.signer.id(),
            self.account.network.issuer.id
        ))?;
        self.live()
    }
    fn secret(&self) -> Result<&Secret> {
        self.key.as_ref().context("library locked")
    }
    fn local(&mut self) -> Result<()> {
        self.saved = self
            .cache
            .list::<Entry>(&self.space)?
            .into_iter()
            .map(|(id, s)| (id, s.revision, s.details))
            .collect();
        self.saved.sort_by_key(|s| s.0);
        self.drafts = self.space.load("drafts")?.unwrap_or_default();
        Ok(())
    }
    fn refresh(&mut self) -> Result<()> {
        self.unavailable = true;
        self.load_page()?;
        self.unavailable = false;
        Ok(())
    }
    fn load_page(&mut self) -> Result<()> {
        self.live()?;
        self.local()?;
        if self.offline && self.page == "shares" {
            self.shares = self.space.load("index")?.context("no saved share index")?;
            return Ok(());
        }
        if self.offline || self.page == "local" {
            return Ok(());
        }
        if self.page == "received" {
            if let Some((ticket, pin, doc)) = &mut self.received {
                (*pin, *doc) = ticket.read(&self.account.network, &self.account.signer)?;
            }
            return Ok(());
        }
        let key = self.secret()?;
        if self.page == "shares" {
            let next = self.account.shares(key)?;
            self.space.save("index", &next)?;
            self.shares = next;
        } else {
            self.library = self.account.library(key)?;
        }
        Ok(())
    }
    fn visible(&self) -> Vec<(usize, String, String)> {
        if self.unavailable {
            return vec![];
        }
        let mut result = vec![];
        let filter = self.filter.to_lowercase();
        let mut add = |i: usize, name: &str, status: String, facts: String| {
            if format!("{name} {facts}").to_lowercase().contains(&filter) {
                result.push((i, name.to_owned(), status));
            }
        };
        let facts = |e: &Entry| {
            format!(
                "{} {} {}",
                e.name,
                e.stream.mime(),
                e.stream.author.issuer.id
            )
        };
        match self.page.as_str() {
            "shares" => {
                for (i, s) in self.shares.iter().enumerate() {
                    let members = s
                        .doc
                        .members
                        .iter()
                        .map(facts)
                        .collect::<Vec<_>>()
                        .join(" ");
                    let state = if s.active().unwrap_or(false) {
                        "Active"
                    } else {
                        "Expired"
                    };
                    let audience = if s.doc.transferable {
                        "link".into()
                    } else {
                        format!("{} named", s.doc.readers.len())
                    };
                    let kept = s
                        .doc
                        .members
                        .iter()
                        .filter(|entry| {
                            self.saved
                                .iter()
                                .any(|(_, pin, e)| pin == &s.pin && entry.id == e.id)
                        })
                        .count();
                    let verified = s
                        .doc
                        .members
                        .iter()
                        .filter(|entry| self.checked.contains(&(s.pin.digest, entry.id)))
                        .count();
                    let supply = match verified {
                        0 => "supply unknown".to_string(),
                        n if n == s.doc.members.len() => "verified this session".into(),
                        n => format!("{n} verified this session"),
                    };
                    let source = if self.offline { "offline " } else { "" };
                    add(
                        i,
                        &s.doc.title,
                        format!(
                            "{source}r{} · {} {} · {audience} · {state} · {kept} saved · {supply}",
                            s.pin.revision,
                            s.doc.members.len(),
                            if s.doc.members.len() == 1 {
                                "file"
                            } else {
                                "files"
                            }
                        ),
                        format!("{} {} {members}", s.doc.description, s.doc.tags.join(" ")),
                    );
                }
            }
            "library" => {
                for (i, e) in self.library.iter().enumerate() {
                    add(
                        i,
                        &e.entry.name,
                        format!(
                            "r{} · {} · {} B",
                            e.pin.revision,
                            e.entry.stream.mime(),
                            e.entry.stream.length()
                        ),
                        facts(&e.entry),
                    );
                }
            }
            "local" => {
                for (i, (_, pin, e)) in self.saved.iter().enumerate() {
                    add(
                        i,
                        &e.name,
                        format!(
                            "Saved r{} · {} B · offline",
                            pin.revision,
                            e.stream.length()
                        ),
                        facts(e),
                    );
                }
                for (i, d) in self.drafts.iter().enumerate() {
                    add(
                        self.saved.len() + i,
                        &d.name,
                        format!("Draft · {} B", d.bytes),
                        String::new(),
                    );
                }
            }
            "received" => {
                if let Some((_, pin, doc)) = &self.received {
                    for (i, e) in doc.members.iter().enumerate() {
                        add(
                            i,
                            &e.name,
                            format!("r{} · {} B", pin.revision, e.stream.length()),
                            facts(e),
                        );
                    }
                }
            }
            _ => {}
        }
        result
    }
    fn page(&mut self, page: &str) -> Result<()> {
        ensure!(
            !self.offline || matches!(page, "local" | "shares"),
            "offline mode, restart for fresh requests"
        );
        ensure!(
            page != "shares" || self.app == "Files",
            "not a player operation"
        );
        self.page = page.into();
        self.filter.clear();
        self.skip = 0;
        self.selected = 0;
        self.refresh()
    }
    fn view(&mut self, rows: &[Row], action: Option<&str>) -> Result<View> {
        let selected = rows.get(self.selected).map(|r| r.handle);
        let model = serde_json::json!({"page":self.page,"entries":rows,"selected":selected,"activation":action});
        let view: Option<View> = self.worker.call(&model)?;
        let mut view = view.context("action unavailable")?;
        if self.offline {
            view.actions.retain(|a| {
                matches!(a.as_str(), "refresh" | "history" | "search" | "details")
                    || self.page == "local"
                        && matches!(
                            a.as_str(),
                            "import" | "folder" | "remove" | "check" | "play"
                        )
            });
        }
        ensure!(
            view.rows.len() == rows.len()
                && safe_name(&view.heading)
                && view
                    .actions
                    .iter()
                    .all(|s| s.bytes().all(|c| c.is_ascii_lowercase())),
            "invalid guest view"
        );
        for (shown, row) in view.rows.iter().zip(rows) {
            ensure!(
                *shown == format!("{}   {}", row.label, row.status)
                    && !shown.chars().any(char::is_control),
                "incorrect guest row"
            );
        }
        ensure!(
            view.invoke.as_ref().map(|v| v.0.as_str()) == action
                && view
                    .invoke
                    .as_ref()
                    .and_then(|v| v.1)
                    .is_none_or(|h| Some(h) == selected),
            "stale activation"
        );
        Ok(view)
    }
    fn run(&mut self) -> Result<()> {
        loop {
            self.live()?;
            let entries = self.visible();
            if self.skip >= entries.len() {
                self.skip = 0;
            }
            let rows = entries
                .iter()
                .skip(self.skip)
                .take(PAGE)
                .map(|(_, name, status)| {
                    Ok(Row {
                        handle: u64::from_le_bytes(crypto::random()?),
                        label: name.clone(),
                        status: status.clone(),
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            if self.selected >= rows.len() {
                self.selected = 0;
            }
            let view = self.view(&rows, None)?;
            if self.keyboard {
                print!("\x1b[2J\x1b[H");
            }
            println!(
                "\n{}    {} @ {}    {} entries",
                view.heading,
                self.account.signer.id(),
                self.account.network.issuer.id,
                entries.len()
            );
            if self.unavailable {
                println!("  Current list unavailable or incomplete · reopen this page to retry");
            } else if rows.is_empty() {
                println!("  No entries");
            }
            for (i, line) in view.rows.iter().enumerate() {
                println!(
                    "{} {:2}  {line}",
                    if i == self.selected { ">" } else { " " },
                    i + 1
                );
            }
            if self.space.load::<shares::Pending>("publication")?.is_some() {
                println!("Pending share permissions or removal · retry");
            }
            if self
                .space
                .load::<retention::Retention>("retention")?
                .is_some()
            {
                println!("Pending block storage · retry");
            }
            if self.space.load::<Vec<library::Write>>("uploads")?.is_some() {
                println!("Pending private saves · retry");
            }
            let owner = if self.app == "Files" { "shares   " } else { "" };
            let online = if self.offline {
                "Offline   "
            } else {
                "library   received   "
            };
            println!("{online}{owner}local   next   previous   select N   lock   quit");
            println!("{}", view.actions.join("   "));
            let command = if self.keyboard {
                self.keyboard(&view)?
            } else {
                input("Action")?
            };
            if matches!(command.as_str(), "quit" | "lock" | "q") {
                break;
            }
            let index = entries.get(self.skip + self.selected).map(|r| r.0);
            if let Err(error) = self.act(&command, &rows, &view, index) {
                println!("Unavailable · {error:#}");
                self.live()?;
            }
            self.space.invalidate();
        }
        self.space.invalidate();
        self.key = None;
        self.worker.stop();
        Ok(())
    }
    fn act(&mut self, cmd: &str, rows: &[Row], view: &View, index: Option<usize>) -> Result<()> {
        match cmd {
            "shares" | "local" | "received" | "library" => return self.page(cmd),
            "next" => {
                self.skip += PAGE;
                self.selected = 0;
                return Ok(());
            }
            "previous" => {
                self.skip = self.skip.saturating_sub(PAGE);
                self.selected = 0;
                return Ok(());
            }
            "up" => {
                self.selected = self.selected.saturating_sub(1);
                return Ok(());
            }
            "down" => {
                if self.selected + 1 < rows.len() {
                    self.selected += 1;
                }
                return Ok(());
            }
            _ if cmd.starts_with("select ") => {
                let n = cmd[7..].parse::<usize>()?;
                ensure!((1..=rows.len()).contains(&n), "row not displayed");
                self.selected = n - 1;
                return Ok(());
            }
            _ => {}
        }
        ensure!(
            !self.unavailable || matches!(cmd, "refresh" | "retry" | "reindex"),
            "refresh this page first"
        );
        ensure!(view.actions.iter().any(|a| a == cmd), "action unavailable");
        let chosen = self.view(rows, Some(cmd))?;
        let (_, handle) = chosen.invoke.context("missing action")?;
        self.live()?;
        let targets_row = matches!(
            cmd,
            "details"
                | "download"
                | "replace"
                | "retain"
                | "share"
                | "play"
                | "save"
                | "remove"
                | "edit"
                | "stop"
                | "link"
                | "check"
        );
        ensure!(
            targets_row == handle.is_some(),
            "missing or unexpected selection"
        );
        self.action(cmd, if handle.is_some() { index } else { None })
    }
    fn keyboard(&self, view: &View) -> Result<String> {
        use rustix::termios::{OptionalActions, tcgetattr, tcsetattr};
        use std::io::Read;
        let mut stdin = io::stdin();
        println!(
            "↑ ↓ select   Enter {}   : command   q quit",
            if self.app == "Files" {
                "details"
            } else {
                "play"
            }
        );
        io::stdout().flush()?;
        let old = tcgetattr(&stdin)?;
        let mut raw = old.clone();
        raw.make_raw();
        tcsetattr(&stdin, OptionalActions::Now, &raw)?;
        let mut read = || -> Result<u8> {
            let mut b = [0];
            stdin.read_exact(&mut b)?;
            Ok(b[0])
        };
        let result = (|| -> Result<&str> {
            Ok(match read()? {
                b'j' => "down",
                b'k' => "up",
                b'q' | 3 | 4 => "quit",
                b'\r' | b'\n' => {
                    if view.actions.iter().any(|a| a == "play") {
                        "play"
                    } else {
                        "details"
                    }
                }
                b'\t' => "local",
                b'r' => "refresh",
                b'i' => "import",
                b's' => "shares",
                b'l' => "library",
                b'o' => "received",
                27 if read()? == b'[' => match read()? {
                    b'A' => "up",
                    b'B' => "down",
                    _ => "",
                },
                _ => "",
            })
        })();
        tcsetattr(&stdin, OptionalActions::Now, &old)?;
        let command = result?;
        if command.is_empty() {
            input("Command")
        } else {
            Ok(command.into())
        }
    }
}

pub fn run(
    app: &str,
    release_path: &Path,
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<()> {
    let mut home = std::env::var_os("TN_HOME").map(PathBuf::from);
    let (mut network, mut persona, mut name) =
        ("home".to_string(), String::new(), "initial".to_string());
    let (mut init, mut offline, mut keyboard) = (false, false, false);
    let mut suppliers = vec![];
    let mut guest = None;
    let mut quota = 512 * 1024 * 1024;
    while let Some(arg) = args.next() {
        let mut next = || {
            args.next()
                .and_then(|v| v.into_string().ok())
                .context("missing argument")
        };
        match arg.to_str() {
            Some("--home") => home = Some(PathBuf::from(next()?)),
            Some("--network") => network = next()?,
            Some("--persona") => persona = next()?,
            Some("--key") => name = next()?,
            Some("--supplier") => suppliers.push(next()?.parse()?),
            Some("--guest") => guest = Some(PathBuf::from(next()?)),
            Some("--quota") => quota = next()?.parse()?,
            Some("--setup") => init = true,
            Some("--offline") => offline = true,
            Some("--line") => keyboard = false,
            Some("--tui") => keyboard = true,
            _ => anyhow::bail!(
                "use --home DIR --network NAME --persona NAME [--setup] [--supplier GUID] [--offline] [--line|--tui]"
            ),
        }
    }
    ensure!(
        !keyboard || io::stdin().is_terminal(),
        "keyboard mode requires a terminal"
    );
    let release = release::resources(release_path, app)?;
    let worker = Worker::spawn(Some(Rc::new(release)))?;
    let home = fs::canonicalize(home.context("supply --home")?)?;
    label(&network)?;
    let authority: Authority =
        serde_json::from_slice(&fs::read(home.join("networks").join(network))?)?;
    let installation = Installation::open(&home.join("app-host"))?;
    let cache = installation.cache(quota)?;
    if let Some(path) = guest {
        ensure!(
            app == "Files",
            "only Files supports a transferable guest link"
        );
        return actions::guest(
            worker,
            authority,
            cache,
            &suppliers,
            &path,
            &installation,
            offline,
        );
    }
    label(&persona)?;
    label(&name)?;
    let agent = Agent::new(
        std::env::var_os("TN_AGENT_SOCKET")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("agent.sock")),
    );
    let signer = agent.select(&persona, &name)?;
    let account = Account {
        network: authority,
        agent,
        signer,
        suppliers,
    };
    let space = installation.scope(account.network.issuer, account.signer.id(), app)?;
    let _lock = space.lock()?;
    confirm(&format!(
        "Open {app} as {persona} ({}) on {} · {} · private library and local files",
        account.signer.id(),
        account.network.issuer.id,
        if offline { "offline" } else { "current IDS" }
    ))?;
    if init {
        ensure!(app == "Files" && !offline, "setup needs online Files");
        confirm(
            "Set up private library, protection key and empty share collection at the assigned IDS",
        )?;
        account.initialize()?;
    }
    ensure!(worker.idle(), "worker lost");
    let secret = if offline {
        account.offline(&space)?
    } else {
        account.current_key(&space)?
    };
    let mut desk = Desk {
        account,
        home,
        worker,
        app: app.into(),
        space,
        cache,
        key: Some(secret),
        page: String::new(),
        filter: String::new(),
        library: vec![],
        shares: vec![],
        drafts: vec![],
        saved: vec![],
        received: None,
        selected: 0,
        skip: 0,
        offline,
        keyboard,
        unavailable: false,
        checked: Default::default(),
    };
    desk.page(if offline {
        "local"
    } else if app == "Files" {
        "shares"
    } else {
        "library"
    })?;
    desk.run()
}
