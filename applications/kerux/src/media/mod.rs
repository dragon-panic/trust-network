//! Kerux VOD pilot. The signed media edition is portable across catalog decisions.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
use {
    archive::{DeliveryGrant, MAX_FILE, ObjectReader, Parcel, Purpose, Share, pack},
    circuit::Pattern,
    crypto::{Address, Id, Signed, Statement},
    runtime::Network,
    screening::access::{KeyDesk, Membership},
    store::atomic_write,
    store::install_or_compare,
    transfer::Reader,
    transfer::Request,
    transfer::archive_client::ArchiveClient,
    transport::with_channel,
    types::now,
};
pub mod catalog;
pub mod indexed;
pub mod membership;
pub mod meter;
pub mod watchlist;
use meter::Pass;
use screening::{BlockProfile, Screening, Terms};
mod playlist;
mod progress;
const MAX_SEGMENTS: usize = 512;
const TERM: u64 = 7 * 86400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub bytes: usize,
    pub duration_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub title: String,
    pub root: Address,
    pub segments: Vec<Segment>,
}
impl Statement for Edition {
    const SCHEMA: &'static str = "kerux/vod-mpegts/1";
}
impl Edition {
    pub fn validate(&self) -> Result<usize> {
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
        self.segments.iter().try_fold(0usize, |total, s| {
            ensure!(
                s.duration_us > 0
                    && s.duration_us <= 3_600_000_000
                    && s.bytes > 0
                    && s.bytes % 188 == 0,
                "invalid MPEG-TS segment"
            );
            total
                .checked_add(s.bytes)
                .filter(|n| *n <= MAX_FILE)
                .context("edition exceeds archive limit")
        })
    }
}

#[derive(Serialize, Deserialize)]
struct Upload {
    input: Address,
    share: Share,
    parcel: Parcel,
    through: u64,
}
fn prepared<T: Serialize + serde::de::DeserializeOwned>(
    path: &Path,
    create: impl FnOnce() -> Result<T>,
) -> Result<T> {
    if !path.try_exists()? {
        let value = create()?;
        match atomic_write(path, &serde_json::to_vec(&value)?) {
            Ok(()) => return Ok(value),
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|io| io.kind() == std::io::ErrorKind::AlreadyExists) => {}
            Err(e) => return Err(e),
        }
    }
    store::load(path)
}
fn upload_path(lab: &Network, owner: &crypto::Wallet, output: &Path) -> Result<std::path::PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let destination = parent.join(output.file_name().context("edition needs a filename")?);
    let fingerprint = Address::of(&serde_json::to_vec(&(
        owner.id(),
        destination.as_os_str().as_bytes(),
    ))?);
    let dir = lab.path.join("outbox/media");
    fs::create_dir_all(&dir)?;
    Ok(dir.join(format!("{fingerprint}.json")))
}

pub fn replicate(
    lab: &Network,
    publisher: &str,
    output: &Path,
    archive: &str,
) -> Result<Signed<archive::Inventory>> {
    ensure!(archive == "archive-b", "select the second archive");
    let owner = lab.wallet(publisher)?;
    let edition: Signed<Edition> = store::load(output)?;
    edition.verify(owner.credential())?;
    let draft: Upload = store::load(&upload_path(lab, &owner, output)?)?;
    ensure!(
        draft.parcel.root == edition.body.root,
        "publisher outbox differs from edition"
    );
    let host = lab.wallet(archive)?;
    let custody = ArchiveClient {
        network: lab,
        host: &host,
    }
    .retain(&owner, &draft.parcel, draft.through, now()?)?;
    custody.verify(host.credential())?;
    ensure!(
        custody.body.root == edition.body.root
            && custody.body.owner == owner.id()
            && custody.body.through == draft.through,
        "archive returned different custody terms"
    );
    Ok(custody)
}

