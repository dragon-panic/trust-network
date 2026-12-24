//! A read pins one authenticated response. A sink can cancel by returning an
//! error. Treat its output as provisional until a complete read succeeds.
use super::*;
use anyhow::Context;
use crypto::Id;
use protocol::resources::{Data, FRAME_BYTES, Payload, transfer::Backing};
use sha2::{Digest, Sha256};
use std::{io, ops::Range};

/// Compute the commitment before signing. Submission verifies the second
/// pass over the source against this exact length and digest.
pub fn measure(mut source: impl Read) -> Result<Payload> {
    let mut hash = Sha256::new();
    let length = io::copy(&mut source, &mut hash)?;
    Ok(Payload {
        length,
        sha256: Address::from_bytes(hash.finalize().into()),
    })
}

pub trait Blocks {
    fn begin(&self, _hint: Option<&protocol::directory::TrackerHint>) -> Result<()> {
        Ok(())
    }
    fn link_stream(&self) -> bool {
        false
    }
    fn segment(
        &self,
        _service: Id,
        _root: Address,
        _count: u64,
        _first: u64,
        _addresses: &[Address],
    ) -> Result<()> {
        anyhow::bail!("linked stream disclosure disabled")
    }
    /// Readers disclose neighboring hashes only by explicit opt-in.
    fn group_width(&self) -> Option<u8> {
        None
    }
    fn describe(&self, _service: Id, _addresses: &[Address]) -> Result<()> {
        anyhow::bail!("group disclosure disabled")
    }
    fn fetch(&self, service: Id, hash: Address) -> Result<Vec<u8>>;
    fn prepare(&self, _service: Id, _hashes: &[Address]) -> Result<()> {
        Ok(())
    }
}
/// Allow IDS streaming without disclosing anything to an Archive.
impl Blocks for () {
    fn fetch(&self, _: Id, _: Address) -> Result<Vec<u8>> {
        anyhow::bail!("Archive delivery requires approval")
    }
}

pub struct Reader<'a, F> {
    client: &'a mut ResourceClient<F>,
    metadata: Stored,
    pin: Exact,
    data: Data,
    tracker: Option<Box<protocol::directory::TrackerHint>>,
    payload: Payload,
    progress: u64,
    verified: bool,
}
struct Output<'a, W> {
    sink: W,
    sent: &'a mut u64,
    limit: u64,
    hash: Sha256,
}
impl<W: Write> Write for Output<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() as u64 > self.limit - *self.sent {
            return Err(io::Error::other("excess payload bytes"));
        }
        let n = self.sink.write(buf)?;
        self.hash.update(&buf[..n]);
        *self.sent += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.sink.flush()
    }
}
impl<W> Output<'_, W> {
    fn finish(self, payload: Payload, range: Range<u64>) -> Result<bool> {
        ensure!(*self.sent == self.limit, "truncated item data");
        if range != (0..payload.length) {
            return Ok(false);
        }
        ensure!(
            Address::from_bytes(self.hash.finalize().into()) == payload.sha256,
            "item payload digest mismatch"
        );
        Ok(true)
    }
}

/// Encode for a separately authorized recipient. This contains the secret key.
pub fn reader_material(share: &layout::Share) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(share)?)
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Material {
    Stream(layout::Share),
    Joined(layout::merkle::Material),
}

impl Material {
    fn root(&self) -> Address {
        match self {
            Self::Stream(s) => s.root,
            Self::Joined(s) => s.root,
        }
    }
}

/// An authenticated exact edition. Keep its key local. No IDS connection is
/// necessary once the reader has saved the publisher evidence and objects.
pub struct Edition {
    share: Material,
    payload: Payload,
    verified: bool,
    progress: u64,
}

impl Edition {
    pub fn open(
        pin: &Exact,
        record: &Signed<Record>,
        owner: Credential,
        material: &[u8],
    ) -> Result<Self> {
        pin.verify(record, owner)?;
        let Content::MerkleV1 { root, payload, .. } = record.body.content else {
            anyhow::bail!("expected MerkleV1 publication")
        };
        ensure!(
            material.len() <= 4 * 1024 * 1024,
            "reader material too large"
        );
        let share: Material = serde_json::from_slice(material)?;
        ensure!(share.root() == root, "reader material for another root");
        Ok(Self {
            share,
            payload,
            verified: false,
            progress: 0,
        })
    }

