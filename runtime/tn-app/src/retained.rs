//! Offline owner review. Never start a desktop, read a guest file or open a circuit.
use anyhow::{Context, Result, bail, ensure};
use local_storage::Installation;
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    io::{self, Write},
    os::unix::fs::MetadataExt,
    path::Path,
    time::UNIX_EPOCH,
};
use trust_network::{
    Address, Credential,
    activity::{Recipient, Scope},
    activity_sync::retained::Copy as OwnerCopy,
};

pub const USAGE: &str = "tn-app retained DIR NETWORK OWNER COLLECTION {inventory | select UNIX_SECONDS} [--resource SCOPE] [--recipient PARTY]
tn-app retained DIR NETWORK OWNER COLLECTION clear TOKEN
  NETWORK and OWNER are GUID:HEX_PUBLIC_KEY. Use inventory to see scope and party labels.";

fn pin(arg: &str) -> Result<Credential> {
    let (id, key) = arg.split_once(':').context(USAGE)?;
    Ok(Credential {
        id: id.parse()?,
        key: *key.parse::<Address>()?.as_bytes(),
    })
}

fn resource(scope: Scope) -> String {
    match scope {
        Scope::Item(id) => format!("Item:{id}"),
        Scope::Collection(id) => format!("Collection:{id}"),
        Scope::Order(id) => format!("Order:{id}"),
        Scope::Session | Scope::Persona | Scope::Unknown => format!("{scope:?}"),
    }
}

fn party(recipient: Recipient) -> String {
    use Recipient::*;
    match recipient {
        Irs(id) => format!("Irs:{id}"),
        Ids(id) => format!("Ids:{id}"),
        Contributions(id) => format!("Contributions:{id}"),
        Group(id) => format!("Group:{id}"),
        Channel(id) => format!("Channel:{id}"),
        Directory(id) => format!("Directory:{id}"),
        Archive(id) => format!("Archive:{id}"),
        Collection(id) => format!("Collection:{id}"),
        SimulatedDesk(id) => format!("SimulatedDesk:{id}"),
        Guest(guest) => format!("Guest:{guest:?}"),
        Local | Agent | Output => format!("{recipient:?}"),
    }
}

#[derive(Default)]
struct Query {
    day: Option<u64>,
    scope: Option<Scope>,
    recipient: Option<Recipient>,
}

impl Query {
    fn parse(args: &[&str]) -> Result<Self> {
        let (day, mut rest) = match args {
            ["inventory", rest @ ..] => (None, rest),
            ["select", time, rest @ ..] => (Some(time.parse()?), rest),
            _ => bail!(USAGE),
        };
        let mut query = Self {
            day,
            ..Self::default()
        };
        while let [flag, value, tail @ ..] = rest {
            use serde_json::json;
            match *flag {
                "--resource" if query.scope.is_none() => {
                    query.scope = Some(match value.split_once(':') {
                        Some(("Item", id)) => Scope::Item(id.parse()?),
                        Some(("Order", id)) => Scope::Order(id.parse()?),
                        Some(("Collection", id)) => Scope::Collection(id.parse()?),
                        _ => serde_json::from_value(json!(value))?,
                    });
                }
                "--recipient" if query.recipient.is_none() => {
                    let label = match value.split_once(':') {
                        Some(("Guest", name)) => json!({"Guest": name}),
                        Some((kind, id)) => json!({kind: id.parse::<trust_network::Id>()?}),
                        None => json!(value),
                    };
                    query.recipient = Some(serde_json::from_value(label)?);
                }
                _ => bail!(USAGE),
            }
            rest = tail;
        }
        ensure!(rest.is_empty(), USAGE);
        Ok(query)
    }