/// The private publisher outbox makes a retry select the original encoding and retention term.
pub fn publish(
    lab: &Network,
    publisher: &str,
    title: &str,
    playlist: &Path,
    output: &Path,
) -> Result<Signed<Edition>> {
    let (segments, bytes) = playlist::load(playlist)?;
    let owner = lab.wallet(publisher)?;
    let mut edition = Edition {
        title: title.into(),
        root: Address::of(&bytes),
        segments,
    };
    edition.validate()?;
    let path = upload_path(lab, &owner, output)?;
    let input = Address::of(&serde_json::to_vec(&edition)?);
    if output.try_exists()? {
        let prior: Signed<Edition> = store::load(output)?;
        prior.verify(owner.credential())?;
        ensure!(
            prior.body.title == edition.title && prior.body.segments == edition.segments,
            "edition output conflict"
        );
        let draft: Upload = store::load(&path)
            .context("publisher outbox required to compare the original media")?;
        ensure!(
            draft.input == input && draft.share.root == prior.body.root,
            "edition input conflict"
        );
        return Ok(prior);
    }
    let draft = prepared(&path, || {
        let (share, parcel) = pack(&bytes)?;
        Ok(Upload {
            input,
            share,
            parcel,
            through: now()? + TERM,
        })
    })?;
    ensure!(
        draft.input == input,
        "publication conflict with prepared edition"
    );
    let host = lab.wallet("archive")?;
    ArchiveClient {
        network: lab,
        host: &host,
    }
    .retain(&owner, &draft.parcel, draft.through, now()?)?;
    let service = lab.attachment.role("collection")?;
    let desk = KeyDesk::at(&lab.providers, service, owner.credential());
    lab.call(
        &owner,
        "collection",
        Pattern::Command,
        &draft.share,
        |_, c, share| desk.deposit(c, &share),
    )?;
    edition.root = draft.share.root;
    let edition = owner.sign(edition)?;
    save(output, &edition)?;
    Ok(edition)
}

#[derive(Serialize, Deserialize)]
struct Admission {
    grant: DeliveryGrant,
    pass: Pass,
}
/// Re-exporting a membership uses its original delivery grant and preserves spent bytes.
pub struct DeliveryOffer<'a> {
    pub archive: &'a str,
    pub limit: u64,
    pub rate: u32,
}
pub fn admit(
    lab: &Network,
    publisher: &str,
    edition: &Signed<Edition>,
    member: &str,
    limit: u64,
    rate: u32,
    output: &Path,
) -> Result<()> {
    admit_offer(
        lab,
        publisher,
        edition,
        member,
        DeliveryOffer {
            archive: "archive",
            limit,
            rate,
        },
        output,
    )
}
pub fn admit_offer(
    lab: &Network,
    publisher: &str,
    edition: &Signed<Edition>,
    member: &str,
    offer: DeliveryOffer<'_>,
    output: &Path,
) -> Result<()> {
    let DeliveryOffer {
        archive,
        limit,
        rate,
    } = offer;
    ensure!(
        matches!(archive, "archive" | "archive-b"),
        "unknown archive"
    );
    let owner = lab.wallet(publisher)?;
    edition.verify(owner.credential())?;
    edition.body.validate()?;
    ensure!(
        limit > 0 && limit.checked_mul(u64::from(rate)).is_some(),
        "invalid delivery allowance or fee ceiling"
    );
    let reader = lab.attachment.role(member)?.id;
    let viewer = lab.directory()?.credential(reader)?;
    let root = edition.body.root;
    let host = lab.wallet(archive)?;
    let inventory = lab.call(
        &owner,
        archive,
        Pattern::Query,
        &root,
        |server, caller, root| archive::Archive::at(&lab.providers, server).inventory(caller, root),
    )?;
    inventory.verify(host.credential())?;
    ensure!(
        inventory.body.owner == owner.id() && inventory.body.through >= now()?,
        "no current custody for this edition"
    );
    let access = owner.sign(Membership {
        service: lab.attachment.role("collection")?,
        member: reader,
        release: root,
        through: inventory.body.through,
    })?;
    let dir = lab.path.join("outbox").join("members");
    fs::create_dir_all(&dir)?;
    // The grant identity belongs to this membership, independent of the export filename.
    let membership = access.reference()?;
    let path = if archive == "archive" && viewer == lab.attachment.role(member)? {
        dir.join(format!("{membership}.json"))
    } else {
        let binding = Address::of(&serde_json::to_vec(&(
            membership,
            host.credential(),
            viewer,
        ))?);
        dir.join(format!("{binding}.json"))
    };
    let clearer = lab.wallet("clearer")?;
    let admission = prepared(&path, || {
        let session = Id::new()?;
        let terms = clearer.sign(Terms {
            block_profile: BlockProfile::LabArchive,
            session,
            release: access.reference()?,
            viewer,
            payee: owner.id(),
            delivery_picodollars_per_byte: rate,
            providers: vec![host.credential()],
            catalogs: vec![],
            allowance: limit,
            extent: 1,
            royalty: 0,
            referral_bps: 0,
        })?;
        Ok(Admission {
            grant: DeliveryGrant {
                reference: Some(session),
                root,
                reader,
                purpose: Purpose::Retrieval,
                through: access.body.through,
                byte_limit: limit,
            },
            pass: Pass {
                access: access.clone(),
                terms,
            },
        })
    })?;
    ensure!(
        admission.pass.access == access
            && admission.pass.terms.body.viewer == viewer
            && admission.pass.terms.body.providers == [host.credential()]
            && admission.grant.byte_limit == limit
            && admission.pass.terms.body.delivery_picodollars_per_byte == rate,
        "existing membership has different terms"
    );
    let bytes = serde_json::to_vec(&admission.pass)?;
    if output.try_exists()? {
        ensure!(fs::read(output)? == bytes, "membership output conflict");
    }
    Screening::open(&lab.providers, clearer.credential(), &admission.pass.terms)?;
    let authorization = admission.pass.terms.reference()?;
    lab.call(
        &owner,
        archive,
        Pattern::Command,
        &admission.grant,
        |server, c, g| {
            archive::Archive::at(&lab.providers, server).authorize_for(c, g, Some(authorization))
        },
    )?;
    install_or_compare(output, &bytes)
}

