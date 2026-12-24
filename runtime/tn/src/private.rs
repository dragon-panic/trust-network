//! Each collection has a private alias and one atomic local snapshot.
//! Pending records remain signed and stable across timeouts and restarts.
pub mod access;
mod continuity;
pub mod passwords;
use crate::{
    catalog::Session,
    local::{Home, Pin, label, load, names, private_dir, save},
};
use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use trust_network::{
    Address, Credential, Id, Signed, Signer,
    agent::private::{Access, Domain, Output},
    resolution::Assignment,
    resources::{
        Collection, Content, Cursor, Definition, Record, Stored, Target,
        private::{self, SCHEMA},
    },
};

#[derive(Args)]
pub struct Edit {
    name: String,
    file: PathBuf,
    #[arg(long)]
    schema: String,
    #[arg(long, requires = "expected")]
    item: Option<Address>,
    #[arg(long, requires = "item")]
    expected: Option<u64>,
    /// Explicitly keep a pending signed revision without contacting the IDS.
    #[arg(long)]
    offline: bool,
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum CollectionAccess {
    List,
    Subscribe,
    Both,
}

#[derive(Subcommand)]
pub enum Sharing {
    /// Verify the signed history length, including edits and removals.
    Cutoff { name: String },
    /// Copy live heads into a fresh collection and retire this local alias.
    Rollover {
        name: String,
        replacement: String,
        #[arg(long)]
        cutoff: u64,
    },
    /// Freeze history for a verified provider or submit its signed handoff.
    Move {
        name: String,
        service: String,
        #[arg(long, required_unless_present = "handoff", conflicts_with = "handoff")]
        export: Option<PathBuf>,
        #[arg(long)]
        handoff: Option<PathBuf>,
    },
    /// Grant the selected collection rights through inclusive Unix seconds.
    Grant {
        name: String,
        reader: Id,
        #[arg(long, value_enum)]
        access: CollectionAccess,
        #[arg(long)]
        through: u64,
    },
    /// Revoke a specific previously issued grant at the current provider.
    Withdraw { name: String, grant: Address },
    /// Ask the operator to stop disclosing the assignment to this reader.
    Hide {
        name: String,
        reader: Id,
        /// Reuse the saved operation ID after an uncertain outcome.
        #[arg(long)]
        operation: Option<Id>,
    },
    /// Pair a reader for all records under one explicit key version.
    Share {
        name: String,
        request: PathBuf,
        file: PathBuf,
        #[arg(long)]
        version: u32,
        #[arg(long)]
        grant: Address,
        #[arg(long)]
        fingerprint: Address,
    },
    /// Accept a verified reader package into the current context.
    Accept {
        name: String,
        file: PathBuf,
        #[arg(long)]
        fingerprint: Address,
        #[arg(long)]
        cache: bool,
    },
    /// Drop only a local pending revision.
    Discard { name: String, item: Address },
}

#[derive(Subcommand)]
pub enum Action {
    #[command(flatten)]
    Sharing(Sharing),
    #[command(skip)]
    Deposit {
        update: Option<(Address, u64)>,
        offline: bool,
        name: String,
        schema: String,
        value: Vec<u8>,
    },
    /// Assign a random collection on this network. Keep a local encrypted copy only on request.
    Create {
        name: String,
        #[arg(long)]
        cache: bool,
    },
    List,
    Show {
        name: String,
    },
    Put(Edit),
    /// Publish only selected preferences in a new encrypted item.
    Publish {
        name: String,
        #[arg(long, value_enum, value_delimiter = ',', required = true)]
        include: Vec<crate::preferences::Include>,
    },
    /// Review the difference first. Supply the returned review digest to apply it.
    Import {
        name: String,
        item: Address,
        #[arg(long)]
        apply: Option<Address>,
    },
    /// Return an encrypted signed edit for later submission.
    Prepare(Edit),
    /// Retry a prepared edit verbatim.
    Submit {
        name: String,
        file: PathBuf,
    },
    Get {
        name: String,
        item: Address,
        #[arg(long)]
        schema: String,
        #[arg(long)]
        offline: bool,
    },
    Remove {
        name: String,
        item: Address,
        #[arg(long)]
        expected: u64,
        #[arg(long)]
        offline: bool,
    },
    Sync {
        name: String,
    },
    /// Generate an independent key for future edits.
    Rotate {
        name: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    #[serde(default)]
    retired_to: Option<Id>,
    domain: Domain,
    writer: Option<Credential>,
    version: u32,
    cache: bool,
    host: Option<Assignment>,
    cursor: Option<Cursor>,
    records: Vec<Stored>,
    pending: Vec<Signed<Record>>,
    // Keep high-water marks even without a cache. None indicates a missing item.
    seen: std::collections::BTreeMap<String, (u64, Option<Address>)>,
}

impl State {
    fn view(&self, pin: &Pin, name: &str) -> Value {
        json!({"context":pin.label(),"name":name,"retired_to":self.retired_to.map(|id|id.to_string()),"collection":self.domain.collection.collection.to_string(),
            "subject":self.domain.collection.subject.to_string(),"network":pin.issuer.id.to_string(),
            "provider":self.host.as_ref().map(|a|a.locator.ids.id.to_string()),
            "cache":self.cache,"version":self.version,"last_verified":self.seen,
            "pending":self.pending.iter().map(|p|p.body.item.key.to_string()).collect::<Vec<_>>()})
    }

