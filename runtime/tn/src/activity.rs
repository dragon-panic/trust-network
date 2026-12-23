//! One opt-in report per invocation. Only the trusted parent owns the capture.
use crate::{Command, Output, display};
use anyhow::Result;
use serde_json::Value;
use std::{
    io::{self, Write},
    process::ExitCode,
};
use trust_network::activity::{
    Capture, Category, Detail, Direction, Operation, Outcome, Recipient, Scope, Source, Trace,
};

pub fn requested(command: &Command) -> Option<Operation> {
    use crate::private::access::Action;
    match command {
        Command::Access(Action::Grant { activity: true, .. }) => Some(Operation::Grant),
        Command::Access(Action::Withdraw { activity: true, .. }) => Some(Operation::Revoke),
        Command::Get(args) if args.activity => Some(Operation::Get),
        Command::Put(args) if args.activity => Some(Operation::Put),
        _ => None,
    }
}

pub fn capture(op: Operation, run: impl FnOnce(Trace) -> Result<ExitCode>) -> ExitCode {
    let capacity = 256;
    #[cfg(feature = "test-worker")]
    let capacity = if std::env::var_os("TN_TEST_ACTIVITY_FULL").is_some() {
        0
    } else {
        capacity
    };
    let capture = Capture::new(Source::Cli, capacity);
    let trace = capture.action(None, op, None, None);
    let result = run(trace.clone());
    let outcome = if result.is_ok() {
        Outcome::Acknowledged
    } else {
        // A lost reply can leave the command unresolved even after the local
        // channel or worker has stopped. Never infer refusal from error text.
        capture
            .snapshot()
            .events
            .iter()
            .rev()
            .find_map(|e| match e.detail {
                Detail::Permission { allowed: false, .. } => Some(Outcome::Refused),
                Detail::Outcome(
                    status @ (Outcome::Unknown | Outcome::Refused | Outcome::LocalFailure),
                ) => Some(status),
                _ => None,
            })
            .unwrap_or(Outcome::LocalFailure)
    };
    trace.finish(outcome);
    // The diagnostic stream can itself be full or closed. Its failure must
    // never change the service result or send a second command.
    let mut stderr = io::stderr().lock();
    if report(&capture, &mut stderr).is_err() {
        let _ = stderr.write_all(b"Activity report unavailable. Coverage is incomplete.\n");
    }
    // Errors can carry paths and document text. Keep stderr machine readable.
    result.unwrap_or(ExitCode::FAILURE)
}

fn report(capture: &Capture, mut destination: impl Write) -> Result<()> {
    let mut bytes = capture.snapshot().encode()?;
    bytes.push(b'\n');
    destination.write_all(&bytes)?;
    Ok(destination.flush()?)
}

pub fn output(trace: &Trace, op: Operation, format: Output, value: &Value) -> Result<()> {
    let (result, category) = if matches!(op, Operation::Get) {
        (display::inline(format, value), Category::Record)
    } else {
        (format!("{value}\n"), Category::Metadata)
    };
    stdout(trace, category, result.as_bytes())
}

pub fn stdout(trace: &Trace, category: Category, bytes: &[u8]) -> Result<()> {
    let attempt = trace.attempt(Operation::Output, Recipient::Output, Scope::Session);
    let mut stdout = io::stdout().lock();
    let written = stdout.write_all(bytes);
    if written.is_ok() {
        attempt.sent(Direction::Out, category);
    }
    let result = written.and_then(|()| stdout.flush());
    attempt.finish(if result.is_ok() {
        Outcome::Acknowledged
    } else {
        Outcome::LocalFailure
    });
    Ok(result?)
}
