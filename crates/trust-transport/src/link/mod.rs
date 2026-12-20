//! Protected connections between configured neighbors.
mod forward;
pub use forward::{Forward, Hop, TransitFrame};
mod frame;
pub use frame::{Binding, MAX_PAYLOAD};
mod tls;
pub use tls::{Identity, ServiceBinding};

use crate::{endpoint::Stream, remaining, routes::Target};
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Signed};
use quinn::{
    Connection, Endpoint, RecvStream, SendStream, TransportConfig,
    crypto::rustls::{QuicClientConfig, QuicServerConfig},
};
use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    io::{self, Read, Write},
    net::{SocketAddr, SocketAddrV4},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    runtime::Runtime,
};
use tokio_rustls::{TlsAcceptor, TlsConnector};

const HANDSHAKE: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_secs(30);
const STREAMS: u32 = 8;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Neighbor {
    pub device: String,
    pub local: SocketAddrV4,
    pub peer: SocketAddrV4,
    pub certificate: Vec<u8>,
}

impl Neighbor {
    #[cfg(target_os = "linux")]
    fn socket(&self) -> Result<std::net::UdpSocket> {
        use socket2::{Domain, Protocol, Socket, Type};
        use std::os::fd::AsRawFd;
        ensure!(
            self.local.ip().is_private()
                && self.peer.ip().is_private()
                && self.local.port() != 0
                && self.peer.port() != 0
                && self.local.ip() != self.peer.ip(),
            "expected distinct private IPv4 endpoints with fixed ports"
        );
        let device = self.device.as_bytes();
        ensure!(
            !device.is_empty() && device.len() < libc::IFNAMSIZ && !device.contains(&0),
            "invalid network device"
        );
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        socket
            .bind_device(Some(device))
            .context("binding UDP interface")?;
        ensure!(
            socket.device()?.as_deref() == Some(device),
            "wrong UDP interface"
        );
        // Linux can bind an address owned by another local interface. Check
        // the primary IPv4 address of the specified device before binding.
        // SAFETY: ifreq is a C struct of integers and a union. The name fits
        // with a trailing NUL. SIOCGIFADDR fills ifru_addr on success.
        let ip = unsafe {
            let mut req: libc::ifreq = std::mem::zeroed();
            for (out, b) in req.ifr_name.iter_mut().zip(device) {
                *out = *b as libc::c_char;
            }
            if libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFADDR, &mut req) < 0 {
                return Err(io::Error::last_os_error().into());
            }
            let addr = req.ifr_ifru.ifru_addr;
            ensure!(
                addr.sa_family as i32 == libc::AF_INET,
                "missing device IPv4 address"
            );
            let addr = std::ptr::read_unaligned((&raw const addr).cast::<libc::sockaddr_in>());
            std::net::Ipv4Addr::from(addr.sin_addr.s_addr.to_ne_bytes())
        };
        ensure!(
            ip == *self.local.ip(),
            "address belongs to another interface"
        );
        socket.bind(&self.local.into())?;
        socket.set_nonblocking(true)?;
        Ok(socket.into())
    }

    #[cfg(not(target_os = "linux"))]
    fn socket(&self) -> Result<std::net::UdpSocket> {
        anyhow::bail!("interface-bound QUIC requires Linux")
    }
}

fn transport() -> Result<Arc<TransportConfig>> {
    let mut config = TransportConfig::default();
    config
        .max_concurrent_bidi_streams(STREAMS.into())
        .max_concurrent_uni_streams(0u32.into())
        .max_idle_timeout(Some(IDLE.try_into()?))
        .stream_receive_window((128 * 1024u32).into())
        .receive_window((512 * 1024u32).into())
        .send_window(512 * 1024)
        .datagram_receive_buffer_size(None)
        .mtu_discovery_config(None);
    Ok(Arc::new(config))
}

fn wait<T>(runtime: &Runtime, limit: Duration, work: impl Future<Output = T>) -> io::Result<T> {
    let budget = remaining(limit);
    if budget.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    runtime
        .block_on(async { tokio::time::timeout(budget, work).await })
        .map_err(|_| io::ErrorKind::TimedOut.into())
}

