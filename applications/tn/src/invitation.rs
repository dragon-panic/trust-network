use crate::local::{Home, Installed, label, load, names, private_dir, save};
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use trust_network::{
    Address, Id,
    direct::{Addresses, Installation},
    invitation::{Invitation, MAX_INPUT, Reference, offer},
};

#[derive(Args)]
pub struct Prepare {
    network: String,
    #[arg(long)]
    device: String,
    #[arg(long)]
    directory: std::net::SocketAddrV4,
    #[arg(long)]
    storage: std::net::SocketAddrV4,
}

pub fn prepare(home: &Home, args: Prepare) -> Result<Value> {
    let path = home.path("links").join(label(&args.network)?);
    let addresses = Addresses {
        directory: args.directory,
        storage: args.storage,
    };
    let link = if path.try_exists()? {
        let link = home.installation(&args.network)?;
        ensure!(
            link.matches(&args.device, addresses),
            "reader link already configured differently"
        );
        link
    } else {
        let link = Installation::new(args.device, addresses)?;
        save(&path, &link, false)?;
        link
    };
    Ok(serde_json::to_value(link.peer())?)
}

#[derive(Args)]
pub struct Invite {
    /// Include a signed LAN contact from tn-node contacts.
    #[arg(long, conflicts_with_all = ["qr", "qr_file"])]
    contact: Option<PathBuf>,
    /// Ask the operator for a single enrollment opportunity.
    #[arg(long)]
    once: bool,
    /// Choose an offer ID or recover its original expiry after a lost reply.
    #[arg(long, requires = "once")]
    operation: Option<Id>,
    #[arg(long,requires="once",value_parser=clap::value_parser!(u64).range(1..=86400))]
    seconds: Option<u64>,
    network: String,
    #[arg(long)]
    out: Option<PathBuf>,
    /// Render the invitation in the terminal with qrencode.
    #[arg(long)]
    qr: bool,
    #[arg(long)]
    qr_file: Option<PathBuf>,
}
#[derive(Args)]
pub struct Join {
    /// A text invitation. Omit to paste a link.
    #[arg(conflicts_with_all=["scan","link"])]
    file: Option<PathBuf>,
    #[arg(long, conflicts_with = "link")]
    scan: Option<PathBuf>,
    #[arg(long)]
    link: Option<String>,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    inspect: bool,
    #[arg(long)]
    fingerprint: Option<Address>,
    /// Accept a verified new location for the same authority.
    #[arg(long, requires = "fingerprint")]
    replace_endpoint: bool,
    /// After independent verification, replace the named network's old key fingerprint.
    #[arg(long,requires_all=["fingerprint","name"])]
    replace_pin: Option<Address>,
}

