//! Test-only projection for signed worker traces. This process accepts no
//! worker state, proposals, approvals, installation or service connection.
use app_runtime::{
    Binding, Control,
    a2ui::{Form, MAX_WIRE_BYTES},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trial {
    controls: Vec<Control>,
    bindings: Vec<Binding>,
    action: Option<Value>,
}

pub fn run() -> io::Result<()> {
    let mut input = Vec::new();
    io::stdin()
        .take(MAX_WIRE_BYTES as u64 + 1)
        .read_to_end(&mut input)?;
    if input.len() > MAX_WIRE_BYTES {
        return Err(io::Error::other("Oversize form trial"));
    }
    let trial: Trial = serde_json::from_slice(&input)?;
    let form =
        Form::from_guest("trial", &trial.controls, &trial.bindings).map_err(io::Error::other)?;
    let bytes = form.export().map_err(io::Error::other)?;
    let fresh = Form::parse(&bytes).map_err(io::Error::other)?;
    if form.controls() != trial.controls || fresh.export().map_err(io::Error::other)? != bytes {
        return Err(io::Error::other("Presentation changed during interchange"));
    }
    let (changes, button) = if let Some(message) = trial.action {
        let event = form
            .submission(&serde_json::to_vec(&message)?)
            .map_err(io::Error::other)?;
        (event.changes, Some(event.button))
    } else {
        (vec![], None)
    };
    let message: Value = serde_json::from_slice(&bytes)?;
    println!(
        "{}",
        json!({"form":message,"changes":changes,"button":button})
    );
    Ok(())
}
