//! An adapter opens one pair of streams for a verified destination.
use super::pipe;
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id, Signer};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Instant;

pub type Input = Box<dyn Read + Send>;
pub type Output = Box<dyn Write + Send>;
pub type RoutedChannel = super::Channel<Input, Output>;

/// One reader and one writer. Neither half has to be cloneable.
pub struct Stream {
    input: Input,
    output: Output,
}

/// Keep a caller's absolute deadline on each half, even after the opening
/// scope ends or a worker takes ownership of the stream.
struct Until<T>(Instant, T);

impl<T: Read> Read for Until<T> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        super::with_deadline(Some(self.0), || self.1.read(bytes))
    }
}

impl<T: Write> Write for Until<T> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        super::with_deadline(Some(self.0), || self.1.write(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        super::with_deadline(Some(self.0), || self.1.flush())
    }
}

impl Stream {
    pub(crate) fn until(self, deadline: Option<Instant>) -> Self {
        match deadline {
            Some(end) => Self::new(Until(end, self.input), Until(end, self.output)),
            None => self,
        }
    }

    pub fn new(input: impl Read + Send + 'static, output: impl Write + Send + 'static) -> Self {
        Self {
            input: Box::new(input),
            output: Box::new(output),
        }
    }
    pub fn split(self) -> (Input, Output) {
        (self.input, self.output)
    }
    pub fn channel(
        self,
        network: Credential,
        actor: &impl Signer,
        service: Credential,
        profile: &str,
    ) -> Result<RoutedChannel> {
        super::Channel::connect(self.input, self.output, network, actor, service, profile)
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}
impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConnectionMethod {
    pub method: String,
    pub endpoint: String,
}

pub const ROUTE: &str = "tn-route/1";

impl ConnectionMethod {
    /// Interpret an assignment only after verifying its original signed representation.
    pub fn decode(text: &str) -> Result<Self> {
        ensure!((1..=1024).contains(&text.len()), "invalid endpoint size");
        if text.starts_with('{') {
            let value: Self = serde_json::from_str(text)?;
            value.validate()?;
            Ok(value)
        } else {
            Self::from_path(Path::new(text))
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            protocol::resources::versioned(&self.method)
                && (1..=1024).contains(&self.endpoint.len())
                && !self.endpoint.chars().any(char::is_control),
            "invalid connection method"
        );
        match self.method.as_str() {
            pipe::METHOD => {
                self.local_path()?;
            }
            ROUTE => {
                self.destination()?;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn from_path(path: &Path) -> Result<Self> {
        pipe::validate(path)?;
        Ok(Self {
            method: pipe::METHOD.into(),
            endpoint: path.to_str().context("expected UTF-8 endpoint")?.into(),
        })
    }

    pub fn routed(destination: Id) -> Self {
        Self {
            method: ROUTE.into(),
            endpoint: destination.to_string(),
        }
    }

    pub fn destination(&self) -> Result<Id> {
        ensure!(self.method == ROUTE, "expected a routed destination");
        let id = self
            .endpoint
            .parse::<Id>()
            .context("invalid routed destination")?;
        ensure!(
            id.to_string() == self.endpoint,
            "noncanonical routed destination"
        );
        Ok(id)
    }

    /// Preserve the existing bare path in new local assignments.
    pub fn locator(&self) -> Result<String> {
        self.validate()?;
        if self.method == pipe::METHOD {
            return Ok(self.endpoint.clone());
        }
        let text = serde_json::to_string(self)?;
        ensure!(text.len() <= 1024, "invalid endpoint size");
        Ok(text)
    }

    pub fn local_path(&self) -> Result<&Path> {
        ensure!(
            self.method == pipe::METHOD,
            "unsupported connection method {:?} for local IPC",
            self.method
        );
        let path = Path::new(&self.endpoint);
        pipe::validate(path)?;
        Ok(path)
    }
    pub fn connect_local(&self) -> Result<Stream> {
        let path = self.local_path()?;
        pipe::connect(path).with_context(|| format!("service unavailable at {}", path.display()))
    }
}

/// Operator files use a bare string for an installed FIFO. Public invitations
/// and registrations always carry the structured form.
pub mod stored {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(value: &ConnectionMethod, out: S) -> Result<S::Ok, S::Error> {
        if value.method == pipe::METHOD {
            out.serialize_str(&value.endpoint)
        } else {
            value.serialize(out)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<ConnectionMethod, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Endpoint {
            Local(String),
            Method(ConnectionMethod),
        }
        match Endpoint::deserialize(input)? {
            Endpoint::Local(text) => {
                ConnectionMethod::from_path(Path::new(&text)).map_err(D::Error::custom)
            }
            Endpoint::Method(method) => {
                method.validate().map_err(D::Error::custom)?;
                Ok(method)
            }
        }
    }
}
