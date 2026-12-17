//! Stage outside the event stream. Only an accepted revision can expose a source.
use super::*;
use protocol::resources::{Data, Exact, FRAME_BYTES, Payload, transfer::Backing};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
};

pub type Placement<'a> = dyn Fn(&Exact, Payload, &Path) -> Result<Data> + 'a;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

impl Collections<'_> {
    /// Local retention orders require an exact revision in this IDS history.
    /// No lookup of a stable name and no reader grant is implied.
    pub fn accepted_manifest(&self, pin: &Exact) -> Result<Address> {
        let state = self.stream(pin.item.collection).state()?;
        let stored = state
            .history
            .iter()
            .find(|s| s.record.body.item == pin.item && s.record.body.revision == pin.revision)
            .context("unknown edition")?;
        ensure!(
            stored.verify(self.network, stored.receipt.issuer, pin.item, &pin.schema)? == *pin,
            "wrong edition"
        );
        stored
            .record
            .body
            .content
            .manifest()
            .context("expected a pinned manifest")
    }

    fn directory(&self, pin: &Exact) -> PathBuf {
        self.root
            .join(self.provider.id().to_string())
            .join("payloads")
            .join(self.network.id.to_string())
            .join(pin.digest.to_string())
    }
    pub(super) fn stage(
        &self,
        pin: &Exact,
        p: Payload,
        actor: Credential,
        offset: u64,
        bytes: &[u8],
    ) -> Result<()> {
        ensure!(
            p.length <= MAX_BYTES && bytes.len() == p.part(offset)?,
            "invalid payload frame"
        );
        let path = self.directory(pin).join(actor.id.to_string());
        fs::create_dir_all(&path)?;
        let temp = path.join(crypto::Id::new()?.to_string());
        store::atomic_write(&temp, bytes)?;
        fs::rename(temp, path.join(offset.to_string()))?;
        Ok(())
    }

    pub(super) fn complete(
        &self,
        pin: &Exact,
        p: Payload,
        actor: Credential,
        allow_repack: bool,
    ) -> Result<()> {
        ensure!(p.length <= MAX_BYTES, "payload exceeds IDS storage limit");
        let dir = self.directory(pin);
        fs::create_dir_all(&dir)?;
        let staging = dir.join(actor.id.to_string());
        let path = dir.join("bytes");
        if !path.try_exists()? {
            let tmp = dir.join(crypto::Id::new()?.to_string());
            let write = (|| -> Result<()> {
                use std::os::unix::fs::OpenOptionsExt;
                let mut file = File::options()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&tmp)?;
                let mut hash = Sha256::new();
                for offset in (0..p.length).step_by(FRAME_BYTES) {
                    let part =
                        fs::read(staging.join(offset.to_string())).context("incomplete payload")?;
                    ensure!(part.len() == p.part(offset)?, "wrong frame length");
                    hash.update(&part);
                    file.write_all(&part)?;
                }
                ensure!(
                    Address::from_bytes(hash.finalize().into()) == p.sha256,
                    "payload digest mismatch"
                );
                file.sync_all()?;
                fs::rename(&tmp, &path)?;
                File::open(&dir)?.sync_all()?;
                Ok(())
            })();
            if write.is_err() {
                let _ = fs::remove_file(tmp);
            }
            write?;
        }
        if staging.try_exists()? {
            fs::remove_dir_all(staging)?;
        }
        if allow_repack && let Some(place) = self.placement {
            let data = place(pin, p, &path)?;
            self.set_source(pin, p, &data)?;
        }
        Ok(())
    }
    /// Local operator policy, independent of the signed acceptance.
    pub fn set_source(&self, pin: &Exact, payload: Payload, data: &Data) -> Result<()> {
        let dir = self.directory(pin);
        fs::create_dir_all(&dir)?;
        if *data == Data::ByteStream {
            verify_path(&dir.join("bytes"), payload)?;
        }
        let tmp = dir.join(crypto::Id::new()?.to_string());
        store::save(&tmp, data)?;
        fs::rename(tmp, dir.join("source"))?;
        File::open(dir)?.sync_all()?;
        Ok(())
    }
    pub fn local_payload(&self, pin: &Exact, payload: Payload) -> Result<PathBuf> {
        let path = self.directory(pin).join("bytes");
        verify_path(&path, payload)?;
        Ok(path)
    }
    pub(super) fn source(&self, pin: &Exact) -> Result<Data> {
        let path = self.directory(pin).join("source");
        if path.try_exists()? {
            store::load(&path)
        } else {
            Ok(Data::ByteStream)
        }
    }
    pub(super) fn restore_data(&self, pin: &Exact, p: Payload, backing: &Backing) -> Result<()> {
        if let Backing::Bytes(bytes) = backing {
            ensure!(Payload::of(bytes) == p, "invalid restored data");
            let dir = self.directory(pin);
            fs::create_dir_all(&dir)?;
            store::install_or_compare(&dir.join("bytes"), bytes)?;
        }
        self.set_source(pin, p, &backing.source())
    }
    pub(super) fn part(&self, pin: &Exact, p: Payload, offset: u64) -> Result<Reply> {
        let mut bytes = vec![0; p.part(offset)?];
        let mut file =
            File::open(self.directory(pin).join("bytes")).context("payload unavailable")?;
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(&mut bytes)?;
        Ok(Reply::Part { offset, bytes })
    }
}

fn verify_path(path: &Path, payload: Payload) -> Result<()> {
    let mut hash = Sha256::new();
    let size = std::io::copy(&mut File::open(path)?, &mut hash)?;
    ensure!(
        size == payload.length && Address::from_bytes(hash.finalize().into()) == payload.sha256,
        "corrupt IDS payload"
    );
    Ok(())
}
