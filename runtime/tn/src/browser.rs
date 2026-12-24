use crate::{
    Cli, Command, Output, Response, actions, catalog::Session, execute, local::Home, records::Get,
};
use anyhow::{Context, Result, ensure};
use clap::{CommandFactory, Parser};
use serde_json::Value;
use std::io::{self, BufRead, IsTerminal, Write};

#[derive(Default, Clone)]
struct Location {
    collection: Option<String>,
    item: Option<String>,
    loaded: Option<Value>,
}

struct Browser<'a> {
    home: &'a Home,
    context: crate::local::Pin,
    here: Location,
    back: Vec<Location>,
}

impl Browser<'_> {
    fn visit(&mut self, next: Location) {
        if self.back.len() == 64 {
            self.back.remove(0);
        }
        self.back.push(std::mem::replace(&mut self.here, next));
    }
    fn open(&mut self, address: &str) -> Result<Value> {
        let s = Session::open(self.home, Some(&self.context))?;
        let address = if let Some(name) = &self.here.collection
            && address.parse::<trust_network::Address>().is_ok()
        {
            format!("{name}/{address}")
        } else {
            address.into()
        };
        let loaded = s.get(
            Get {
                activity: false,
                confined: false,
                limited: false,
                address: address.clone(),
                schema: None,
                export: None,
                archive: None,
            },
            false,
        )?;
        self.visit(Location {
            collection: Some(format!(
                "{}/{}",
                loaded["owner"].as_str().unwrap(),
                loaded["collection"].as_str().unwrap()
            )),
            item: Some(address),
            loaded: Some(loaded.clone()),
        });
        Ok(loaded)
    }
    fn step(&mut self, mut args: Vec<String>) -> Result<Option<Response>> {
        let selected = self.here.loaded.as_ref();
        let ctx = Some(&self.context);
        match args[0].as_str() {
            "help" if args.len() == 1 => {
                println!(
                    "cd COLLECTION    open KEY|ADDRESS    back    links    follow NAME    actions    quit"
                );
                Cli::command().print_help()?;
                return Ok(None);
            }
            "cd" => {
                ensure!(args.len() == 2, "expected cd COLLECTION");
                let row = Session::open(self.home, ctx)?.describe(&args[1])?;
                self.visit(Location {
                    collection: Some(args[1].clone()),
                    ..Default::default()
                });
                return Ok(Some(Response::View(row)));
            }
            "open" => {
                ensure!(args.len() == 2, "expected open KEY|ADDRESS");
                return Ok(Some(Response::View(self.open(&args[1])?)));
            }
            "back" => {
                self.here = self.back.pop().context("no previous location")?;
                return Ok(self.here.loaded.clone().map(Response::View));
            }
            "ls" if args.len() == 1 => {
                args.push(
                    self.here
                        .collection
                        .clone()
                        .context("choose a collection with cd")?,
                );
            }
            "actions" if args.len() == 1 => {
                let schema = selected
                    .and_then(|v| v["schema"].as_str())
                    .context("open an item first")?;
                return Ok(Some(Response::View(actions::menu(schema))));
            }
            "links" if args.len() == 1 => {
                return Ok(Some(Response::View(
                    selected.context("open an item first")?["links"].clone(),
                )));
            }
            "follow" if args.len() == 2 => {
                let address = selected
                    .and_then(|v| v["links"][&args[1]].as_str())
                    .context("unknown relation")?
                    .to_owned();
                return Ok(Some(Response::View(self.open(&address)?)));
            }
            _ => {}
        }
        let cli = Cli::try_parse_from(std::iter::once("tn".into()).chain(args))?;
        ensure!(
            crate::activity::requested(&cli.command).is_none(),
            "use --activity on a standalone command"
        );
        crate::confined::admit(self.home, &cli.command)?;
        ensure!(
            cli.context.is_none() && cli.home.is_none(),
            "choose context and home when starting tn browse"
        );
        ensure!(
            !matches!(
                cli.command,
                Command::Browse
                    | Command::Persona(crate::Identity::Use { .. })
                    | Command::Identity(crate::Identity::Use { .. })
                    | Command::Context(crate::Context::Use { .. })
            ),
            "start a new browser to change contexts"
        );
        ensure!(
            !matches!(
                cli.command,
                Command::Start { .. }
                    | Command::Init { .. }
                    | Command::Stop
                    | Command::Network(
                        crate::Network::Create(_)
                            | crate::Network::Start { .. }
                            | crate::Network::Stop { .. }
                    )
            ),
            "run operator commands outside the browser"
        );
        if let Command::Watch(ref watch) = cli.command {
            ensure!(watch.once, "use watch --once in the browser");
        }
        Ok(Some(execute(self.home, ctx, cli.command)?))
    }
}

// Whitespace and single/double quotes only. There is no shell expansion.
fn words(line: &str) -> Result<Vec<String>> {
    let mut parts = Vec::new();
    let mut quote = None;
    let mut current = String::new();
    for c in line.chars() {
        if Some(c) == quote {
            quote = None;
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c);
        } else if quote.is_none() && c.is_whitespace() {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    ensure!(quote.is_none(), "unfinished quote");
    if !current.is_empty() {
        parts.push(current);
    }
    Ok(parts)
}

pub fn run(
    home: &Home,
    ctx: Option<&crate::local::Pin>,
    output: Output,
) -> Result<std::process::ExitCode> {
    let (context, _) = home.context(ctx)?;
    let mut browser = Browser {
        home,
        context,
        here: Location::default(),
        back: vec![],
    };
    let terminal = io::stdin().is_terminal();
    let mut input = io::stdin().lock().lines();
    let mut status = std::process::ExitCode::SUCCESS;
    loop {
        if terminal {
            let location = browser
                .here
                .item
                .as_ref()
                .or(browser.here.collection.as_ref())
                .map(String::as_str)
                .unwrap_or("");
            eprint!("{} {}> ", browser.context.label(), location);
            io::stderr().flush()?;
        }
        let Some(line) = input.next() else { break };
        let line = line?;
        if matches!(line.trim(), "quit" | "exit") {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        match words(&line).and_then(|args| {
            ensure!(!args.is_empty(), "empty command");
            browser.step(args)
        }) {
            Ok(Some(value)) => {
                if value.print(output)? {
                    status = std::process::ExitCode::from(2);
                }
            }
            Ok(None) => {}
            Err(err) if terminal => eprintln!("{err:#}"),
            Err(err) => return Err(err),
        }
    }
    Ok(status)
}