/// One socket and one configured neighbor per endpoint. The socket is
/// created only on an explicit bind. No runtime starts during local boot.
pub struct Port {
    endpoint: Endpoint,
    neighbor: Neighbor,
    local_certificate: Vec<u8>,
    runtime: Runtime,
}

impl Port {
    pub fn bind(local: &Identity, neighbor: Neighbor) -> Result<Arc<Self>> {
        ensure!(
            local.certificate() != neighbor.certificate,
            "reused neighbor identity"
        );
        let socket = neighbor.socket()?;
        let mut server = quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(
            tls::server(local, Some(&neighbor.certificate))?,
        )?));
        server
            .transport_config(transport()?)
            .migration(false)
            .max_incoming(4)
            .incoming_buffer_size(16384)
            .incoming_buffer_size_total(65536);
        let mut client = quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(
            tls::client(&neighbor.certificate, Some(local))?,
        )?));
        client.transport_config(transport()?);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_io()
            .enable_time()
            .build()?;
        let mut endpoint = {
            let _guard = runtime.enter();
            Endpoint::new(
                Default::default(),
                Some(server),
                socket,
                Arc::new(quinn::TokioRuntime),
            )?
        };
        ensure!(
            endpoint.local_addr()? == SocketAddr::V4(neighbor.local),
            "changed UDP binding"
        );
        endpoint.set_default_client_config(client);
        Ok(Arc::new(Self {
            endpoint,
            neighbor,
            local_certificate: local.certificate().to_vec(),
            runtime,
        }))
    }

    pub fn dial(self: &Arc<Self>) -> Result<Link> {
        let connection = wait(&self.runtime, HANDSHAKE, async {
            self.endpoint
                .connect(self.neighbor.peer.into(), tls::NAME)?
                .await
                .map_err(anyhow::Error::from)
        })??;
        self.authenticate(connection)
    }

    pub fn accept(self: &Arc<Self>) -> Result<Link> {
        let incoming = wait(&self.runtime, IDLE, self.endpoint.accept())?.context("port closed")?;
        if incoming.remote_address() != SocketAddr::V4(self.neighbor.peer) {
            incoming.ignore();
            anyhow::bail!("unexpected neighbor address");
        }
        let connection = wait(&self.runtime, HANDSHAKE, async { incoming.await })??;
        self.authenticate(connection)
    }

    fn authenticate(self: &Arc<Self>, connection: Connection) -> Result<Link> {
        ensure!(
            connection.remote_address() == SocketAddr::V4(self.neighbor.peer),
            "changed neighbor"
        );
        let chain = connection
            .peer_identity()
            .context("missing peer identity")?
            .downcast::<Vec<rustls::pki_types::CertificateDer<'static>>>()
            .map_err(|_| anyhow::anyhow!("unexpected peer identity"))?;
        tls::check_peer(&chain, &self.neighbor.certificate)?;
        Ok(Link {
            connection,
            hop: Hop {
                session: crypto::Id::new()?,
                local: crypto::Address::of(&self.local_certificate),
                peer: crypto::Address::of(&self.neighbor.certificate),
            },
            port: self.clone(),
        })
    }

    fn separate(&self, certificate: &[u8]) -> Result<()> {
        ensure!(
            certificate != self.local_certificate && certificate != self.neighbor.certificate,
            "service must have its own transport certificate"
        );
        Ok(())
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        // A short-lived CLI must give the peer a chance to free its slot
        // before the next command reuses this socket address.
        self.endpoint.close(0u32.into(), b"finished");
        let _ = wait(
            &self.runtime,
            Duration::from_millis(100),
            self.endpoint.wait_idle(),
        );
    }
}

#[derive(Clone)]
pub struct Link {
    hop: Hop,
    connection: Connection,
    port: Arc<Port>,
}

impl Link {
    /// Local handle for one authenticated connection. A reconnect always
    /// requires a fresh installation, even with identical neighbor keys.
    pub fn hop(&self) -> Hop {
        self.hop
    }