    fn verify(&self, pin: &Pin) -> Result<()> {
        ensure!(
            self.domain.issuer == pin.issuer
                && self.writer.map_or(self.domain.collection.subject, |c| c.id) == pin.subject,
            "wrong collection context"
        );
        Ok(())
    }

    fn owner(&self) -> Result<()> {
        ensure!(
            self.retired_to.is_none(),
            "alias retired, inspect replacement"
        );
        ensure!(
            self.writer
                .is_some_and(|c| c.id == self.domain.collection.subject),
            "reader cannot write"
        );
        Ok(())
    }

    fn queue(&mut self, path: &Path, record: Signed<Record>, offline: bool) -> Result<Value> {
        self.owner()?;
        let body = &record.body;
        let item = body.item.key;
        ensure!(!offline || self.cache, "offline edits require caching");
        ensure!(
            !self.pending.iter().any(|r| r.body.item == body.item),
            "pending edit exists"
        );
        let view = json!({"item":item.to_string(),"revision":body.revision,"pending":true});
        self.pending.push(record);
        save(path, self, true)?;
        Ok(view)
    }

    fn submit(&self, s: &Session, record: &Signed<Record>) -> Result<Value> {
        self.owner()?;
        let c = self.domain.collection;
        let item = c.item(record.body.item.key);
        let exact = Record::verify(record, s.signer.credential(), item, SCHEMA)?;
        ensure!(
            record.body.content == Content::Removed
                || private::version(&record.body)? == self.version,
            "unexpected key version"
        );
        let mut route = s.network.open_collection(&s.signer, c)?;
        let revision = route.revision();
        route.client().submit(revision, record.clone())?;
        Ok(
            json!({"item":item.key.to_string(),"revision":exact.revision,"digest":exact.digest.to_string(),"pending":false}),
        )
    }

    fn refresh(&mut self, s: &Session) -> Result<Vec<Stored>> {
        let c = self.domain.collection;
        let mut route = s.network.open_collection(&s.signer, c)?;
        let host = route
            .resolution()
            .body
            .assignment
            .clone()
            .context("missing assignment")?;
        let mut client = route.client();
        let target = Target::Collection(c);
        let snapshot = client.snapshot(target)?;
        let mut page = snapshot
            .page
            .context("missing collection read permission")?;
        let mut records = Vec::new();
        loop {
            records.extend(page.records);
            let Some(after) = page.next else { break };
            page = client.continue_snapshot(target, snapshot.cursor, after)?;
        }
        let mut next = std::collections::BTreeMap::new();
        for stored in &records {
            let record = &stored.record;
            let id = record.body.item.key.to_string();
            let revision = record.body.revision;
            let digest = record.reference()?;
            ensure!(
                record.body.schema == SCHEMA && private::version(&record.body)? > 0,
                "expected private envelope"
            );
            if let Some((last, prior)) = self.seen.get(&id) {
                ensure!(
                    revision > *last || (revision == *last && *prior == Some(digest)),
                    "older or conflicting revision"
                );
            }
            next.insert(id, (revision, Some(digest)));
        }
        for (id, (revision, _)) in &self.seen {
            next.entry(id.clone()).or_insert((*revision, None));
        }
        self.seen = next;
        self.records = if self.cache {
            records.clone()
        } else {
            Vec::new()
        };
        self.host = Some(host);
        self.cursor = Some(snapshot.cursor);
        self.writer = Some(s.signer.credential());
        Ok(records)
    }

