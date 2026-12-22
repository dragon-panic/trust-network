//! Serve one authorized calculator session over standard input and output.
use anyhow::{Context, Result};
use service_host::{Network, endpoint};
use std::{io, path::Path};

fn main() -> Result<()> {
    let home = std::env::args_os()
        .nth(1)
        .context("usage: trust-calculator NETWORK")?;
    endpoint::serve(
        &Network::open(Path::new(&home))?,
        io::stdin().lock(),
        io::stdout().lock(),
        &[("calculator", "addition/1")],
        |_, service, caller, input| trust_calculator::handle(service, caller, input),
    )
}