fn qr(link: &str, kind: &str) -> Result<Vec<u8>> {
    let mut child = Command::new("/usr/bin/qrencode")
        .args(["-t", kind, "-o", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("qrencode unavailable")?;
    child.stdin.take().unwrap().write_all(link.as_bytes())?;
    let out = child.wait_with_output()?;
    ensure!(out.status.success(), "cannot encode invitation, use a file");
    Ok(out.stdout)
}
fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedOffer {
    attachment: Address,
    seconds: u64,
    reference: Reference,
}

fn prepare_offer(
    dir: &Path,
    id: Id,
    attachment: Address,
    seconds: u64,
    now: u64,
) -> Result<Reference> {
    let path = dir.join(id.to_string());
    if path.try_exists()? {
        let saved: SavedOffer = load(&path)?;
        ensure!(
            saved.reference.id == id && saved.attachment == attachment && saved.seconds == seconds,
            "different terms for offer {id}"
        );
        return Ok(saved.reference);
    }
    let reference = Reference {
        id,
        expires: now.checked_add(seconds).context("expiry overflow")?,
    };
    save(
        &path,
        &SavedOffer {
            attachment,
            seconds,
            reference: reference.clone(),
        },
        false,
    )?;
    Ok(reference)
}

pub fn invite(home: &Home, args: Invite) -> Result<Value> {
    let net = home.authority(&args.network)?;
    let mut invitation = if let Some(path) = &args.contact {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_INPUT as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= MAX_INPUT, "oversize contact");
        Invitation::direct(&net, serde_json::from_slice(&bytes)?)?
    } else {
        Invitation::new(&net)?
    };
    if !args.once {
        return render(invitation, args);
    }
    // Serialize selection through output installation. A failed output must
    // leave the same offer available for a retry with a different file name.
    let dir = home.path("offers");
    private_dir(&dir)?;
    let lock = fs::File::open(&dir)?;
    if args.operation.is_some() {
        lock.lock()?;
    } else {
        lock.try_lock()
            .context("another invitation is in progress")?;
    }
    let pending = dir.join(format!(".pending-{}", net.issuer.id));
    let previous = pending
        .try_exists()?
        .then(|| load::<Id>(&pending))
        .transpose()?;
    let id = match args.operation.or(previous) {
        Some(id) => id,
        None => Id::new()?,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let fresh = !dir.join(id.to_string()).try_exists()?;
    ensure!(
        previous != Some(id) || !fresh,
        "missing saved terms for offer {id}"
    );
    let reference = prepare_offer(
        &dir,
        id,
        invitation.fingerprint()?,
        args.seconds.unwrap_or(600),
        now,
    )?;
    ensure!(
        now < reference.expires,
        "offer {id} expired. Choose a fresh --operation UUID for a new offer"
    );
    if fresh {
        save(&pending, &id, true)?;
    }
    let result = (|| {
        invitation.enrollment = Some(offer(&net, reference)?.body.reference);
        render(invitation, args)
    })()
    .with_context(|| format!("retry this invitation with --operation {id}"))?;
    if fresh || previous == Some(id) {
        fs::remove_file(&pending)?;
        lock.sync_all()?;
    }
    Ok(result)
}

#[test]
fn retry_preserves_expiry_and_binds_attachment_and_lifetime() -> Result<()> {
    let id = Id::new()?;
    let dir = std::env::temp_dir().join(format!("tn-offer-{id}"));
    let pin = Address::of(b"home");
    let first = prepare_offer(&dir, id, pin, 600, 100)?;
    let retry = prepare_offer(&dir, id, pin, 600, 350)?;
    assert_eq!(retry.expires, 700);
    assert!(retry == first);
    assert!(prepare_offer(&dir, id, Address::of(b"other"), 600, 350).is_err());
    assert!(prepare_offer(&dir, id, pin, 1200, 350).is_err());
    fs::remove_dir_all(dir)?;
    Ok(())
}

fn render(invitation: Invitation, args: Invite) -> Result<Value> {
    let link = invitation.link()?;
    let mut result = preview(&invitation)?;
    result["link"] = json!(link);
    if args.qr {
        result["qr"] = json!(String::from_utf8(qr(&link, "UTF8")?)?);
    }
    if let Some(path) = args.qr_file {
        create(&path, &qr(&link, "PNG")?)?;
    }
    if let Some(path) = args.out {
        create(&path, &serde_json::to_vec(&invitation)?)?;
    }
    Ok(result)
}
fn prompt(text: &str) -> Result<String> {
    eprint!("{text} > ");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().into())
}
fn preview(invitation: &Invitation) -> Result<Value> {
    let mut preview = json!({
        "network": invitation.issuer.id.to_string(),
        "authority": Address::of(&invitation.issuer.key).to_string(),
        "bootstrap": invitation.bootstrap,
        "enrollment": invitation.enrollment,
        "offer": invitation.enrollment.as_ref().map(|v|v.id.to_string()),
        "fingerprint": invitation.fingerprint()?.to_string(),
        "enrolled": false,
    });
    if let Some(contact) = &invitation.contact {
        preview["addresses"] = json!(contact.body.addresses);
        preview["storage"] = json!(contact.body.storage.binding.issuer.id.to_string());
        preview["expires"] = json!(contact.body.attachment.body.until);
    }
    Ok(preview)
}

pub fn join(home: &Home, args: Join) -> Result<Value> {
    let input = if let Some(path) = args.scan {
        let out = Command::new("/usr/bin/zbarimg")
            .args(["--quiet", "--raw", "--nodbus", "-"])
            .stdin(fs::File::open(path)?)
            .output()
            .context("zbarimg unavailable")?;
        ensure!(out.status.success(), "unreadable invitation code");
        String::from_utf8(out.stdout)?
    } else if let Some(link) = args.link {
        link
    } else if let Some(path) = args.file {
        let mut text = String::new();
        fs::File::open(path)?
            .take(MAX_INPUT as u64 + 1)
            .read_to_string(&mut text)?;
        text
    } else {
        prompt("Paste invitation link")?
    };
    let invitation = Invitation::parse(&input)?;
    let mut result = preview(&invitation)?;
    if args.inspect {
        return Ok(result);
    }
    eprintln!("Proposed attachment only. Enrollment and persona selection are separate.\n{result}");
    let name = match args.name {
        Some(name) => name,
        None => prompt("Local network name")?,
    };
    label(&name)?;
    let expected = match args.fingerprint {
        Some(v) => v,
        None => prompt("Enter fingerprint confirmed independently with the operator")?.parse()?,
    };
    ensure!(
        expected == invitation.fingerprint()?,
        "invitation fingerprint mismatch"
    );
    let dir = home.path("networks");
    private_dir(&dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(".lock"))?;
    lock.lock()?;
    let path = home.network(&name)?;
    let mut proposed = invitation.pin(expected)?;
    let conflict = home
        .path("pin-conflicts")
        .join(invitation.issuer.id.to_string());
    let mut replacing = None;
    for existing in names(&dir)? {
        let installed: Installed = load(&dir.join(&existing))?;
        let other = installed.pin;
        if existing == name || other.issuer.id == invitation.issuer.id {
            ensure!(
                other.issuer.id == invitation.issuer.id,
                "name belongs to another network"
            );
            if other.issuer != invitation.issuer {
                let old = Address::of(&other.issuer.key);
                let new = Address::of(&invitation.issuer.key);
                if existing != name || args.replace_pin != Some(old) {
                    save(&conflict, &proposed, true)?;
                    anyhow::bail!(
                        "network suspended. Installed key {old} proposed key {new}. Confirm independently and rejoin with the original invitation or --replace-pin {old}"
                    )
                }
                replacing = Some(other.clone());
            }
            let old_contact = installed
                .direct
                .as_ref()
                .map(|d| d.contact.reference())
                .transpose()?;
            let new_contact = invitation
                .contact
                .as_ref()
                .map(|c| c.reference())
                .transpose()?;
            ensure!(
                (other.endpoint == proposed.endpoint && old_contact == new_contact)
                    || (existing == name && args.replace_endpoint),
                "different endpoint requires explicit replacement"
            );
            if existing == name
                && other.issuer == proposed.issuer
                && other.endpoint == proposed.endpoint
            {
                proposed = other;
            }
        }
    }
    ensure!(
        replacing.is_some() || args.replace_pin.is_none(),
        "no matching previous network pin"
    );
    let direct = if invitation.contact.is_some() {
        Some(home.installation(&name)?.attach(&invitation, expected)?)
    } else {
        invitation.verify(expected)?;
        None
    };
    if let Some(old) = replacing {
        let history = home
            .path("pin-history")
            .join(old.issuer.id.to_string())
            .join(Address::of(&old.issuer.key).to_string());
        save(&history, &old, true)?;
    }
    save(
        &path,
        &Installed {
            pin: proposed,
            direct,
        },
        true,
    )?;
    if conflict.try_exists()? {
        fs::remove_file(&conflict)?;
        fs::File::open(conflict.parent().unwrap())?.sync_all()?;
    }
    result["attached"] = json!(name);
    if invitation.contact.is_some() {
        match home
            .authority(&name)
            .and_then(|net| net.resolve(net.issuer.id))
        {
            Ok(_) => result["delivery"] = json!("ready"),
            Err(error) => {
                eprintln!("attached, delivery pending. {error:#}");
                result["delivery"] = json!("pending");
            }
        }
    }
    Ok(result)
}