    fn sync(&mut self, s: &Session, path: &Path) -> Result<()> {
        self.refresh(s)?;
        save(path, self, true)?;
        for record in &self.pending {
            if let Some((revision, digest)) = self.seen.get(&record.body.item.key.to_string()) {
                ensure!(
                    (*revision < record.body.revision && digest.is_some())
                        || (*revision == record.body.revision
                            && *digest == Some(record.reference()?))
                        || (digest.is_none() && record.body.content == Content::Removed),
                    "conflicting revision or removal, inspect before discarding the pending edit"
                );
            }
        }
        while let Some(record) = self.pending.first() {
            self.submit(s, record)?;
            self.refresh(s)?;
            self.pending.remove(0);
            save(path, self, true)?;
        }
        Ok(())
    }
}

fn create(home: &Home, pin: &Pin, path: &Path, cache: bool, passwords: bool) -> Result<State> {
    let session = Session::open(home, Some(pin))?;
    let mut state = if path.try_exists()? {
        let state: State = load(path)?;
        state.verify(pin)?;
        ensure!(
            state.cache == cache && state.host.is_none() && state.writer.is_some(),
            "name already in use"
        );
        state
    } else {
        let state = State {
            retired_to: None,
            domain: Domain {
                issuer: pin.issuer,
                collection: Collection {
                    subject: pin.subject,
                    collection: Id::new()?,
                },
            },
            writer: Some(session.signer.credential()),
            version: 0,
            cache,
            host: None,
            cursor: None,
            records: vec![],
            pending: vec![],
            seen: Default::default(),
        };
        save(path, &state, false)?;
        state
    };
    let c = state.domain.collection;
    if state.version == 0 {
        state.version = if passwords {
            use trust_network::agent::secrets::{Operation, Outcome};
            let Outcome::Status { version, .. } =
                home.agent().secrets(state.domain, Operation::Create)?
            else {
                anyhow::bail!("expected password vault")
            };
            version
        } else {
            let Output::Version(v) = home.agent().private(state.domain, Access::Initialize)? else {
                anyhow::bail!("expected key version")
            };
            v
        };
        save(path, &state, true)?;
    }
    trust_network::local_operator::assign(&session.network, &session.signer, c)?;
    let definition = Definition {
        collection: c,
        metadata: Default::default(),
        schemas: vec![SCHEMA.into()],
    };
    session
        .network
        .open_collection(&session.signer, c)?
        .client()
        .define(definition)?;
    state.refresh(&session)?;
    save(path, &state, true)?;
    Ok(state)
}

pub fn run(home: &Home, ctx: Option<&Pin>, action: Action) -> Result<Value> {
    let (pin, _) = home.context(ctx)?;
    let dir = pin.directory(home)?.join("private");
    private_dir(&dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(".lock"))?;
    lock.lock()?;
    let (action, import) = match action {
        Action::Import { name, item, apply } => (
            Action::Get {
                name,
                item,
                schema: "tn/preferences/1".into(),
                offline: false,
            },
            Some(apply),
        ),
        action => (action, None),
    };
    let name = match &action {
        Action::Sharing(a) => return sharing(home, &pin, &dir, a, false),
        Action::Deposit { name, .. } => name.clone(),
        Action::List => {
            let mut rows = vec![];
            for name in names(&dir)? {
                let state: State = load(&dir.join(&name))?;
                state.verify(&pin)?;
                rows.push(state.view(&pin, &name));
            }
            return Ok(json!(rows));
        }
        Action::Create { name, cache } => {
            let state = create(home, &pin, &dir.join(label(name)?), *cache, false)?;
            return Ok(state.view(&pin, name));
        }
        Action::Publish { name, .. }
        | Action::Import { name, .. }
        | Action::Show { name }
        | Action::Rotate { name }
        | Action::Sync { name }
        | Action::Get { name, .. }
        | Action::Remove { name, .. }
        | Action::Submit { name, .. } => name.clone(),
        Action::Put(e) | Action::Prepare(e) => e.name.clone(),
    };
    let path = dir.join(label(&name)?);
    let mut state: State = load(&path)?;
    state.verify(&pin)?;
    let c = state.domain.collection;
    ensure!(
        state.host.is_some() || state.writer.is_none(),
        "creation incomplete, retry create"
    );
    let session = || Session::open(home, Some(&pin));
    let agent = home.agent();
    let prepare = matches!(action, Action::Prepare(_));
    let (record, offline) = match action {
        Action::Sharing(_) | Action::Import { .. } | Action::List | Action::Create { .. } => {
            unreachable!()
        }
        Action::Show { .. } => return Ok(state.view(&pin, &name)),
        Action::Sync { .. } => {
            state.sync(&session()?, &path)?;
            return Ok(state.view(&pin, &name));
        }
        Action::Rotate { .. } => {
            state.owner()?;
            ensure!(state.pending.is_empty(), "resolve pending edits first");
            let Output::Version(version) = agent.private(
                state.domain,
                Access::Rotate {
                    current: state.version,
                },
            )?
            else {
                anyhow::bail!("expected key version")
            };
            state.version = version;
            save(&path, &state, true)?;
            return Ok(state.view(&pin, &name));
        }
        Action::Get {
            item,
            schema,
            offline,
            ..
        } => {
            let stored = if offline {
                ensure!(state.cache, "offline cache disabled");
                state
                    .records
                    .iter()
                    .find(|r| r.record.body.item == c.item(item))
                    .context("no cached value")?
                    .clone()
            } else {
                let s = session()?;
                let records = state.refresh(&s)?;
                save(&path, &state, true)?;
                records
                    .into_iter()
                    .find(|r| r.record.body.item == c.item(item))
                    .context("item unavailable")?
            };
            let verified = stored.verify_at(
                state.domain.issuer,
                state.host.as_ref().context("missing placement")?,
                c.item(item),
                SCHEMA,
            )?;
            ensure!(
                state.seen.get(&item.to_string())
                    == Some(&(verified.revision, Some(verified.digest))),
                "stale or changed record, refresh"
            );
            let Output::Opened(data) = agent.private(
                state.domain,
                Access::Read {
                    stored: Box::new(stored),
                    schema,
                },
            )?
            else {
                anyhow::bail!("expected private data")
            };
            if let Some(apply) = import {
                return crate::preferences::restore(
                    home,
                    &pin,
                    serde_json::from_slice(&data)?,
                    apply,
                );
            }
            let value = match String::from_utf8(data) {
                Ok(text) => json!(text),
                Err(error) => json!(error.into_bytes()),
            };
            return Ok(
                json!({"item":item.to_string(),"revision":verified.revision,"cached":offline,"value":value,
            "pending":state.pending.iter().any(|p|p.body.item==c.item(item))}),
            );
        }
        Action::Submit { file, .. } => {
            return state.submit(
                &session()?,
                &serde_json::from_value(load::<Value>(&file)?["edit"].take())?,
            );
        }
        Action::Remove {
            item,
            expected,
            offline,
            ..
        } => (
            Record {
                item: c.item(item),
                schema: SCHEMA.to_owned(),
                revision: expected.checked_add(1).context("revision exhausted")?,
                content: Content::Removed,
            },
            offline,
        ),
        action @ (Action::Deposit { .. }
        | Action::Publish { .. }
        | Action::Put(_)
        | Action::Prepare(_)) => {
            state.owner()?;
            let (key, expected, schema, value, offline) = match action {
                Action::Deposit {
                    schema,
                    value,
                    update,
                    offline,
                    ..
                } => (
                    update.map(|u| u.0),
                    update.map_or(0, |u| u.1),
                    schema,
                    value,
                    offline,
                ),
                Action::Publish { include, .. } => (
                    None,
                    0,
                    "tn/preferences/1".to_owned(),
                    serde_json::to_vec(&crate::preferences::export(home, Some(&pin), &include)?)?,
                    false,
                ),
                Action::Put(e) | Action::Prepare(e) => {
                    ensure!(
                        fs::metadata(&e.file)?.len()
                            <= trust_network::resources::MAX_VALUE_BYTES as u64,
                        "private value too large"
                    );
                    (
                        e.item,
                        e.expected.unwrap_or_default(),
                        e.schema,
                        fs::read(e.file)?,
                        e.offline,
                    )
                }
                _ => unreachable!(),
            };
            ensure!(
                value.len()
                    <= trust_network::resources::MAX_VALUE_BYTES
                        .saturating_sub(private::OVERHEAD + schema.len()),
                "private value too large"
            );
            let key = match key {
                Some(k) => k,
                None => Address::of(&serde_json::to_vec(&(Id::new()?, Id::new()?))?),
            };
            let Output::Prepared(record) = agent.private(
                state.domain,
                Access::Seal {
                    key,
                    expected,
                    schema,
                    value,
                },
            )?
            else {
                anyhow::bail!("expected encrypted edit")
            };
            ensure!(
                record.item == c.item(key)
                    && record.revision.checked_sub(1) == Some(expected)
                    && private::version(&record)? == state.version,
                "unexpected prepared edit"
            );
            (*record, offline)
        }
    };
    state.owner()?;
    let writer = if offline {
        state.writer.context("sync before editing offline")?
    } else {
        session()?.signer.credential()
    };
    let signer = home.recognized(&pin.identity, writer)?.1;
    let signed = signer.sign(record)?;
    if prepare {
        return Ok(json!({"edit":signed}));
    }
    ensure!(
        offline || state.pending.is_empty(),
        "resolve pending edits before writing"
    );
    let mut result = state.queue(&path, signed, offline)?;
    if !offline {
        state.sync(&session()?, &path)?;
        result["pending"] = json!(false);
    }
    Ok(result)
}

fn sharing(home: &Home, pin: &Pin, dir: &Path, action: &Sharing, passwords: bool) -> Result<Value> {
    let name = match action {
        Sharing::Accept {
            name,
            file,
            fingerprint,
            cache,
        } => return accept_reader(home, pin, name, file, *fingerprint, *cache, passwords),
        Sharing::Rollover { name, .. }
        | Sharing::Cutoff { name }
        | Sharing::Share { name, .. }
        | Sharing::Move { name, .. }
        | Sharing::Grant { name, .. }
        | Sharing::Hide { name, .. }
        | Sharing::Withdraw { name, .. }
        | Sharing::Discard { name, .. } => name,
    };
    let path = dir.join(label(name)?);
    let mut state: State = load(&path)?;
    state.verify(pin)?;
    if !matches!(
        action,
        Sharing::Withdraw { .. } | Sharing::Hide { .. } | Sharing::Cutoff { .. }
    ) {
        state.owner()?;
    } else {
        ensure!(
            state.domain.collection.subject == pin.subject,
            "expected owner"
        );
    }
    let c = state.domain.collection;
    let agent = home.agent();
    if passwords {
        agent.secrets(
            state.domain,
            trust_network::agent::secrets::Operation::Status,
        )?;
    }
    let session = || Session::open(home, Some(pin));
    match action {
        Sharing::Accept { .. } => unreachable!(),
        Sharing::Cutoff { .. } => continuity::cutoff(&session()?, &state),
        Sharing::Rollover {
            replacement,
            cutoff,
            ..
        } => continuity::rollover(
            home,
            pin,
            &path,
            &mut state,
            replacement,
            *cutoff,
            passwords,
        ),
        Sharing::Share {
            request,
            file,
            version,
            grant,
            fingerprint,
            ..
        } => {
            let s = session()?;
            let dir = s.dir.join("reader-grants");
            ensure!(
                !dir.join(format!("withdrawn-{grant}")).try_exists()?
                    && !dir.join(format!("pending-{grant}")).try_exists()?,
                "withdrawn grant"
            );
            let (details, signed): (Reader, Signed<Grant>) = load(&dir.join(grant.to_string()))?;
            ensure!(
                details.access.can_list()
                    && details.grant()? == signed.body
                    && signed.reference()? == *grant
                    && details.collection == c,
                "wrong grant"
            );
            s.network
                .open_collection_at(&s.signer, c, Some(details.provider))?;
            let op = Operation::Share {
                recipient: load(request)?,
                expected: *fingerprint,
                passwords,
                domain: state.domain,
                version: *version,
                grant: Box::new(signed),
            };
            let Outcome::Sent(package) = agent.transfer(op)? else {
                anyhow::bail!("expected encrypted package")
            };
            save_transfer(file.clone(), &package)?;
            Ok(json!({"fingerprint":transfer::fingerprint(&package)?.to_string()}))
        }
        Sharing::Move {
            service,
            export,
            handoff,
            ..
        } => {
            ensure!(
                state.pending.is_empty(),
                "resolve pending edits before moving"
            );
            let s = session()?;
            let switching = handoff.is_some();
            let result = relocate(&s, c, service, export.clone(), handoff.clone())?;
            if !switching {
                return Ok(result);
            }
            state.refresh(&s)?;
            save(&path, &state, true)?;
            Ok(result)
        }
        Sharing::Grant {
            reader,
            through,
            access,
            ..
        } => {
            let access = match access {
                CollectionAccess::List => ReaderAccess::List,
                CollectionAccess::Subscribe => ReaderAccess::Subscribe,
                CollectionAccess::Both => ReaderAccess::ListAndSubscribe,
            };
            grant_reader(&session()?, c, access, *reader, *through, None)
        }
        Sharing::Withdraw { grant, .. } => withdraw(&session()?, c, *grant),
        Sharing::Hide {
            reader, operation, ..
        } => {
            let mut result = lookup_permission(home, &session()?, *operation, c, *reader, false)?;
            result["hidden"] = json!(reader.to_string());
            Ok(result)
        }
        Sharing::Discard { item, .. } => {
            let index = state
                .pending
                .iter()
                .position(|r| r.body.item == c.item(*item))
                .context("no pending edit")?;
            state.pending.remove(index);
            save(&path, &state, true)?;
            Ok(state.view(pin, name))
        }
    }
}

fn lookup_permission(
    home: &Home,
    session: &Session,
    operation: Option<Id>,
    collection: Collection,
    reader: Id,
    allowed: bool,
) -> Result<Value> {
    let network = &session.network;
    let operation = home.permission(
        network.issuer,
        operation,
        ("PermitLookup", collection, reader, allowed),
    )?;
    let receipt = local_operator::permit_lookup(network, operation, collection, reader, allowed)
        .with_context(|| format!("lookup request failed, retry with --operation {operation}"))?;
    Ok(json!({"operation":operation.to_string(),"visible":allowed,"receipt":receipt}))
}

fn relocate(
    s: &Session,
    c: Collection,
    name: &str,
    export: Option<PathBuf>,
    handoff: Option<PathBuf>,
) -> Result<Value> {
    use trust_network::{
        local_operator::{Request, apply},
        resolution::Locator,
        resources::transfer::Handoff,
    };
    let p = crate::preferences::read(&s.dir)?;
    let service = p
        .services
        .get(name)
        .context("pin the replacement IDS with service add")?;
    ensure!(service.profile == "ids/2", "expected an IDS");
    let route = service.verify(&s.network)?;
    let destination = Locator {
        ids: route.credential,
        access_point: route.endpoint.locator()?,
    };
    let mut source = s.network.open_collection(&s.signer, c)?;
    let assignment = source
        .resolution()
        .body
        .assignment
        .clone()
        .context("missing placement")?;
    if let Some(file) = export {
        let file = std::path::absolute(file)?;
        ensure!(
            !file.try_exists()? && destination.ids != assignment.locator.ids,
            "existing file or same destination"
        );
        private_dir(file.parent().context("missing parent")?)?;
        apply(
            &s.network,
            Request::Admit {
                operation: Id::for_obligation(Address::of(&serde_json::to_vec(&(
                    "move/admit/1",
                    c,
                    &assignment,
                    &destination,
                ))?)),
                actor: s.signer.id(),
                provider: destination.ids,
            },
        )?;
        drop(s.network.channel(&s.signer, destination.ids, "ids/2")?);
        let package = source.client().export(c, &assignment, Some(destination))?;
        save(&file, &package, false)?;
        return Ok(
            json!({"status":"frozen","cutoff":package.checkpoint.body.revision,"checkpoint":package.checkpoint.reference()?.to_string()}),
        );
    }
    let proof: Handoff = load(&handoff.context("supply a handoff")?)?;
    ensure!(
        proof.checkpoint.body.collection == c
            && proof.destination(s.network.issuer, &proof.checkpoint.body.source)? == &destination,
        "handoff outside selected collection or destination"
    );
    apply(&s.network, Request::Switch(Box::new(proof)))?;
    let verified = s
        .network
        .open_collection_at(&s.signer, c, Some(destination.ids))?;
    Ok(json!({"provider":destination.ids.id.to_string(),"assignment_revision":verified.revision()}))
}

use trust_network::{
    agent::reader::{Access as ReaderAccess, Reader},
    authorization::Grant,
    local_operator,
};

fn grant_reader(
    s: &Session,
    c: Collection,
    access: ReaderAccess,
    reader: Id,
    through: u64,
    reviewed: Option<Credential>,
) -> Result<Value> {
    use local_operator::{Request, apply};
    if reviewed.is_none() {
        s.network.resolve(reader)?;
    }
    let mut route = s.network.open_collection_at(&s.signer, c, reviewed)?;
    let provider = route
        .resolution()
        .body
        .assignment
        .as_ref()
        .context("missing assignment")?
        .locator
        .ids;
    let dir = s.dir.join("reader-grants");
    let request = Address::of(&serde_json::to_vec(&(
        c, provider, reader, through, access,
    ))?);
    let target = access.target(c);
    let path = dir.join(format!("request-{request}"));
    let pair: (Reader, Signed<Grant>) = if path.try_exists()? {
        load(&path)?
    } else {
        let details = Reader {
            network: s.network.issuer,
            access,
            collection: c,
            provider,
            reader,
            issuance: Id::new()?,
            through,
        };
        let signed = s.signer.grant_reader(details.clone())?;
        let pair = (details, signed);
        save(&path, &pair, false)?;
        pair
    };
    let (details, grant) = &pair;
    ensure!(
        details.network == s.network.issuer
            && details.collection == c
            && details.provider == provider
            && details.reader == reader
            && details.access == access
            && details.through == through
            && details.grant()? == grant.body,
        "grant conflict"
    );
    grant.verify(s.signer.credential())?;
    let reference = grant.reference()?;
    save(&dir.join(reference.to_string()), &pair, true)?;
    if access.item().is_none() {
        apply(
            &s.network,
            Request::Admit {
                operation: details.issuance,
                actor: reader,
                provider,
            },
        )?;
        apply(
            &s.network,
            Request::Lookup {
                operation: details.issuance,
                collection: c,
                reader,
                allowed: true,
            },
        )?;
    }
    let accepted = route.client().grant(target, grant.clone())?;
    Ok(
        json!({"grant":accepted.to_string(),"rights":grant.body.rights,"reader":reader.to_string(),"through":through,"keys":0}),
    )
}

fn withdraw(s: &Session, c: Collection, reference: Address) -> Result<Value> {
    let dir = s.dir.join("reader-grants");
    let (details, grant): (Reader, Signed<Grant>) = load(&dir.join(reference.to_string()))?;
    ensure!(
        details.network == s.network.issuer
            && details.collection == c
            && grant.reference()? == reference,
        "wrong grant reference"
    );
    save(&dir.join(format!("pending-{reference}")), &reference, true)?;
    let mut route = s
        .network
        .open_collection_at(&s.signer, c, Some(details.provider))?;
    let claim = s.signer.withdraw_reader(details, grant)?;
    let receipt = route.client().withdraw(c, claim)?;
    save(&dir.join(format!("withdrawn-{reference}")), &receipt, true)?;
    Ok(json!({"withdrawn":reference.to_string(),"receipt":receipt}))
}

use trust_network::agent::transfer::{self, Operation, Outcome};
pub fn save_transfer(path: PathBuf, value: &impl Serialize) -> Result<()> {
    let file = std::path::absolute(path)?;
    let parent = file
        .parent()
        .context("invalid destination")?
        .canonicalize()?;
    save(
        &parent.join(file.file_name().context("missing filename")?),
        value,
        false,
    )
}

pub fn receive(home: &Home, path: PathBuf, seconds: u64) -> Result<Value> {
    let Outcome::Request(request) = home.agent().transfer(Operation::Receive { seconds })? else {
        anyhow::bail!("expected request")
    };
    save_transfer(path, &request)?;
    Ok(
        json!({"transaction":request.transaction.to_string(),"fingerprint":transfer::fingerprint(&request)?.to_string(),"expires":request.expires}),
    )
}

fn accept_reader(
    home: &Home,
    pin: &Pin,
    name: &str,
    file: &Path,
    expected: Address,
    cache: bool,
    passwords: bool,
) -> Result<Value> {
    ensure!(!passwords || !cache, "vault reads require live access");
    let s = Session::open(home, Some(pin))?;
    let path = s
        .dir
        .join(if passwords { "vaults" } else { "private" })
        .join(label(name)?);
    let mut prior = path
        .try_exists()?
        .then(|| load::<State>(&path))
        .transpose()?;
    if let Some(state) = &prior {
        state.verify(pin)?;
        ensure!(
            state.domain.collection.subject != pin.subject && state.cache == cache,
            "conflicting alias or cache policy"
        );
    }
    let op = Operation::Accept {
        passwords,
        package: load(file)?,
        expected,
        reader: s.signer.credential(),
        issuer: pin.issuer,
    };
    let Outcome::Shared(info) = home.agent().transfer(op)? else {
        anyhow::bail!("wrong transfer type")
    };
    ensure!(
        info.domain.issuer == pin.issuer && info.reader == pin.subject,
        "wrong recipient"
    );
    let mut state = if let Some(mut state) = prior.take() {
        ensure!(
            state.domain == info.domain,
            "different collection, choose another local name"
        );
        state.version = state.version.max(info.version);
        state
    } else {
        State {
            retired_to: None,
            domain: info.domain,
            writer: Some(s.signer.credential()),
            version: info.version,
            cache,
            host: None,
            cursor: None,
            records: vec![],
            pending: vec![],
            seen: Default::default(),
        }
    };
    state.refresh(&s)?;
    save(&path, &state, true)?;
    Ok(state.view(pin, name))
}

pub fn check_reader(s: &Session, name: &str, reference: Address, subject: Id) -> Result<Id> {
    let state: State = load(&s.dir.join("private").join(label(name)?))?;
    state.owner()?;
    let dir = s.dir.join("reader-grants");
    let (details, signed): (Reader, Signed<Grant>) = load(&dir.join(reference.to_string()))?;
    let c = state.domain.collection;
    ensure!(
        signed.reference()? == reference
            && !dir.join(format!("withdrawn-{reference}")).try_exists()?
            && details.collection == c
            && details.access.can_list()
            && details.grant()? == signed.body
            && signed.issuer.id == c.subject
            && details.reader != subject
            && details.through
                >= std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_secs(),
        "need an independent live reader"
    );
    signed.verify(signed.issuer)?;
    s.network.resolve(details.reader)?;
    s.network
        .open_collection_at(&s.signer, c, Some(details.provider))?;
    Ok(details.reader)
}

pub fn choices(dir: &Path, pin: &Pin) -> Result<Vec<transfer::AccessKey>> {
    let directory = dir.join("private");
    let mut result = vec![];
    for name in names(&directory)? {
        let state: State = load(&directory.join(&name))?;
        state.verify(pin)?;
        if state.domain.collection.subject == pin.subject && state.version > 0 {
            result.push(transfer::AccessKey {
                name,
                domain: state.domain,
                version: state.version,
            });
        }
    }
    Ok(result)
}

pub fn received(home: &Home, pin: &Pin, key: &transfer::AccessKey) -> Result<()> {
    ensure!(
        key.domain.collection.subject == pin.subject && key.domain.issuer == pin.issuer,
        "wrong context"
    );
    let dir = pin.directory(home)?.join("private");
    private_dir(&dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(".lock"))?;
    lock.lock()?;
    let path = dir.join(label(&key.name)?);
    let state = if path.try_exists()? {
        let mut state: State = load(&path)?;
        ensure!(state.domain == key.domain, "conflicting local alias");
        state.version = state.version.max(key.version);
        state
    } else {
        State {
            retired_to: None,
            domain: key.domain,
            writer: None,
            version: key.version,
            cache: false,
            host: None,
            cursor: None,
            records: vec![],
            pending: vec![],
            seen: Default::default(),
        }
    };
    save(&path, &state, true)
}
