//! A publisher-signed segment map over a Kerux CAS v1 indexed object.
//! The signed bytes contain neither the private share nor a provider route.
pub mod network;
use super::{MAX_SEGMENTS, playlist, prepared, progress, save};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    fs::{self, File},
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};
use {
    cas::{self, Blocks, Child, Mode},
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    objects::MAX_FILE,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub offset: u64,
    pub bytes: u64,
    pub duration_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    KeruxCasV1,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub format: Format,
    pub title: String,
    pub root: Address,
    pub logical_bytes: u64,
    pub segments: Vec<Span>,
}
impl Statement for Edition {
    const SCHEMA: &'static str = "kerux/vod-webm-av1-opus/2";
}
impl Edition {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.title.trim().is_empty()
                && self.title.len() <= 160
                && !self.title.chars().any(char::is_control),
            "invalid film title"
        );
        ensure!(
            (1..=MAX_SEGMENTS).contains(&self.segments.len()),
            "unsupported segment count"
        );
        let mut offset = 0u64;
        for s in &self.segments {
            ensure!(
                s.offset == offset
                    && (1..=MAX_FILE as u64).contains(&s.bytes)
                    && (1..=3_600_000_000).contains(&s.duration_us),
                "invalid indexed segment"
            );
            offset = offset
                .checked_add(s.bytes)
                .context("indexed length overflow")?;
        }
        ensure!(
            offset == self.logical_bytes,
            "indexed edition length mismatch"
        );
        Ok(())
    }
}

// The packing pass checks each segment against the import pass so a concurrent
// source edit cannot produce an edition with the wrong timing or byte ranges.
struct Segments {
    files: std::vec::IntoIter<(PathBuf, Address)>,
    current: Cursor<Vec<u8>>,
}
impl Read for Segments {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let n = self.current.read(buf)?;
        if n != 0 {
            return Ok(n);
        }
        let Some((path, expected)) = self.files.next() else {
            return Ok(0);
        };
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)?;
        if Address::of(&bytes) != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "segment changed during publication",
            ));
        }
        self.current = Cursor::new(bytes);
        self.current.read(buf)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Draft {
    pub(super) input: Address,
    pub edition: Signed<Edition>,
    pub child: Child,
    pub data: Vec<Address>,
    pub index: Vec<Address>,
}

/// One staging directory belongs to one prepared publication. Only the signed
/// edition is exported publicly. A later custody step determines readiness.
pub fn publish(
    owner: &Wallet,
    playlist: &Path,
    title: &str,
    staging: &Path,
    output: &Path,
) -> Result<Signed<Edition>> {
    let mut files = Vec::new();
    let parts = playlist::scan(playlist, |path, bytes| {
        files.push((path.to_path_buf(), Address::of(bytes)));
        Ok(())
    })?;
    let mut length = 0u64;
    let segments = parts
        .into_iter()
        .map(|s| {
            let span = Span {
                offset: length,
                bytes: s.bytes as u64,
                duration_us: s.duration_us,
            };
            length += span.bytes;
            span
        })
        .collect();
    let mut edition = Edition {
        format: Format::KeruxCasV1,
        title: title.to_owned(),
        root: Address::of(&[]),
        logical_bytes: length,
        segments,
    };
    edition.validate()?;
    let input = Address::of(&serde_json::to_vec(&(
        owner.credential(),
        &edition,
        files.iter().map(|f| f.1).collect::<Vec<_>>(),
    ))?);
    fs::create_dir_all(staging)?;
    let blocks = Blocks::at(&staging.join("blocks"));
    let draft = prepared(&staging.join("draft.json"), || {
        let source = Segments {
            files: files.into_iter(),
            current: Cursor::default(),
        };
        let mut data = Vec::new();
        let (share, stats) = cas::pack(source, length, &[], Mode::Large, |a, b| {
            blocks.put(a, b)?;
            data.push(a);
            Ok(())
        })?;
        let index = data.split_off(stats.data_blocks as usize);
        edition.root = share.root;
        Ok(Draft {
            input,
            edition: owner.sign(edition)?,
            child: Child {
                share,
                logical_bytes: length,
            },
            data,
            index,
        })
    })?;
    draft.edition.verify(owner.credential())?;
    ensure!(
        draft.input == input
            && draft.edition.body.root == draft.child.share.root
            && draft.child.logical_bytes == length,
        "staging directory belongs to another publication"
    );
    save(&staging.join("share.json"), &draft.child)?;
    save(output, &draft.edition)?;
    Ok(draft.edition)
}

/// A source can schedule the upcoming batch, then supply its ciphertext in playback order.
pub trait Source {
    fn prepare(&self, _addresses: &[Address]) -> Result<()> {
        Ok(())
    }
    fn fetch(&self, address: Address) -> Result<Vec<u8>>;
}

pub struct Local {
    origin: Blocks,
    cache: Blocks,
    pub fetched: Cell<u64>,
}
impl Local {
    pub fn new(origin: &Path, session: &Path) -> Self {
        Self {
            origin: Blocks::at(origin),
            cache: Blocks::at(&session.join("blocks")),
            fetched: Cell::new(0),
        }
    }
}
impl Source for Local {
    fn fetch(&self, address: Address) -> Result<Vec<u8>> {
        if self.cache.contains(address)? {
            return self.cache.get(address);
        }
        let bytes = self.origin.get(address)?;
        self.cache.put(address, &bytes)?;
        self.fetched.set(self.fetched.get() + 1);
        Ok(bytes)
    }
}

