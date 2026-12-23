//! Disposable LAN for the desktop lab. Each participant sees the same operator
//! paths in a private /tmp. Only the relay has the actual operator and its keys.
use anyhow::{Context, Result, ensure};
use client::local_operator::Request;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::Path,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use transport::{
    endpoint::Stream,
    link::{Binding, Identity, Link, Neighbor, Port, ServiceBinding},
    packet, pipe,
    routes::Target,
    send,
};
use trust_network::{Id, Signed, Wallet};

const PIPES: [&str; 3] = [
    "/tmp/mira/operator/directory",
    "/tmp/mira/operator/data",
    "/tmp/mira/operator/local-directory/records",
];
const APPLY: &str = "/tmp/mira/operator/directory/apply";
const SETUP: u8 = 255;
const PROFILE: &str = "desktop-link/1";
const ROUTE: Binding = Binding {
    generation: 1,
    outgoing: 1,
    incoming: 2,
};

#[derive(Serialize, Deserialize)]
struct Pins {
    certificate: Vec<u8>,
    service: Option<Signed<ServiceBinding>>,
}

fn neighbor(server: bool, peer: &str, certificate: Vec<u8>) -> Result<Neighbor> {
    let (device, local, remote) = match (server, peer) {
        (true, "Jo") => ("west0", "1.2", "1.1"),
        (false, "Jo") => ("roof0", "1.1", "1.2"),
        (true, "Lee") => ("east0", "2.1", "2.2"),
        (false, "Lee") => ("line0", "2.2", "2.1"),
        _ => anyhow::bail!("expected Jo or Lee"),
    };
    Ok(Neighbor {
        device: device.into(),
        local: format!("10.77.{local}:44443").parse()?,
        peer: format!("10.77.{remote}:44443").parse()?,
        certificate,
    })
}

// Each accept loop owns a separate bound. Slow streams retain their slot
// until both directions finish, including after a link is replaced.
fn dispatch(
    active: &mut Vec<thread::JoinHandle<()>>,
    limit: usize,
    work: impl FnOnce() -> Result<()> + Send + 'static,
) {
    active.retain(|job| !job.is_finished());
    if active.len() >= limit {
        return;
    }
    active.push(thread::spawn(move || {
        if let Err(error) = work() {
            eprintln!("Desktop link closed: {error:#}");
        }
    }));
}

fn pump(mut from: impl Read, mut to: impl Write) -> io::Result<()> {
    let mut buffer = [0; 16384];
    loop {
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        to.write_all(&buffer[..n])?;
        to.flush()?;
    }
}

fn bridge(local: Stream, remote: Stream) -> Result<()> {
    let (read, write) = local.split();
    let (input, output) = remote.split();
    thread::scope(|scope| {
        let upload = scope.spawn(move || pump(read, output));
        let download = pump(input, write);
        upload.join().unwrap()?;
        Ok(download?)
    })
}