    fn show(&self, copy: &OwnerCopy, token: Address, now: u64, mut out: impl Write) -> Result<()> {
        let inv = copy.inventory(now, self.scope, self.recipient, &[]);
        writeln!(
            out,
            "Offline owner copy. Access requires this installation's private storage and key. Live rights unchecked."
        )?;
        writeln!(
            out,
            "Network {}  owner {}  collection {}",
            copy.route.network, inv.owner.id, copy.route.collection.collection
        )?;
        let age = inv.age.map_or_else(
            || "unknown (clock skew)".to_string(),
            |s| format!("{s} seconds"),
        );
        writeln!(
            out,
            "Refreshed {}  age {age}  times in Unix seconds (UTC)",
            inv.refreshed
        )?;
        writeln!(
            out,
            "Last IDS {}  assignment {}  head {}",
            inv.provider.id, copy.route.assignment, inv.head
        )?;
        if let Some(t) = inv.terms {
            writeln!(
                out,
                "IDS terms {} bytes  minimum {} batches / {} seconds  expiry {}  summary required {}",
                t.bytes,
                t.minimum_batches,
                t.minimum_seconds,
                t.expire_seconds
                    .map_or_else(|| "none".to_owned(), |s| format!("{s} seconds")),
                t.require_summary
            )?;
        } else {
            writeln!(out, "IDS terms unavailable")?;
        }
        writeln!(
            out,
            "Collection history retired {}  summaries {}  omitted without replacement {}  gaps {}  truncated {}",
            inv.retired, inv.summary_count, inv.omitted, copy.gaps, copy.truncated
        )?;
        if inv.omitted || copy.gaps > 0 || copy.truncated > 0 {
            writeln!(
                out,
                "Incomplete history. Missing observations may have unknown dates."
            )?;
        }
        writeln!(
            out,
            "Other installations, pending uploads, backups and Archive agreements unknown. No independent reports."
        )?;
        writeln!(
            out,
            "Reporting devices and possible recipients describe past activity. Current possession unknown."
        )?;
        if let Some(time) = self.day {
            let day = copy.select(time, self.scope, self.recipient);
            writeln!(
                out,
                "Observed day {}  coverage {:?}  incomplete {}",
                time - time % 86400,
                day.coverage,
                day.incomplete
            )?;
            let totals = day.totals;
            writeln!(
                out,
                "Actions {}  sent {}  accepted {}  simulated credits {}  unresolved {}",
                totals.actions,
                totals.sent,
                totals.accepted,
                totals.simulated_credits,
                totals.unresolved
            )?;
            for row in day.rows {
                writeln!(
                    out,
                    "{}  {}  device {}  observed {}  IDS received {}  disclosed {:?}  unresolved {}  simulated credits {}",
                    resource(row.scope),
                    party(row.recipient),
                    row.device,
                    row.observed,
                    row.received,
                    row.disclosed,
                    row.totals.unresolved,
                    row.totals.simulated_credits
                )?;
                let evidence = copy
                    .evidence
                    .iter()
                    .find(|e| e.batch == row.batch)
                    .context("missing retained batch evidence")?;
                let kind = if row.summarized { "Summary" } else { "Detail" };
                writeln!(
                    out,
                    "{kind} {}  index {}  accepting IDS {}  accepted at {}",
                    row.batch, evidence.index, evidence.provider.id, evidence.accepted_at
                )?;
            }
        } else {
            writeln!(out, "All matching days  unresolved {}", inv.unresolved)?;
            for reporter in inv.reporters {
                writeln!(out, "Reporting device {reporter}")?;
            }
            for recipient in inv.possible_recipients {
                writeln!(out, "Possible recipient {}", party(recipient))?;
            }
            let entries: BTreeSet<_> = copy
                .rows
                .iter()
                .filter(|row| {
                    self.scope.is_none_or(|s| s == row.scope)
                        && self.recipient.is_none_or(|r| r == row.recipient)
                })
                .map(|row| (row.observed, row.scope, row.recipient))
                .collect();
            if entries.is_empty() {
                writeln!(out, "No matching evidence")?;
            }
            for (day, scope, recipient) in entries {
                writeln!(
                    out,
                    "Observed {day}  {}  {}",
                    resource(scope),
                    party(recipient)
                )?;
            }
            if self.scope.is_none() && self.recipient.is_none() {
                writeln!(
                    out,
                    "Clear removes this entire local review only. It leaves the outbox, drafts, audit, grants, obligations and recovery intact."
                )?;
                writeln!(
                    out,
                    "Retiring IDS history and ending an Archive agreement are separate decisions. Other copies may remain."
                )?;
                writeln!(out, "Clear token {token}")?;
            }
        }
        Ok(())
    }
}

