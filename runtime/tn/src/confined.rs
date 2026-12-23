//! One catalogued item, a private request/reply pipe and one stdout result.
//! No signing handle or network attachment survives preparation.
use crate::{
    Output, Response,
    catalog::Session,
    display,
    local::{Home, Pin, load},
    records::{self, Get},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};
use trust_network::{
    Address, Delivery, Signer,
    activity::{Category, Operation, Outcome, Recipient, Rule, Scope, Trace},
    agent::task::ReadTask,
    launch::{Destination, ReadSession, Reference, Selection},
    resources::{Content, MAX_VALUE_BYTES},
};

#[cfg(feature = "test-worker")]
mod probe;

pub(super) const WORKER: &str = "--tn-inline-worker";
const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_FRAME: usize = 8 * MAX_VALUE_BYTES;

unsafe extern "C" {
    fn tn_restrict_worker() -> libc::c_int;
}

/// Both forms of restricted get require all three operations. Only the
/// trusted parent can translate the parsed selector into an actual scope.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadPolicy {
    resolve_collection: bool,
    read_item: bool,
    write_stdout: bool,
}

/// Check all three operations before even an explicit context can ask the agent for keys.
pub(super) fn admit(home: &Home, command: &crate::Command) -> Result<()> {
    let crate::Command::Get(args) = command else {
        return Ok(());
    };
    if !args.limited && !args.confined {
        return Ok(());
    }
    ensure!(
        args.export.is_none() && args.archive.is_none(),
        "restricted read cannot export"
    );
    let path = home.path("limited-get.json");
    let policy: ReadPolicy = match path.symlink_metadata() {
        Ok(_) => load(&path)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => ReadPolicy {
            resolve_collection: true,
            read_item: true,
            write_stdout: true,
        },
        Err(error) => return Err(error.into()),
    };
    let required = [
        (Operation::ResolveCollection, policy.resolve_collection),
        (Operation::Read, policy.read_item),
        (Operation::Output, policy.write_stdout),
    ];
    for (operation, allowed) in required {
        home.trace.authority(
            operation,
            Scope::Session,
            trust_network::activity::Authority::Requested,
        );
        home.trace
            .permission(operation, Scope::Session, Rule::HostPolicy, allowed);
    }
    ensure!(
        required.iter().all(|(_, allowed)| *allowed),
        "local policy denies a required get operation"
    );
    Ok(())
}

pub(super) fn prepare(home: &Home, ctx: Option<&Pin>, args: Get) -> Result<Response> {
    let session = Session::open(home, ctx)?;
    let item = session.item(&args.address)?;
    let deadline = Instant::now() + TIMEOUT;
    let network = session.network.with_delivery(Delivery {
        deadline: Some(deadline),
        ..Delivery::default()
    });
    // This built-in command has a fixed declaration. The signing agent
    // separately authenticates the installed executable.
    let selection = Selection {
        release: Address::of(b"tn/get/1 ResolveCollection Read WriteStdout"),
        network: network.issuer,
        actor: session.signer.credential(),
        provider: None,
        item,
        destination: Destination::Stdout,
    };
    let task = session.signer.read_task(ReadTask {
        issuer: network.issuer,
        provider: None,
    })?;
    let read_session = ReadSession::prepare(&network, &task, selection, |r| selection.permits(r))?;
    drop(task);
    drop(session);
    let mut read = Prepared {
        trace: home.trace.clone(),
        session: read_session,
        selection,
        schema: args.schema,
        deadline,
    };
    if args.confined {
        Ok(Response::Confined(Box::new(read)))
    } else {
        let mut reply = read.read(read.session.reference())?;
        records::inline(&mut reply.header, &reply.bytes);
        Ok(Response::View(reply.header))
    }
}