pub enum Authority {
    Key,
    Delivery,
}

pub fn withdraw(
    lab: &Network,
    publisher: &str,
    pass: &Pass,
    authority: Authority,
) -> Result<Signed<protocol::authorization::RevocationReceipt>> {
    use protocol::authorization::RevocationReceipt;
    meter::quote(&lab.attachment, pass)?;
    let owner = lab.wallet(publisher)?;
    pass.access.verify(owner.credential())?;
    match authority {
        Authority::Key => {
            let receipt =
                lab.call(
                    &owner,
                    "collection",
                    Pattern::Command,
                    &pass.access,
                    |service, caller, membership| {
                        KeyDesk::at(&lab.providers, service.credential(), owner.credential())
                            .withdraw(service, caller, &membership)
                    },
                )?;
            RevocationReceipt::verify(
                &receipt,
                lab.attachment.role("collection")?,
                "keydesk/1",
                pass.access.reference()?,
            )?;
            Ok(receipt)
        }
        Authority::Delivery => {
            let (name, _) = lab
                .attachment
                .roles
                .iter()
                .find(|(_, cred)| **cred == pass.terms.body.providers[0])
                .context("unknown archive")?;
            let grant = DeliveryGrant {
                reference: Some(pass.terms.body.session),
                root: pass.access.body.release,
                reader: pass.access.body.member,
                purpose: Purpose::Retrieval,
                through: pass.access.body.through,
                byte_limit: pass.terms.body.allowance,
            };
            let receipt = lab.call(
                &owner,
                name,
                Pattern::Command,
                &grant,
                |service, caller, grant| {
                    archive::Archive::at(&lab.providers, service).revoke(caller, &grant)
                },
            )?;
            RevocationReceipt::verify(
                &receipt,
                pass.terms.body.providers[0],
                "content-archive/1",
                grant.digest()?,
            )?;
            Ok(receipt)
        }
    }
}