pub fn run(args: &[OsString]) -> Result<()> {
    let [dir, network, owner, collection, args @ ..] = args else {
        bail!(USAGE)
    };
    let dir = Path::new(dir);
    let network = pin(network.to_str().context(USAGE)?)?;
    let owner = pin(owner.to_str().context(USAGE)?)?;
    let collection = collection
        .to_str()
        .context(USAGE)?
        .parse::<trust_network::Id>()?;
    let args = args
        .iter()
        .map(|arg| arg.to_str().context(USAGE))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        fs::symlink_metadata(dir)?.uid() == fs::metadata("/proc/self")?.uid(),
        "expected your own installation"
    );
    let space = Installation::existing_scope(dir, network, owner.id, "host/activity")?;
    let _lock = space.lock()?;
    let (mut bytes, version) = space
        .load_versioned::<Vec<u8>>("copy")?
        .context("no local review copy")?;
    let result = OwnerCopy::decode(&bytes);
    crypto::wipe(&mut bytes);
    let copy = result?;
    // Offline there is no current provider pin. Match the full local owner
    // and collection, and report the saved route only as historical evidence.
    ensure!(
        copy.owner == owner
            && copy.route.network == network.id
            && copy.route.collection.subject == owner.id
            && copy.route.collection.collection == collection
            && copy.route.assignment > 0,
        "unrelated activity cache"
    );
    let mut out = io::stdout().lock();
    if let ["clear", expected] = &args[..] {
        ensure!(
            expected.parse::<Address>()? == version,
            "review changed or wrong copy, inspect inventory again"
        );
        drop(copy);
        space.remove("copy")?;
        writeln!(
            out,
            "Cleared this local review only. IDS history, Archive agreements and other copies are unchanged."
        )?;
        return Ok(());
    }
    Query::parse(&args)?.show(&copy, version, UNIX_EPOCH.elapsed()?.as_secs(), out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{Id, Wallet, contributions::Route, resources::Collection};

    #[test]
    fn filters_round_trip_and_never_narrow_a_clear() -> Result<()> {
        let label = party(Recipient::Guest(trust_network::activity::Guest::Notes));
        let order = Scope::order(Id::new()?);
        let query = Query::parse(&[
            "select",
            "1",
            "--resource",
            &resource(order),
            "--recipient",
            &label,
        ])?;
        assert_eq!(query.scope, Some(order));
        assert_eq!(party(query.recipient.unwrap()), label);
        assert!(
            Query::parse(&["inventory", "--recipient", "Local", "--recipient", "Agent"]).is_err()
        );
        assert!(Query::parse(&["clear", "token", "--resource", "Session"]).is_err());
        Ok(())
    }

    #[test]
    fn unknown_observation_dates_and_clock_skew_survive_filtering() -> Result<()> {
        let owner = Wallet::new()?.credential();
        let copy = OwnerCopy {
            owner,
            terms: None,
            evidence: vec![],
            route: Route {
                network: Id::new()?,
                collection: Collection::named(owner.id, "activity"),
                provider: Wallet::new()?.credential(),
                assignment: 1,
            },
            head: 4,
            epoch: Some(Address::of(b"retirement")),
            omitted: true,
            refreshed: 100,
            summaries: vec![],
            gaps: 2,
            truncated: 1,
            events: vec![],
            rows: vec![],
        };
        let mut out = Vec::new();
        Query::parse(&["select", "1", "--recipient", "Agent"])?.show(
            &copy,
            Address::of(b"test"),
            99,
            &mut out,
        )?;
        let text = String::from_utf8(out)?;
        assert!(text.contains("age unknown (clock skew)"));
        assert!(text.contains("omitted without replacement true  gaps 2  truncated 1"));
        assert!(text.contains("coverage Missing  incomplete true"));
        assert!(!text.contains("Clear token"));
        Ok(())
    }
}
