//! Menu construction is local. Only the execution branch opens a delivery channel.
use crate::{
    catalog::Session,
    local::{Home, load},
};
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Attachment, Inventory, Signed, Signer, Statement,
    audit::{Observation, sample_inventory},
    profiles,
    resources::Content,
    with_channel,
};

pub fn menu(schema: &str) -> Value {
    let mut rows = Vec::new();
    for (profile, op) in profiles::actions(&[schema]) {
        let (adapter, requires) = match profile {
            "audit/1" => (
                Some("audit"),
                "signed inventory, archive pin, count, deadline and auditor approval",
            ),
            "photography/1" => (
                None,
                "photo editor and permission to store a development recipe",
            ),
            _ => (None, "check the service profile"),
        };
        let definition = profiles::find(profile).expect("built-in action profile");
        let hash = Address::of(&serde_json::to_vec(definition).expect("serializable profile"));
        rows.push(json!({"profile":profile,"definition":hash.to_string(),"operation":op,"adapter":adapter,"needed":requires}));
    }
    json!(rows)
}

#[derive(Args)]
pub struct Audit {
    /// Signed inventory file or an IDS item in the selected context.
    #[arg(long, required_unless_present = "item", conflicts_with = "item")]
    file: Option<PathBuf>,
    #[arg(long)]
    item: Option<String>,
    /// Trusted public attachment containing the archive pin.
    #[arg(long)]
    attachment: PathBuf,
    #[arg(long, default_value = "archive")]
    provider: String,
    /// Local name of the auditor identity.
    #[arg(long)]
    identity: String,
    #[arg(long, default_value = "initial")]
    key: String,
    #[arg(long, default_value_t = 1)]
    count: usize,
    /// Unix seconds, no later than the end of retention.
    #[arg(long)]
    deadline: u64,
    /// Allow spending audit bytes. Without this flag only preview the operation.
    #[arg(long)]
    execute: bool,
    /// Allow the auditor to spend for a different inventory reader.
    #[arg(long, requires = "execute")]
    allow_cross_persona: bool,
    /// Trusted provider transport executable and arguments after --.
    #[arg(last = true)]
    peer: Vec<OsString>,
}

pub fn audit(home: &Home, ctx: Option<&crate::local::Pin>, args: Audit) -> Result<crate::Response> {
    let pins = Attachment::from_json(&fs::read(args.attachment)?)?;
    let network = pins.role("network")?;
    let host = pins.role(&args.provider)?;
    let signer = home.signer(&args.identity, &args.key)?;
    let mut reader = None;
    let receipt: Signed<Inventory> = if let Some(path) = args.file {
        load(&path)?
    } else {
        let s = Session::open(home, ctx)?;
        reader = Some(s.signer.id());
        let record = s.read(
            &args.item.context("missing inventory address")?,
            Some(Inventory::SCHEMA),
        )?;
        let (Content::Value(bytes) | Content::Document { value: bytes, .. }) =
            record.record.body.content
        else {
            anyhow::bail!("expected inline inventory")
        };
        serde_json::from_slice(&bytes)?
    };
    receipt.verify(host)?;
    let start = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let timer = Instant::now();
    let body = &receipt.body;
    ensure!(
        body.inventory.bytes()? == body.bytes
            && (1..=body.inventory.blocks.len()).contains(&args.count),
        "invalid inventory or sample size"
    );
    ensure!(
        start <= args.deadline && args.deadline <= body.inventory.through,
        "deadline outside retention"
    );
    let digest = receipt.reference()?;
    let cross = reader.is_some_and(|id| id != signer.id());
    if !args.execute {
        return Ok(crate::Response::View(
            json!({"inventory":digest.to_string(),"network":network.id.to_string(),"provider":host.id.to_string(),
            "reader":reader.map(|id| id.to_string()),"cross_persona":cross,"auditor":signer.id().to_string(),"count":args.count,"deadline":args.deadline,"authority":"Purchase by hash",
            "cost":"zero-price delivery only","inventory_bytes":body.bytes,"executed":false}),
        ));
    }
    ensure!(
        !cross || args.allow_cross_persona,
        "reader and auditor differ, preview then add --allow-cross-persona to authorize delivery"
    );
    let report = with_channel(
        &args.peer,
        network.id,
        &signer,
        host,
        "content-archive/3",
        |channel| {
            let mut buyer = trust_network::archive::channel(signer.id(), host, channel);
            sample_inventory(
                &signer,
                host,
                &receipt,
                args.count,
                args.deadline,
                |address| buyer.buy(address),
                || start + timer.elapsed().as_secs(),
            )
        },
    )?;
    report.verify(signer.credential())?;
    ensure!(
        report.body.inventory == digest
            && report.body.samples.len() == args.count
            && report
                .body
                .samples
                .iter()
                .all(|s| body.inventory.block(s.expected).is_ok()),
        "unrelated report"
    );
    if report
        .body
        .samples
        .iter()
        .any(|s| s.outcome != Observation::Matched)
    {
        eprintln!("audit contains unmatched observations, inspect each sample before retrying");
    }
    crate::Response::signed(&report)
}
