//! A local attachment names one method. No negotiation or fallback.
use super::pipe;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The adapter supplies duplex streams to the existing framed protocol.
pub type Stream = pipe::Pipe;
pub type RoutedChannel = super::Channel<Stream, Stream>;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConnectionMethod {
    pub method: String,
    pub endpoint: String,
}

impl ConnectionMethod {
    /// Preserve existing bare FIFO paths in operator files and signed records.
    pub fn decode(text: &str) -> Result<Self> {
        ensure!((1..=1024).contains(&text.len()), "invalid endpoint size");
        if text.starts_with('{') {
            let value: Self = serde_json::from_str(text)?;
            ensure!(
                protocol::resources::versioned(&value.method) && !value.endpoint.is_empty(),
                "invalid connection method"
            );
            if value.method == pipe::METHOD {
                value.local_path()?;
            }
            Ok(value)
        } else {
            pipe::validate(Path::new(text))?;
            Ok(Self {
                method: pipe::METHOD.into(),
                endpoint: text.into(),
            })
        }
    }
    pub fn from_path(path: &Path) -> Result<Self> {
        Self::decode(path.to_str().context("expected UTF-8 endpoint")?)
    }
    pub fn local_path(&self) -> Result<PathBuf> {
        ensure!(
            self.method == pipe::METHOD,
            "unsupported connection method {:?}",
            self.method
        );
        let path = PathBuf::from(&self.endpoint);
        pipe::validate(&path)?;
        Ok(path)
    }
    pub fn connect(&self) -> Result<Stream> {
        let path = self.local_path()?;
        pipe::Pipe::connect(&path)
            .with_context(|| format!("service unavailable at {}", path.display()))
    }
}