pub struct Screening<'a> {
    pub publisher: Credential,
    pub member: Id,
    pub edition: &'a Signed<Edition>,
    pub child: &'a Child,
    pub session: &'a Path,
}

#[derive(Default, Serialize)]
pub struct Playback {
    pub segments: usize,
    pub media_bytes: u64,
    pub duration_us: u64,
}

impl Screening<'_> {
    pub fn play(
        &self,
        source: &impl Source,
        selection: &super::Selection,
        pipe: impl Write,
    ) -> Result<Playback> {
        self.edition.verify(self.publisher)?;
        let film = &self.edition.body;
        film.validate()?;
        ensure!(
            film.root == self.child.share.root && film.logical_bytes == self.child.logical_bytes,
            "share differs from signed indexed edition"
        );
        let mut output = progress::Output::open(
            progress::Destination {
                receipts: self.session,
                member: self.member,
                root: film.root,
                edition: self.edition.reference()?,
                output: selection.output.as_deref(),
                segments: film.segments.len(),
                count: selection.count,
            },
            pipe,
            selection.start,
            selection.resume,
        )?;
        let mut stats = Playback::default();
        for s in &film.segments[output.next()..output.end] {
            let mut bytes = Vec::with_capacity(s.bytes as usize);
            cas::read_child_batched(
                self.child,
                s.offset..s.offset + s.bytes,
                |a| source.fetch(a),
                |batch| source.prepare(batch),
                &mut bytes,
            )?;
            ensure!(bytes.len() as u64 == s.bytes, "incomplete indexed segment");
            stats.media_bytes += output.webm(&bytes)?;
            stats.segments += 1;
            stats.duration_us += s.duration_us;
        }
        Ok(stats)
    }
}

impl Source for swarm::download::Download<'_> {
    fn prepare(&self, addresses: &[Address]) -> Result<()> {
        self.prepare(addresses)
    }
    fn fetch(&self, address: Address) -> Result<Vec<u8>> {
        self.fetch(address)
    }
}

/// A household screening uses the same spending journal and membership
/// checks for a pipe, a file and an installed presentation session.
pub struct Paid<'a> {
    pub lab: &'a service_host::Network,
    pub viewer: &'a Wallet,
    pub pass: &'a super::membership::Pass,
    pub edition: &'a Signed<Edition>,
    pub suppliers: &'a Path,
    pub session: &'a Path,
    pub cap: u64,
    pub replace_order: Option<Address>,
    pub clearing_peer: Vec<std::ffi::OsString>,
    pub approved: Option<swarm::service::Approved<'a>>,
}
impl Paid<'_> {
    pub fn play(
        self,
        selection: &super::Selection,
        output: impl Write,
    ) -> Result<(Playback, swarm::download::Metrics)> {
        use payment::budget::Limit;
        let Self {
            lab,
            viewer,
            pass,
            edition,
            suppliers,
            session,
            cap,
            replace_order,
            clearing_peer,
            approved,
        } = self;
        let offer = &pass.purchase.offer;
        edition.verify(offer.issuer)?;
        edition.body.validate()?;
        anyhow::ensure!(
            edition.reference()? == offer.body.edition
                && edition.body.root == offer.body.root
                && edition.body.logical_bytes == offer.body.logical_bytes,
            "membership covers another edition"
        );
        let child = pass.issue(lab, viewer)?;
        let limit = Limit {
            payer: viewer.id(),
            purpose: offer.body.edition,
            cap,
        };
        let mut source = swarm::download::Download::for_screening(
            lab,
            viewer,
            suppliers,
            session,
            child.share.root,
            limit,
        )?;
        source.approved = approved;
        source.replace_order = replace_order;
        source.clearing_peer = clearing_peer;
        let screening = Screening {
            publisher: offer.issuer,
            member: viewer.id(),
            edition,
            child: &child,
            session,
        };
        let playback = screening.play(&source, selection, output)?;
        Ok((playback, source.metrics))
    }
}

pub fn status(session: &Path) -> Result<serde_json::Value> {
    let spending = swarm::download::status(session)?;
    let edition = spending.purpose.context("not a screening session")?;
    let progress = progress::checkpoints(session, spending.viewer, spending.root)?;
    ensure!(
        progress.iter().all(|p| p.edition == edition),
        "checkpoint for another edition"
    );
    Ok(serde_json::json!({"progress":progress,"spending":spending}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_ranges_must_partition_the_object() -> Result<()> {
        let mut film = Edition {
            title: "Test".into(),
            format: Format::KeruxCasV1,
            root: Address::of(b"root"),
            logical_bytes: 377,
            segments: vec![
                Span {
                    offset: 0,
                    bytes: 188,
                    duration_us: 1,
                },
                Span {
                    offset: 188,
                    bytes: 189,
                    duration_us: 1,
                },
            ],
        };
        film.validate()?;
        for offset in [0, 187, 189, u64::MAX] {
            film.segments[1].offset = offset;
            assert!(film.validate().is_err());
        }
        film.segments[1].offset = 188;
        film.logical_bytes += 188;
        assert!(film.validate().is_err());
        Ok(())
    }
}
