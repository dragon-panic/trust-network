//! A separately administered IDS. This installation has no network wallet.
use crate::{serve_ids, setup};
use anyhow::{Context, Result, ensure};
use client::{
    Authority,
    local_operator::{Request, apply},
};
use protocol::{resolution::Registration, resources::transfer::Package};
use service_host::{Network, directory_host};
use std::{fs, path::Path};

pub fn run(home: &Path, attachment: &Path, supplier: Option<crypto::Id>) -> Result<()> {
    setup::create(home)?;
    let _guard = setup::lock(&home.join("ids"))?;
    let network: Authority = store::load(attachment)?;
    let wallet = setup::key(home, "ids")?;
    let provider = Authority::local(wallet.credential(), &home.join("data"))?;
    let pins = setup::Pins {
        network: network.clone(),
        ids: provider.issuer,
        alias: "directory".into(),
    };
    store::save(&home.join("pins"), &pins)?;
    store::save(&home.join("ids/attachment.json"), &pins.attachment())?;
    let (lab, wallet) = pins.service(home, "ids")?;
    let registration = wallet.sign(Registration {
        network: network.issuer.id,
        recovery: network.issuer,
    })?;
    apply(
        &network,
        Request::Host {
            registration,
            endpoint: provider.endpoint.local_path()?.to_owned(),
        },
    )?;
    serve_ids(
        lab,
        wallet,
        &network,
        provider,
        protocol::resources::transfer::MAX_REVISIONS as u16,
        supplier,
        None,
    )
}

pub fn import(home: &Path, file: &Path, close: bool) -> Result<()> {
    setup::private(home, true)?;
    let lab = Network::open(&home.join("ids"))?;
    let network = lab.authority()?;
    let reader = lab.wallet("ids")?.id();
    let package: Package = serde_json::from_reader(fs::File::open(file)?)?;
    let cp = &package.checkpoint.body;
    let collection = cp.collection;
    package.verify(network.issuer, collection, &cp.source)?;
    let destination = cp
        .destination
        .as_ref()
        .context("missing import destination")?;
    ensure!(
        destination.ids.id == reader
            && client::ConnectionMethod::decode(&destination.access_point)?.local_path()?
                == home.join("data"),
        "wrong import destination"
    );
    let permission = |allowed| {
        apply(
            network,
            Request::Lookup {
                collection,
                reader,
                allowed,
            },
        )
    };
    if close {
        return permission(false);
    }
    permission(true)?;
    let result = directory_host::import(&lab, package);
    permission(false).context("withdraw temporary visibility with close-lookup")?;
    println!("{}", serde_json::to_string(&result?)?);
    Ok(())
}
