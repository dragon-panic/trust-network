//! Independent IPC installations exercise the public client and real operator decisions.
use super::{
    World,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use trust_network::{Authority, ConnectionMethod, Descriptor, Id};

#[given("independent operators for a directory and two storage services")]
fn operators(w: &mut World) -> Result<()> {
    w.operators = Some(Operators::new(&w.temp.0)?);
    Ok(())
}
fn unsupported() -> ConnectionMethod {
    ConnectionMethod {
        method: "absent/1".into(),
        endpoint: "/not/a/fallback".into(),
    }
}

#[when("an owner publishes a signed route with an unavailable method")]
fn publish(w: &mut World) -> Result<()> {
    use client::{Decision, Reply};
    let ops = w.operators.as_ref().unwrap();
    let (_, host, revision) = ops.authority.public_provider(ops.mira.id())?;
    let record = Descriptor {
        profile: Descriptor::ROUTE.into(),
        description: serde_json::to_string(&unsupported())?,
    }
    .submission(&ops.mira, host.issuer.id, revision, 0)?;
    let digest = record.record.reference()?;
    let Reply::Route(Some(accepted)) = host.ask(Decision::Advertise {
        network: ops.network.id(),
        submission: Box::new(record),
    })?
    else {
        anyhow::bail!("expected signed publication")
    };
    ensure!(accepted.reference()? == digest);
    Ok(())
}

#[then("both bootstrap and service routes reject unsupported methods and disallowed IPC paths")]
fn methods(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let error = ops.authority.locate(ops.mira.id()).err().unwrap();
    ensure!(
        error.to_string().contains("unsupported connection method"),
        "{error:#}"
    );
    let error = Authority::bootstrap(ops.network.credential(), &unsupported())
        .err()
        .unwrap();
    ensure!(error.to_string().contains("unsupported connection method"));
    for bad in ["relative", "/safe/../other", "/unsafe\nname", "/"] {
        let method = ConnectionMethod {
            method: "local-fifo/1".into(),
            endpoint: bad.into(),
        };
        ensure!(Authority::bootstrap(ops.network.credential(), &method).is_err());
    }
    let attached = Authority::bootstrap(
        ops.network.credential(),
        &ops.authority.connection_method()?,
    )?;
    assert_eq!(
        attached.resolve(ops.mira.id())?.credential,
        ops.mira.credential()
    );
    Ok(())
}

#[then("an unavailable local pipe is distinct from a live operator refusal")]
fn unavailable(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let refusal = ops.authority.resolve(Id::new()?).err().unwrap();
    ensure!(refusal.is::<trust_network::Refusal>(), "{refusal:#}");
    ops.stop(FIRST)?;
    let error = ops.authority.locate(ops.mira.id()).err().unwrap();
    ensure!(
        !error.is::<trust_network::Refusal>() && error.to_string().contains("unavailable"),
        "{error:#}"
    );
    ops.authority.resolve(ops.mira.id())?;
    ops.stop("network")?;
    let error = ops.authority.resolve(ops.mira.id()).err().unwrap();
    ensure!(error.to_string().contains("unavailable"));
    Ok(())
}
