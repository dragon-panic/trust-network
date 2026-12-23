//! Only independently encrypted packages cross this management boundary.
use crate::{
    catalog::Session,
    local::{Home, Pin, label, load, names, save},
    private::{self, Action},
};
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::path::PathBuf;
use trust_network::{
    Address,
    agent::backup::{Operation, Outcome, Package},
};

const SCHEMA: &str = "tn/software-key/1";

#[derive(Args)]
pub struct Save {
    identity: String,
    key: String,
    #[arg(
        long,
        required_unless_present = "collection",
        conflicts_with = "collection"
    )]
    file: Option<PathBuf>,
    #[arg(long, requires = "reader")]
    collection: Option<String>,
    /// Grant digest of a separate enrolled reader.
    #[arg(long, requires = "collection")]
    reader: Option<Address>,
}
#[derive(Args)]
pub struct Read {
    #[arg(
        long,
        required_unless_present = "collection",
        conflicts_with = "collection"
    )]
    file: Option<PathBuf>,
    #[arg(long, requires = "item")]
    collection: Option<String>,
    #[arg(long, requires = "collection")]
    item: Option<Address>,
    #[arg(long)]
    fingerprint: Address,
}

pub fn list(home: &Home) -> Result<Value> {
    let dir = home.path("backups");
    let mut rows = Vec::new();
    for name in names(&dir)? {
        rows.push(load::<Value>(&dir.join(name))?)
    }
    Ok(json!(rows))
}

pub fn write(home: &Home, ctx: Option<&Pin>, args: Save) -> Result<Value> {
    let agent = home.agent();
    let key = agent
        .keys()?
        .into_iter()
        .find(|k| k.identity == args.identity && k.name == args.key)
        .context("unknown software key")?;
    let destination = if let Some(file) = &args.file {
        ensure!(!file.try_exists()?, "destination already exists");
        json!({"file":std::path::absolute(file)?,"retention":"until file removal"})
    } else {
        let s = Session::open(home, ctx)?;
        let name = args.collection.as_ref().context("missing collection")?;
        let reader = private::check_reader(
            &s,
            label(name)?,
            args.reader.context("missing independent reader")?,
            key.credential.id,
        )?;
        let info = private::run(home, ctx, Action::Show { name: name.clone() })?;
        json!({"collection":name,"address":info["collection"],"provider":info["provider"],"network":s.network.issuer.id.to_string(),"reader":reader.to_string(),"retention":"signed history survives removal"})
    };
    let Outcome::Sealed(package) = agent.backup(Operation::Seal {
        key: key.clone(),
        destination: destination.to_string(),
    })?
    else {
        anyhow::bail!("missing key package")
    };
    ensure!(package.credential == key.credential, "wrong backed up key");
    let mut row = json!({"identity":key.identity,"name":key.name,"destination":destination,"package":package.id.to_string(),
        "format":package.format,"fingerprint":package.fingerprint()?.to_string(),"verified_reader":false,"requires":"independent passphrase and access to the package"});
    if let Some(file) = args.file {
        private::save_transfer(file, &package)?;
    } else {
        let item = private::run(
            home,
            ctx,
            Action::Deposit {
                update: None,
                offline: false,
                name: args.collection.context("missing destination")?,
                schema: SCHEMA.into(),
                value: serde_json::to_vec(&package)?,
            },
        )?;
        row["item"] = item["item"].clone();
    }
    save(
        &home.path("backups").join(package.id.to_string()),
        &row,
        false,
    )?;
    Ok(row)
}
pub fn open(home: &Home, ctx: Option<&Pin>, args: Read, install: bool) -> Result<Value> {
    let (package, reader): (Package, _) = if let Some(file) = args.file {
        (load(&file)?, None)
    } else {
        let (pin, _) = home.context(ctx)?;
        let record = private::run(
            home,
            Some(&pin),
            Action::Get {
                name: args.collection.context("missing collection")?,
                item: args.item.context("missing item")?,
                schema: SCHEMA.into(),
                offline: false,
            },
        )?;
        (
            serde_json::from_str(record["value"].as_str().context("invalid package")?)?,
            Some(pin.subject),
        )
    };
    ensure!(
        package.fingerprint()? == args.fingerprint,
        "incorrect backup fingerprint"
    );
    ensure!(
        reader != Some(package.credential.id),
        "circular backup, restore via an independent reader"
    );
    let id = package.id;
    let Outcome::Verified(key) = home.agent().backup(Operation::Open {
        package,
        expected: args.fingerprint,
        install,
    })?
    else {
        anyhow::bail!("backup check failed")
    };
    Ok(
        json!({"verified":true,"verified_reader":reader.is_some(),"installed":install,"package":id.to_string(),"key":key}),
    )
}