pub(super) struct Prepared {
    trace: Trace,
    session: ReadSession,
    selection: Selection,
    schema: Option<String>,
    deadline: Instant,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    reference: Reference,
    json: bool,
    #[cfg(feature = "test-worker")]
    fault: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadItem {
    read: Reference,
}

#[derive(Serialize, Deserialize)]
struct Inline {
    header: Value,
    bytes: Vec<u8>,
}

fn send(mut out: impl Write, bytes: &[u8]) -> Result<()> {
    ensure!(
        (1..=MAX_FRAME).contains(&bytes.len()),
        "invalid worker frame"
    );
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(bytes)?;
    Ok(out.flush()?)
}

fn receive(mut input: impl Read, max: usize) -> Result<Vec<u8>> {
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    ensure!((1..=max).contains(&n), "invalid worker frame");
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn worker() -> Result<()> {
    // No command data, home selection, agent access or arguments beyond
    // the fixed mode switch before installing the process policy.
    ensure!(
        unsafe { tn_restrict_worker() } == 0,
        "worker confinement failed"
    );
    let (mut input, mut output) = (io::stdin().lock(), io::stdout().lock());
    send(&mut output, b"TNG1")?;
    let start: Start = serde_json::from_slice(&receive(&mut input, 1024)?)?;
    let request = ReadItem {
        read: start.reference,
    };
    #[cfg(feature = "test-worker")]
    let request = probe::exercise(request, start.fault.as_deref(), &mut input)?;
    send(&mut output, &serde_json::to_vec(&request)?)?;
    let mut reply: Inline = serde_json::from_slice(&receive(&mut input, MAX_FRAME)?)?;
    records::inline(&mut reply.header, &reply.bytes);
    let format = if start.json {
        Output::Json
    } else {
        Output::Text
    };
    send(output, display::inline(format, &reply.header).as_bytes())
}

struct Worker(Child, Trace);

impl Drop for Worker {
    fn drop(&mut self) {
        let cleanup = self
            .1
            .attempt(Operation::Cleanup, Recipient::Local, Scope::Session);
        let _ = self.0.kill();
        cleanup.finish(if self.0.wait().is_ok() {
            Outcome::Stopped
        } else {
            Outcome::Unknown
        });
    }
}

impl Worker {
    fn start(trace: &Trace) -> Result<Self> {
        // Execute the running image, even if its installation path changes.
        let mut cmd = Command::new("/proc/self/exe");
        cmd.arg(WORKER)
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // Exclude inherited descriptors at exec, before even native startup.
        // SAFETY: only a raw system call and errno access in the child.
        unsafe {
            cmd.pre_exec(|| {
                if libc::syscall(
                    libc::SYS_close_range,
                    3u32,
                    u32::MAX,
                    libc::CLOSE_RANGE_CLOEXEC,
                ) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let launch = trace.attempt(Operation::Launch, Recipient::Local, Scope::Session);
        let child = cmd.spawn();
        launch.finish(if child.is_ok() {
            Outcome::Acknowledged
        } else {
            Outcome::LocalFailure
        });
        Ok(Self(child.context("starting confined get")?, trace.clone()))
    }
}

impl Prepared {
    fn read(&mut self, requested: Reference) -> Result<Inline> {
        let stored = self.session.read(
            requested,
            self.selection,
            self.schema.as_deref(),
            |request| self.selection.permits(request),
        )?;
        let mut header = records::summary(&stored)?;
        header["links"] = json!({});
        let Content::Value(bytes) = stored.record.body.content else {
            anyhow::bail!("limited get requires a plain inline value")
        };
        Ok(Inline { header, bytes })
    }

    fn exchange(
        mut self,
        mut input: impl Read,
        mut output: impl Write,
        format: Output,
    ) -> Result<Vec<u8>> {
        ensure!(
            receive(&mut input, 4).context("worker failed before confinement acknowledgement")?
                == b"TNG1",
            "bad worker handshake"
        );
        let start = Start {
            reference: self.session.reference(),
            json: matches!(format, Output::Json),
            #[cfg(feature = "test-worker")]
            fault: std::env::var("TN_TEST_GET").ok(),
        };
        send(&mut output, &serde_json::to_vec(&start)?)?;
        let request: ReadItem = serde_json::from_slice(&receive(&mut input, 512)?)?;
        let reply = self.read(request.read)?;
        drop(self);
        send(&mut output, &serde_json::to_vec(&reply)?)?;
        drop(output);
        let result = receive(&mut input, MAX_FRAME)?;
        ensure!(input.read(&mut [0])? == 0, "extra worker output");
        Ok(result)
    }

    pub(super) fn run(self, format: Output) -> Result<()> {
        let deadline = self.deadline;
        #[cfg(feature = "test-worker")]
        let deadline = if std::env::var("TN_TEST_GET").as_deref() == Ok("timeout") {
            Instant::now() + Duration::from_millis(400)
        } else {
            deadline
        };
        let trace = self.trace.clone();
        let mut child = Worker::start(&trace)?;
        let input = child.0.stdout.take().unwrap();
        let output = child.0.stdin.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(1);
        // A stalled reader can block a pipe write too. Killing the worker
        // unblocks either direction. The IDS channel has the same deadline.
        let bytes = std::thread::scope(move |scope| -> Result<_> {
            scope.spawn(move || {
                let _ = tx.send(self.exchange(input, output, format));
            });
            let bytes = rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .context("confined get interrupted or timed out")??;
            loop {
                if let Some(status) = child.0.try_wait()? {
                    ensure!(status.success(), "confined get worker failed");
                    return Ok(bytes);
                }
                ensure!(Instant::now() < deadline, "worker exit timed out");
                std::thread::sleep(Duration::from_millis(1));
            }
        })?;
        crate::activity::stdout(&trace, Category::Record, &bytes).context("writing confined result")
    }
}
