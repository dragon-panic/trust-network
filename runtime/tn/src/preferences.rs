//! Preferences never identify an executable or supply authority.
use crate::local::{Home, Pin, label, load, private_dir, save};
use crate::{Response, catalog::Session, display::Summary};
use anyhow::{Context, Result, ensure};
use clap::{Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};
use trust_network::{
    Address, Authority, Credential, Id,
    agent::Application,
    resolution::Lookup,
    resources::{Collection, versioned},
};

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ServicePin {
    pub credential: Credential,
    pub profile: String,
    pub descriptor: Option<Address>,
}
impl ServicePin {
    pub fn verify(&self, network: &Authority) -> Result<trust_network::Record> {
        let route = if let Some(pin) = self.descriptor {
            let (statement, route) = network.detailed_service(self.credential.id, &self.profile)?;
            ensure!(statement.reference()? == pin, "changed service descriptor");
            route
        } else {
            network.locate(self.credential.id, &self.profile)?
        };
        ensure!(
            route.credential == self.credential,
            "changed service credential or descriptor, review before replacing the pin"
        );
        Ok(route)
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub services: BTreeMap<String, ServicePin>,
    pub service_defaults: BTreeMap<String, String>,
    pub apps: BTreeSet<String>,
    pub app_defaults: BTreeMap<String, String>,
    pub collections: BTreeMap<String, Collection>,
    pub groups: BTreeMap<String, Vec<Collection>>,
    pub bookmarks: BTreeMap<String, String>,
}

pub fn read(dir: &Path) -> Result<Preferences> {
    let file = dir.join("preferences");
    if !file.try_exists()? {
        return Ok(Preferences::default());
    }
    load(&file)
}

pub fn update<T>(dir: &Path, change: impl FnOnce(&mut Preferences) -> Result<T>) -> Result<T> {
    private_dir(dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(".preferences.lock"))?;
    lock.lock()?;
    let mut prefs = read(dir)?;
    let value = change(&mut prefs)?;
    save(&dir.join("preferences"), &prefs, true)?;
    Ok(value)
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Include {
    Services,
    Apps,
    Collections,
    Groups,
    Bookmarks,
}

pub fn export(home: &Home, ctx: Option<&Pin>, include: &[Include]) -> Result<Value> {
    let (pin, _) = home.context(ctx)?;
    let prefs = read(&pin.directory(home)?)?;
    let mut fields = json!({});
    for group in include {
        match group {
            Include::Services => {
                fields["services"] = json!(prefs.services);
                fields["service_defaults"] = json!(prefs.service_defaults);
            }
            Include::Apps => {
                fields["apps"] = json!(prefs.apps);
                fields["app_defaults"] = json!(prefs.app_defaults);
            }
            Include::Collections => fields["collections"] = json!(prefs.collections),
            Include::Groups => fields["groups"] = json!(prefs.groups),
            Include::Bookmarks => fields["bookmarks"] = json!(prefs.bookmarks),
        }
    }
    Ok(
        json!({"format":"tn/preferences/1","subject":pin.subject,"issuer":pin.issuer,"preferences":fields}),
    )
}

fn readiness(name: &str, apps: &[Application], pin: &Pin) -> Value {
    let entry = apps.iter().find(|a| a.name == name);
    json!({"name":name,"installed":entry.is_some_and(|a|a.program.is_file()),
        "bound":entry.is_some_and(|a|a.personas.contains(&pin.identity)),
        "selected":entry.is_some_and(|a|a.active.as_ref()==Some(&pin.identity))})
}
pub fn show(home: &Home, ctx: Option<&Pin>) -> Result<Response> {
    let (pin, _) = home.context(ctx)?;
    let prefs = read(&pin.directory(home)?)?;
    let mut last_check = BTreeMap::new();
    for (name, service) in &prefs.services {
        let path = pin
            .directory(home)?
            .join("service-checks")
            .join(Address::of(&serde_json::to_vec(service)?).to_string());
        last_check.insert(
            name,
            load::<String>(&path).unwrap_or_else(|_| "unchecked".into()),
        );
    }
    let installed = home.agent().applications_at(Some(pin.issuer))?;
    let apps: Vec<_> = prefs
        .apps
        .iter()
        .map(|a| readiness(a, &installed, &pin))
        .collect();
    let mut summary = Summary::default();
    summary.field("Context", pin.label());
    summary.field("Persona ID", pin.subject);
    summary.credential("Network", pin.issuer);
    for (name, service) in &prefs.services {
        summary.service(name, service);
        summary.field("Last check", &last_check[name]);
    }
    for (profile, name) in &prefs.service_defaults {
        summary.field("Default service", format!("{profile} → {name}"));
    }
    for app in &apps {
        summary.field(
            "Program",
            format!(
                "{}  installed {}  bound {}  selected {}",
                app["name"].as_str().unwrap_or_default(),
                app["installed"],
                app["bound"],
                app["selected"]
            ),
        );
    }
    for (schema, name) in &prefs.app_defaults {
        summary.field("Default program", format!("{schema} → {name}"));
    }
    for (schema, id) in &prefs.collections {
        summary.field(
            "Collection",
            format!("{schema} → {}/{}", id.subject, id.collection),
        );
    }
    for (group, members) in &prefs.groups {
        summary.field("Group", format!("{group:?}  {} members", members.len()));
        for id in members {
            summary.field("  Collection", format!("{}/{}", id.subject, id.collection));
        }
    }
    for (name, address) in &prefs.bookmarks {
        summary.field("Bookmark", format!("{name:?} → {address:?}"));
    }
    Ok(summary.finish(json!({"context":pin.label(),"subject":pin.subject.to_string(),"network":pin.issuer.id.to_string(),
        "preferences":prefs,"applications":apps,"last_check":last_check})))
}

pub fn favorite(
    home: &Home,
    ctx: Option<&Pin>,
    app: &str,
    forget: bool,
    schema: Option<&str>,
) -> Result<Value> {
    label(app)?;
    let (pin, _) = home.context(ctx)?;
    update(&pin.directory(home)?, |p| {
        if forget {
            ensure!(p.apps.remove(app), "unknown favorite");
            p.app_defaults.retain(|_, name| name != app);
        } else if let Some(schema) = schema {
            ensure!(
                versioned(schema) && p.apps.contains(app),
                "remember a program and supply a versioned schema"
            );
            p.app_defaults.insert(schema.into(), app.into());
        } else {
            p.apps.insert(app.into());
        }
        Ok(json!(app))
    })
}

#[derive(Subcommand)]
pub enum Service {
    /// Pin a credential and exact profile, optionally including a detailed IDS descriptor.
    Add {
        name: String,
        guid: Id,
        #[arg(long)]
        pin_descriptor: bool,
        #[arg(long)]
        profile: String,
    },
    List,
    /// Inspect a saved choice locally or verify the current signed route.
    Show {
        name: String,
        #[arg(long)]
        refresh: bool,
    },
    Remove {
        name: String,
    },
    Default {
        name: String,
        #[arg(long)]
        profile: String,
    },
    /// Check the default IDS for a collection. Execute only a built-in definition query.
    Preview {
        collection: String,
        #[arg(long)]
        schema: String,
        #[arg(long)]
        execute: bool,
    },
}

pub fn service(home: &Home, ctx: Option<&Pin>, action: Service) -> Result<Response> {
    let (pin, network) = home.context(ctx)?;
    let dir = pin.directory(home)?;
    let mut summary = Summary::default();
    match action {
        Service::Add {
            name,
            guid,
            pin_descriptor,
            profile,
        } => {
            label(&name)?;
            let (descriptor, route) = if pin_descriptor {
                let (statement, route) = network.detailed_service(guid, &profile)?;
                (Some(statement.reference()?), route)
            } else {
                (None, network.locate(guid, &profile)?)
            };
            let service = ServicePin {
                credential: route.credential,
                profile,
                descriptor,
            };
            update(&dir, |p| {
                ensure!(!p.services.contains_key(&name), "alias already pinned");
                let view = json!({"name":name,"guid":guid.to_string(),"pin":service});
                summary.service(&name, &service);
                p.services.insert(name, service);
                Ok(summary.finish(view))
            })
        }
        Service::List => {
            let services = read(&dir)?.services;
            for (name, pin) in &services {
                summary.service(name, pin);
            }
            Ok(summary.finish(json!(services)))
        }
        Service::Show { name, refresh } => {
            let p = read(&dir)?;
            let entry = p.services.get(&name).context("unknown service")?;
            let mut view = json!({"name":name,"guid":entry.credential.id.to_string(),"pin":entry,"status":"unchecked"});
            summary.service(&name, entry);
            if refresh {
                let check = entry.verify(&network);
                let path = dir
                    .join("service-checks")
                    .join(Address::of(&serde_json::to_vec(entry)?).to_string());
                save(
                    &path,
                    &if check.is_ok() {
                        "verified"
                    } else {
                        "unavailable"
                    },
                    true,
                )?;
                let route = check?;
                summary.field("Endpoint", route.endpoint.locator()?);
                view["endpoint"] = json!(route.endpoint.locator()?);
                view["status"] = json!("verified");
            }
            summary.field("Status", if refresh { "verified" } else { "unchecked" });
            Ok(summary.finish(view))
        }
        Service::Remove { name } => update(&dir, |p| {
            p.services.remove(&name).context("unknown service")?;
            p.service_defaults.retain(|_, v| v != &name);
            Ok(Response::View(json!(name)))
        }),
        Service::Default { name, profile } => update(&dir, |p| {
            let entry = p.services.get(&name).context("unknown service")?;
            ensure!(entry.profile == profile, "profile mismatch");
            p.service_defaults.insert(profile, name.clone());
            Ok(Response::View(json!(name)))
        }),
        Service::Preview {
            collection,
            schema,
            execute,
        } => preview(home, &pin, &collection, &schema, execute).map(Response::View),
    }
}

fn preview(home: &Home, pin: &Pin, name: &str, schema: &str, execute: bool) -> Result<Value> {
    ensure!(versioned(schema), "invalid schema");
    let session = Session::open(home, Some(pin))?;
    let p = read(&session.dir)?;
    let alias = p.service_defaults.get("ids/2").context("no default IDS")?;
    let entry = p.services.get(alias).context("unknown default service")?;
    ensure!(entry.profile == "ids/2", "wrong service profile");
    let route = entry.verify(&session.network)?;
    let collection = session.collection(name)?;
    let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
    let resolution = session.network.private_lookup(&session.signer, &lookup)?;
    let placement = resolution.body.assignment.context("missing assignment")?;
    ensure!(
        placement.locator.ids == route.credential,
        "assignment differs from preferred provider"
    );
    let installed = home.agent().applications_at(Some(pin.issuer))?;
    let app = p
        .app_defaults
        .get(schema)
        .map(|name| readiness(name, &installed, pin));
    let mut result = json!({"action":"describe collection","persona":pin.identity,"subject":pin.subject.to_string(),
        "network":pin.network,"service":alias,"destination":entry.credential.id.to_string(),
        "endpoint":placement.locator.access_point,"collection":collection.collection.to_string(),"schema":schema,
        "application":app,"requires":["directory lookup","IDS circuit","collection list"],
        "permission":if collection.subject==pin.subject {"owner, circuit checked on dispatch"}else{"list permission unverified"},
        "cost":"unmetered","executed":false});
    if execute {
        ensure!(
            app.as_ref().is_none_or(|a| a["installed"] == true),
            "preferred program unavailable"
        );
        let mut channel = session.network.open_collection_at(
            &session.signer,
            collection,
            Some(route.credential),
        )?;
        let def = channel
            .client()
            .describe(collection)?
            .context("undefined collection")?;
        ensure!(
            def.schemas.iter().any(|s| s == schema),
            "schema outside collection"
        );
        result["definition"] = json!(def);
        result["executed"] = json!(true);
    }
    Ok(result)
}

/// Replace exactly the categories the owner published. Bind approval to
/// the old state, proposed fields, installed policy and selected network.
pub fn restore(home: &Home, pin: &Pin, document: Value, apply: Option<Address>) -> Result<Value> {
    use trust_network::resources::address::ResourceAddress;
    let (_, network) = home.context(Some(pin))?;
    ensure!(
        document["format"] == "tn/preferences/1"
            && document["subject"] == json!(pin.subject)
            && document["issuer"] == json!(pin.issuer),
        "wrong preferences context"
    );
    let fields = document["preferences"]
        .as_object()
        .context("expected preferences")?;
    ensure!(!fields.is_empty(), "no preferences selected");
    for (entries, defaults) in [("apps", "app_defaults"), ("services", "service_defaults")] {
        ensure!(
            fields.contains_key(entries) == fields.contains_key(defaults),
            "partial category"
        );
    }
    let incoming: Preferences = serde_json::from_value(document["preferences"].clone())?;
    for (name, service) in &incoming.services {
        label(name)?;
        service.verify(&network)?;
    }
    for (profile, name) in &incoming.service_defaults {
        ensure!(
            incoming
                .services
                .get(name)
                .is_some_and(|s| s.profile == *profile),
            "unverified default"
        );
    }
    for (schema, name) in &incoming.app_defaults {
        ensure!(
            versioned(schema) && incoming.apps.contains(name),
            "invalid program default"
        );
    }
    for name in incoming.groups.keys().chain(incoming.apps.iter()) {
        label(name)?;
    }
    for schema in incoming.collections.keys() {
        ensure!(versioned(schema), "invalid default schema");
    }
    for (alias, uri) in &incoming.bookmarks {
        for part in alias
            .strip_prefix('@')
            .context("expected bookmark name")?
            .split('/')
        {
            label(part)?;
        }
        let parsed: ResourceAddress = uri.parse()?;
        ensure!(
            parsed.network == Some(pin.issuer.id),
            "untrusted bookmark network"
        );
    }
    let installed = home.agent().applications_at(Some(pin.issuer))?;
    let apps: Vec<_> = incoming
        .apps
        .iter()
        .map(|n| readiness(n, &installed, pin))
        .collect();
    let dir = pin.directory(home)?;
    let review = |p: &mut Preferences| -> Result<Value> {
        let mut next = json!(p);
        let mut changes = json!({});
        for (name, value) in fields {
            if next[name] != *value {
                changes[name] = json!({"before":next[name],"after":value});
                next[name] = value.clone();
            }
        }
        let digest = Address::of(&serde_json::to_vec(&(pin, &*p, &document, &installed))?);
        if let Some(approval) = apply {
            ensure!(approval == digest, "review changed, preview again");
            *p = serde_json::from_value(next)?;
        }
        Ok(
            json!({"changes":changes,"applications":apps,"review":digest.to_string(),"applied":apply.is_some()}),
        )
    };
    if apply.is_some() {
        update(&dir, review)
    } else {
        review(&mut read(&dir)?)
    }
}
