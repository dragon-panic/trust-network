//! A checked addition service and its local client.
use anyhow::{Context, Result, ensure};
use circuit::{Caller, Pattern};
use crypto::Wallet;
use service_host::Network;
pub fn add(network: &Network, actor: &Wallet, a: i64, b: i64) -> Result<i64> {
    let service = network.wallet("calculator")?;
    ensure!(
        network.lookup(actor, service.id())? == service.credential(),
        "calculator credential mismatch"
    );
    network.call(actor, "calculator", Pattern::Query, &(a, b), handle)
}

/// Handle the same query over either a local circuit or a byte stream.
pub fn handle(server: &Wallet, caller: &Caller, (x, y): (i64, i64)) -> Result<i64> {
    caller.for_service(server.credential(), Pattern::Query)?;
    x.checked_add(y).context("addition overflow")
}
