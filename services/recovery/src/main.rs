//! Standalone recovery network. The endpoint admits introductions solely
//! to the pinned recovery service. Each operation has a separate check.
use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use client::{ConnectionMethod, recovery::Endpoint};
use crypto::{Credential, Id, Signed, Wallet};
use protocol::{Connect, Session, Welcome, recovery::*};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};
use transport::{endpoint::Stream, packet, pipe::Listener, send};
use trust_recovery::Provider;

#[derive(Parser)]
struct Cli {
    home: PathBuf,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Serve {
        #[arg(long, default_value_t = 300)]
        seconds: u64,
        #[arg(long,default_value_t=64*1024*1024)]
        capacity: u64,
        #[arg(long)]
        review: bool,
    },
    Approve {
        agreement: Id,
        attempt: Id,
    },
}
fn serve(mut pipe: Stream, network: Credential, provider: &Provider) -> Result<()> {
    let q: Signed<Connect> =
        serde_json::from_slice(&packet(&mut pipe)?.context("expected introduction")?)?;
    q.verify(q.issuer)?;
    ensure!(
        q.body.profile == protocol::PROFILE
            && q.body.service_profile == "recovery/1"
            && q.body.service == provider.service.credential()
            && q.body.network == network,
        "unrecognized endpoint"
    );
    let key = crypto::random()?;
    let circuit = Id::new()?;
    let welcome = provider.service.sign(Welcome {
        request: q.reference()?,
        circuit,
        sealed_key: crypto::deliver_key(&q.body.recipient, &key)?,
    })?;
    send(&mut pipe, &serde_json::to_vec(&Ok::<_, String>(welcome))?)?;
    let session = Session::server(circuit, key);
    let mut seq = 0;
    while let Some(packet) = packet(&mut pipe)? {
        let (next, pattern, request) = session.receive(seq, &packet)?;
        seq = next;
        let reply = provider.dispatch(q.issuer, pattern, &request)?;
        send(
            &mut pipe,
            &session.reply(seq, pattern, Ok::<_, String>(reply))?,
        )?;
    }
    Ok(())
}
fn key(home: &Path, name: &str) -> Result<Wallet> {
    let path = home.join(name);
    if !path.try_exists()? {
        store::save(&path, &Wallet::new()?)?;
    }
    store::load(&path)
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&cli.home)?;
    let home = cli.home.canonicalize()?;
    ensure!(
        fs::metadata(&home)?.permissions().mode() & 0o077 == 0,
        "expected private home"
    );
    let root = home.join("agreements");
    let service = key(&home, "service")?;
    let (seconds, capacity, review) = match cli.command {
        Command::Serve {
            seconds,
            capacity,
            review,
        } => (seconds, capacity, review),
        _ => (300, 1, false),
    };
    let terms = Terms {
        method: if review { REVIEW } else { BASE }.into(),
        seconds,
        retention: 31536000,
        limit: capacity.min(LIMIT as u64),
        capacity,
        fee: 0,
    };
    terms.validate()?;
    let provider = Arc::new(Provider {
        root,
        service,
        terms,
    });
    if let Command::Approve { agreement, attempt } = cli.command {
        return provider.review(agreement, attempt);
    }
    let network = key(&home, "network")?;
    let path = home.join("ipc");
    let mut listener = Listener::bind(&path)?;
    provider.clean()?;
    let endpoint = network.sign(Endpoint {
        service: provider.service.credential(),
        connection: ConnectionMethod::from_path(&path)?,
    })?;
    println!("{}", serde_json::to_string(&endpoint)?);
    let issuer = network.credential();
    loop {
        if let Ok(stream) = listener.accept() {
            let service = provider.clone();
            std::thread::spawn(move || {
                let _ = serve(stream, issuer, &service);
            });
        }
    }
}