    pub fn verified(&self) -> bool {
        self.verified
    }
    pub fn progress(&self) -> u64 {
        self.progress
    }
    pub fn payload(&self) -> Payload {
        self.payload
    }
    pub fn root(&self) -> Address {
        self.share.root()
    }

    pub fn copy(
        &mut self,
        fetch: impl FnMut(Address) -> Result<Vec<u8>>,
        out: impl Write,
    ) -> Result<layout::ReadStats> {
        self.range(0..self.payload.length, fetch, out)
    }

    pub fn range(
        &mut self,
        range: Range<u64>,
        fetch: impl FnMut(Address) -> Result<Vec<u8>>,
        out: impl Write,
    ) -> Result<layout::ReadStats> {
        self.progress = 0;
        self.verified = false;
        let mut sink = Output {
            sink: out,
            sent: &mut self.progress,
            limit: range
                .end
                .checked_sub(range.start)
                .context("inverted range")?,
            hash: Sha256::new(),
        };
        let stats = match &self.share {
            Material::Stream(s) => {
                layout::merkle::read(s, self.payload.length, range.clone(), fetch, &mut sink)?
            }
            Material::Joined(s) => s.read(self.payload.length, range.clone(), fetch, &mut sink)?,
        };
        self.verified = sink.finish(self.payload, range)?;
        Ok(stats)
    }
}

impl<F: FnMut(Request) -> Result<Reply>> Reader<'_, F> {
    pub fn edition(&self, material: &[u8]) -> Result<Edition> {
        Edition::open(
            &self.pin,
            &self.metadata.record,
            self.metadata.resolution.body.credential,
            material,
        )
    }
    pub fn metadata(&self) -> &Stored {
        &self.metadata
    }
    pub fn pin(&self) -> &Exact {
        &self.pin
    }
    pub fn data(&self) -> &Data {
        &self.data
    }
    /// Disclosing this hint can identify the host. Never copy it into a transfer.
    pub fn tracker(&self) -> Option<&protocol::directory::TrackerHint> {
        self.tracker.as_deref()
    }
    pub fn payload(&self) -> Payload {
        self.payload
    }
    pub fn progress(&self) -> u64 {
        self.progress
    }
    pub fn verified(&self) -> bool {
        self.verified
    }
    pub fn copy(&mut self, archive: &impl Blocks, out: impl Write) -> Result<()> {
        self.range(0..self.payload.length, archive, out)
    }
    pub fn range(
        &mut self,
        range: Range<u64>,
        archive: &impl Blocks,
        out: impl Write,
    ) -> Result<()> {
        self.verified = false;
        self.progress = 0;
        ensure!(
            range.start <= range.end && range.end <= self.payload.length,
            "range outside signed item"
        );
        let mut sink = Output {
            sink: out,
            sent: &mut self.progress,
            limit: range.end - range.start,
            hash: Sha256::new(),
        };
        match &self.data {
            Data::ArchiveLink { service, root } => {
                archive.begin(self.tracker.as_deref())?;
                let child = layout::Child {
                    share: root.clone(),
                    logical_bytes: self.payload.length,
                };
                let fetch = |hash| archive.fetch(*service, hash);
                let prepare = |batch: &[Address]| archive.prepare(*service, batch);
                if archive.link_stream() {
                    layout::read_child_linked(
                        &child,
                        range.clone(),
                        fetch,
                        |root, count, first, addresses| {
                            archive.segment(*service, root, count, first, addresses)
                        },
                        prepare,
                        &mut sink,
                    )?;
                } else if let Some(width) = archive.group_width() {
                    layout::read_child_grouped(
                        &child,
                        range.clone(),
                        width,
                        fetch,
                        |group| archive.describe(*service, group),
                        prepare,
                        &mut sink,
                    )?;
                } else {
                    layout::read_child_batched(&child, range.clone(), fetch, prepare, &mut sink)?;
                }
            }
            Data::ByteStream => {
                if let Some(bytes) = self.metadata.record.body.content.inline() {
                    sink.write_all(&bytes[range.start as usize..range.end as usize])?;
                } else if !range.is_empty() {
                    let start = range.start / FRAME_BYTES as u64 * FRAME_BYTES as u64;
                    for offset in (start..range.end).step_by(FRAME_BYTES) {
                        let frame = self.client.part(&self.pin, self.payload, offset, false)?;
                        let left = range.start.saturating_sub(offset) as usize;
                        let end = (range.end - offset).min(frame.len() as u64) as usize;
                        sink.write_all(&frame[left..end])?;
                    }
                }
            }
        }
        self.verified = sink.finish(self.payload, range)?;
        Ok(())
    }
}