    pub fn close(&self) {
        self.connection.close(0u32.into(), b"closed");
    }

    pub fn open(
        &self,
        binding: Binding,
        network: Credential,
        target: &Target,
        proof: &Signed<ServiceBinding>,
    ) -> Result<Stream> {
        ServiceBinding::check(proof, network, target, types::now()?)?;
        let pin = &proof.body.certificate;
        self.port.separate(pin)?;
        let connector = TlsConnector::from(Arc::new(tls::client(pin, None)?));
        let session = wait(&self.port.runtime, HANDSHAKE, async {
            let (tx, rx) = self.connection.open_bi().await?;
            let io = frame::Framed::new(rx, tx, binding);
            let session = connector.connect(tls::NAME.try_into()?, io).await?;
            tls::check_service(session.get_ref().1, pin)?;
            Ok::<_, anyhow::Error>(session)
        })??;
        ServiceBinding::check(proof, network, target, types::now()?)?;
        Ok(self.stream(session))
    }

    /// Dispatch each pending stream separately so one stalled handshake
    /// cannot hold up the next stream's acceptance.
    pub fn accept(&self) -> Result<Pending> {
        let (tx, rx) = wait(&self.port.runtime, IDLE, self.connection.accept_bi())??;
        Ok(Pending {
            link: self.clone(),
            tx,
            rx,
        })
    }

    fn stream(&self, session: impl AsyncRead + AsyncWrite + Send + Unpin + 'static) -> Stream {
        let (input, output) = tokio::io::split(session);
        Stream::new(Reader(self.clone(), input), Writer(self.clone(), output))
    }
}

/// At an originating service the operator sees only the outbound link
/// metadata. Admission precedes the first write of each service TLS frame.
#[derive(Debug, Clone, Copy)]
pub struct Egress {
    pub hop: Hop,
    pub binding: Binding,
    pub stream: u64,
    pub sequence: u64,
    pub size: usize,
}

pub struct Pending {
    link: Link,
    tx: SendStream,
    rx: RecvStream,
}

impl Pending {
    pub fn serve(self, exposed: &[(Binding, &Identity)]) -> Result<(usize, Stream)> {
        self.serve_metered(exposed, |_| Ok(()))
    }

    pub fn serve_metered(
        self,
        exposed: &[(Binding, &Identity)],
        mut admit: impl FnMut(Egress) -> Result<()> + Send + 'static,
    ) -> Result<(usize, Stream)> {
        let stream = self.tx.id().index();
        let hop = self.link.hop;
        let (index, session) = wait(&self.link.port.runtime, HANDSHAKE, async {
            let (mut io, index) = frame::Framed::select(self.rx, self.tx, exposed).await?;
            let binding = exposed[index].0;
            io.admit = Some(Box::new(move |sequence, size| {
                admit(Egress {
                    hop,
                    binding,
                    stream,
                    sequence,
                    size,
                })
                .map_err(io::Error::other)
            }));
            let local = exposed[index].1;
            self.link.port.separate(local.certificate())?;
            let acceptor = TlsAcceptor::from(Arc::new(tls::server(local, None)?));
            let session = acceptor.accept(io).await?;
            Ok::<_, anyhow::Error>((index, session))
        })??;
        Ok((index, self.link.stream(session)))
    }
}

struct Reader<R>(Link, R);
struct Writer<W: AsyncWrite + Unpin>(Link, W);

impl<R: AsyncRead + Unpin> Read for Reader<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        wait(&self.0.port.runtime, IDLE, self.1.read(bytes))?
    }
}
impl<W: AsyncWrite + Unpin> Write for Writer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        wait(&self.0.port.runtime, IDLE, self.1.write(bytes))?
    }
    fn flush(&mut self) -> io::Result<()> {
        wait(&self.0.port.runtime, IDLE, self.1.flush())?
    }
}
impl<W: AsyncWrite + Unpin> Drop for Writer<W> {
    fn drop(&mut self) {
        let _ = wait(
            &self.0.port.runtime,
            Duration::from_millis(250),
            self.1.shutdown(),
        );
    }
}