#[derive(Default, Serialize)]
pub struct Playback {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decisions: Option<Vec<meter::DispatchTiming>>,
    pub batches: usize,
    pub segments: usize,
    pub media_bytes: u64,
    pub ciphertext_bytes: u64,
    pub block_requests: u64,
    pub duration_us: u64,
}
#[derive(Default)]
pub struct Selection {
    pub output: Option<std::path::PathBuf>,
    pub resume: bool,
    pub key_cache: Option<std::path::PathBuf>,
    pub measure: bool,
    pub start: usize,
    pub count: Option<usize>,
    pub max_picodollars: Option<u64>,
}
pub fn play(
    reader: &Reader<'_>,
    edition: &Signed<Edition>,
    pass: &Pass,
    receipts: &Path,
    start: usize,
    count: Option<usize>,
    output: impl Write,
) -> Result<Playback> {
    play_selection(
        reader,
        edition,
        pass,
        receipts,
        Selection {
            start,
            count,
            ..Selection::default()
        },
        output,
    )
}
pub fn play_selection(
    reader: &Reader<'_>,
    edition: &Signed<Edition>,
    pass: &Pass,
    receipts: &Path,
    selection: Selection,
    output: impl Write,
) -> Result<Playback> {
    ensure!(
        reader
            .attachment
            .roles
            .values()
            .any(|pin| *pin == edition.issuer),
        "unrecognized publisher"
    );
    edition.verify(edition.issuer)?;
    let film = &edition.body;
    let total = film.validate()?;
    let quote = meter::quote(reader.attachment, pass)?;
    ensure!(
        pass.access.body.release == film.root
            && pass.access.issuer == edition.issuer
            && pass.terms.body.viewer == reader.wallet.credential()
            && quote.through >= now()?,
        "pass does not cover viewer and edition"
    );
    ensure!(
        pass.terms.body.providers[0] == reader.attachment.role("archive")?
            || selection.max_picodollars.is_some(),
        "fallback archive requires --max-picodollars"
    );
    let journal = meter::ViewerJournal::open(receipts, pass, &quote, selection.max_picodollars)?;
    let mut output = progress::Output::open(
        progress::Destination {
            receipts,
            member: reader.wallet.id(),
            root: film.root,
            edition: edition.reference()?,
            output: selection.output.as_deref(),
            count: selection.count,
            segments: film.segments.len(),
        },
        output,
        selection.start,
        selection.resume,
    )?;
    let start = output.next();
    let end = output.end;
    let net = reader.attachment.role("network")?.id;
    let obtain_share = || -> Result<Share> {
        with_channel(
            reader.peer,
            net,
            reader.wallet,
            reader.attachment.role("collection")?,
            |c| {
                c.call(
                    Pattern::Query,
                    &Request::StreamShare {
                        root: film.root,
                        grant: pass.access.clone(),
                    },
                )
            },
        )
    };
    let share: Share = match &selection.key_cache {
        Some(path) if path.try_exists()? => store::load(path)?,
        Some(path) => {
            let share = obtain_share()?;
            ensure!(share.root == film.root, "unexpected media share");
            save(path, &share)?;
            share
        }
        None => obtain_share()?,
    };
    ensure!(share.root == film.root, "unexpected media share");
    with_channel(
        reader.peer,
        net,
        reader.wallet,
        pass.terms.body.providers[0],
        |c| {
            let mut stats = Playback {
                decisions: selection.measure.then(Vec::new),
                ..Playback::default()
            };
            let mut object = ObjectReader::open(&share, MAX_FILE, |address| {
                let mut blocks = meter::fetch(c, reader, pass, &[address], &journal, &mut stats)?;
                Ok(blocks.remove(0))
            })?;
            ensure!(
                object.len() == total,
                "edition and manifest length disagree"
            );
            let mut offset = film.segments[..start]
                .iter()
                .map(|s| s.bytes)
                .sum::<usize>();
            for segment in &film.segments[start..end] {
                let range = offset..offset + segment.bytes;
                let needed = object.needed(range.clone())?;
                let mut batches = needed.chunks(meter::BATCH_SIZE);
                let mut blocks = std::collections::VecDeque::new();
                let bytes = object.read(range, |_| {
                    if blocks.is_empty() {
                        blocks.extend(meter::fetch(
                            c,
                            reader,
                            pass,
                            batches.next().context("missing block in plan")?,
                            &journal,
                            &mut stats,
                        )?);
                    }
                    blocks.pop_front().context("missing block")
                })?;
                output.segment(&bytes)?;
                stats.media_bytes += segment.bytes as u64;
                stats.segments += 1;
                stats.duration_us += segment.duration_us;
                offset += segment.bytes;
            }
            Ok(stats)
        },
    )
}

pub use store::save;