fn setup_socket(socket: UnixStream) -> Result<UnixStream> {
    socket.set_read_timeout(Some(Duration::from_secs(15)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    Ok(socket)
}

// One complete application per stream. Seal waits for an in-flight decision.
// A connection accepted earlier cannot submit a new application after seal.
fn apply<T: Read + Write>(
    mut from: impl Read + Write,
    connect: impl FnOnce() -> Result<T>,
    sealed: &Mutex<bool>,
) -> Result<()> {
    let bytes = packet(&mut from)?.context("missing application")?;
    let request: Request = serde_json::from_slice(&bytes)?;
    ensure!(
        matches!(
            request,
            Request::Enroll(_) | Request::Redeem(_) | Request::Assign { .. }
        ),
        "unexpected setup request"
    );
    let guard = sealed.lock().unwrap();
    ensure!(!*guard, "setup closed");
    let mut to = connect()?;
    send(&mut to, &bytes)?;
    send(&mut from, &packet(&mut to)?.context("missing decision")?)
}

fn forward(mut remote: Stream, sealed: &Mutex<bool>) -> Result<()> {
    let mut endpoint = [0];
    remote.read_exact(&mut endpoint)?;
    if endpoint[0] == SETUP {
        ensure!(!*sealed.lock().unwrap(), "setup closed");
        return apply(remote, || setup_socket(UnixStream::connect(APPLY)?), sealed);
    }
    let path = PIPES
        .get(endpoint[0] as usize)
        .context("unknown endpoint")?;
    bridge(pipe::connect(Path::new(path))?, remote)
}

fn server(port: Arc<Port>, identity: Identity, sealed: Arc<Mutex<bool>>) {
    let identity = Arc::new(identity);
    let mut connections = Vec::new();
    loop {
        let Ok(link) = port.accept() else { continue };
        let identity = identity.clone();
        let sealed = sealed.clone();
        dispatch(&mut connections, 4, move || {
            let mut workers = Vec::new();
            loop {
                // Waiting for the next stream can time out while other
                // streams on this connection are still carrying traffic.
                let pending = match link.accept() {
                    Ok(pending) => pending,
                    Err(e)
                        if e.downcast_ref::<io::Error>()
                            .is_some_and(|e| e.kind() == io::ErrorKind::TimedOut) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                };
                let identity = identity.clone();
                let sealed = sealed.clone();
                dispatch(&mut workers, 8, move || {
                    let (_, remote) = pending.serve(&[(ROUTE.reverse(), &identity)])?;
                    forward(remote, &sealed)
                });
            }
            for worker in workers {
                let _ = worker.join();
            }
            Ok(())
        });
    }
}

struct Client {
    port: Arc<Port>,
    link: Mutex<Option<Link>>,
    proof: Signed<ServiceBinding>,
    target: Target,
}

impl Client {
    fn open(&self, endpoint: u8) -> Result<Stream> {
        let open = |link: &Link| link.open(ROUTE, self.proof.issuer, &self.target, &self.proof);
        // The last connection can expire between keystrokes. Only retry
        // opening the stream, before writing any application bytes.
        let mut current = self.link.lock().unwrap();
        let mut stream = match current.as_ref().map(open) {
            Some(Ok(stream)) => stream,
            _ => open(current.insert(self.port.dial()?))?,
        };
        drop(current);
        stream.write_all(&[endpoint])?;
        stream.flush()?;
        Ok(stream)
    }

    fn listen(self: Arc<Self>, sealed: Arc<Mutex<bool>>) -> Result<()> {
        for (index, path) in PIPES.iter().enumerate() {
            let mut listener = pipe::Listener::bind(Path::new(path))?;
            let client = self.clone();
            thread::spawn(move || {
                let mut workers = Vec::new();
                loop {
                    let Ok(local) = listener.accept() else {
                        continue;
                    };
                    let client = client.clone();
                    dispatch(&mut workers, 8, move || {
                        bridge(local, client.open(index as u8)?)
                    });
                }
            });
        }
        let listener = UnixListener::bind(APPLY)?;
        thread::spawn(move || {
            while let Ok((socket, _)) = listener.accept() {
                if *sealed.lock().unwrap() {
                    break;
                }
                let decision = setup_socket(socket)
                    .and_then(|local| apply(local, || self.open(SETUP), &sealed));
                if let Err(error) = decision {
                    eprintln!("Desktop enrollment: {error:#}");
                }
            }
        });
        Ok(())
    }
}

fn main() -> Result<()> {
    ensure!(
        std::env::current_dir()? == Path::new("/tmp") && !Path::new("/dev/net/tun").exists(),
        "requires the private desktop lab"
    );
    let args: Vec<_> = std::env::args().collect();
    ensure!(args.len() == 3 && matches!(args[1].as_str(), "server" | "client"));
    let host = args[1] == "server";
    let hop = Identity::generate()?;
    let identity = Identity::generate()?;
    let service = if host {
        let owner = Wallet::new()?;
        Some(owner.sign(ServiceBinding {
            network: owner.credential(),
            destination: Id::new()?,
            profile: PROFILE.into(),
            certificate: identity.certificate().to_vec(),
            from: types::now()?,
            until: u64::MAX,
        })?)
    } else {
        None
    };
    let pins = Pins {
        certificate: hop.certificate().to_vec(),
        service,
    };
    println!("{}", serde_json::to_string(&pins)?);
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let peer: Pins = serde_json::from_str(&line)?;
    let port = Port::bind(&hop, neighbor(host, &args[2], peer.certificate)?)?;
    let sealed = Arc::new(Mutex::new(false));
    if host {
        ensure!(peer.service.is_none());
        let state = sealed.clone();
        thread::spawn(move || server(port, identity, state));
    } else {
        let proof = peer.service.context("missing lab service")?;
        let target = Target {
            service: proof.issuer,
            profile: PROFILE.into(),
            destination: proof.body.destination,
        };
        ServiceBinding::check(&proof, proof.issuer, &target, types::now()?)?;
        Arc::new(Client {
            port,
            link: Mutex::new(None),
            proof,
            target,
        })
        .listen(sealed.clone())?;
    }
    println!("ready");
    io::stdout().flush()?;
    line.clear();
    if io::stdin().read_line(&mut line)? != 0 {
        ensure!(line == "seal\n");
        *sealed.lock().unwrap() = true;
        if !host {
            // Wake the local accept loop and remove the bootstrap endpoint.
            let _ = UnixStream::connect(APPLY);
            fs::remove_file(APPLY)?;
        }
        println!("sealed");
        io::stdout().flush()?;
        line.clear();
        ensure!(io::stdin().read_line(&mut line)? == 0);
    }
    Ok(())
}