impl<F: FnMut(Request) -> Result<Reply>> ResourceClient<F> {
    pub fn open_item(&mut self, item: Item, schema: &str) -> Result<Reader<'_, F>> {
        let (metadata, data, tracker) = self.item(item, Some(schema))?;
        let body = &metadata.record.body;
        let payload = body.content.payload().context("item has no byte data")?;
        let pin = Record::verify(
            &metadata.record,
            metadata.resolution.body.credential,
            item,
            schema,
        )?;
        Ok(Reader {
            client: self,
            metadata,
            pin,
            data,
            tracker,
            payload,
            progress: 0,
            verified: false,
        })
    }

    pub fn submit_data(
        &mut self,
        assignment_revision: u64,
        record: Signed<Record>,
        mut source: impl Read,
    ) -> Result<Exact> {
        let body = &record.body;
        Record::verify(&record, record.issuer, body.item, &body.schema)?;
        let Some(payload) = body.content.stream() else {
            anyhow::bail!("expected stream metadata")
        };
        let submission = Submission {
            provider: self.provider.id,
            assignment_revision,
            expected_revision: body.revision - 1,
            record,
        };
        let mut hash = Sha256::new();
        for offset in (0..payload.length).step_by(FRAME_BYTES) {
            let mut bytes = vec![0; payload.part(offset)?];
            source.read_exact(&mut bytes)?;
            hash.update(&bytes);
            ensure!(
                matches!(
                    (self.call)(Request::Stage(Box::new(submission.clone()), offset, bytes))?,
                    Reply::Staged
                ),
                "upload failed"
            );
        }
        ensure!(
            source.read(&mut [0])? == 0
                && Address::from_bytes(hash.finalize().into()) == payload.sha256,
            "source changed"
        );
        self.submit(assignment_revision, submission.record)
    }

    fn part(
        &mut self,
        pin: &Exact,
        payload: Payload,
        expected: u64,
        export: bool,
    ) -> Result<Vec<u8>> {
        let request = if export {
            Request::ExportData(pin.clone(), expected)
        } else {
            Request::Part(pin.clone(), expected)
        };
        let attempt = self.trace.attempt(
            Operation::ReadPart,
            Recipient::Ids(self.provider.id),
            self.item_scope(pin.item),
        );
        crate::checked(&attempt, || {
            let Reply::Part { offset, bytes } =
                self.exchange(request, &attempt, Category::Identifier)?
            else {
                anyhow::bail!("missing item frame")
            };
            ensure!(
                expected == offset && bytes.len() == payload.part(offset)?,
                "incorrect item frame"
            );
            attempt.access(Direction::In, Category::Block);
            Ok(bytes)
        })
    }

    pub(super) fn export_data(&mut self, records: &[Stored]) -> Result<Vec<Backing>> {
        let mut result = Vec::new();
        for (r, payload) in records
            .iter()
            .zip(protocol::resources::transfer::payloads(records)?)
        {
            let body = &r.record.body;
            if let Some(p) = payload {
                let pin = Record::verify(
                    &r.record,
                    r.resolution.body.credential,
                    body.item,
                    &body.schema,
                )?;
                let Reply::Source(data) = (self.call)(Request::ExportData(pin.clone(), u64::MAX))?
                else {
                    anyhow::bail!("missing delivery information")
                };
                result.push(match data {
                    Data::ArchiveLink { service, root } => Backing::Archive { service, root },
                    Data::ByteStream => {
                        let mut bytes = vec![];
                        for offset in (0..p.length).step_by(FRAME_BYTES) {
                            bytes.extend(self.part(&pin, p, offset, true)?);
                        }
                        ensure!(Payload::of(&bytes) == p, "wrong exported payload");
                        Backing::Bytes(bytes)
                    }
                });
            }
        }
        Ok(result)
    }
}
