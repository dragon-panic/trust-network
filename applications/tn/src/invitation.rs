use crate::local::{Home, label, load, names, private_dir, save};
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
use trust_network::{Address, Authority, invitation::Invitation};

#[derive(Args)]
pub struct Invite {
    /// Ask the operator for a single enrollment opportunity.
    #[arg(long)]
    once: bool,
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
pub fn invite(home: &Home, args: Invite) -> Result<Value> {
    let net = home.authority(&args.network)?;
    let mut invitation = Invitation::new(&net)?;
    if args.once {
        use trust_network::{
            Id,
            invitation::{Reference, offer},
        };
        let expires = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs()
            + args.seconds.unwrap_or(600);
        let receipt = offer(
            &net,
            Reference {
                id: Id::new()?,
                expires,
            },
        )?;
        invitation.enrollment = Some(receipt.body.reference);
    }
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
    Ok(
        json!({"network":invitation.issuer.id.to_string(),"authority":Address::of(&invitation.issuer.key).to_string(),"bootstrap":invitation.bootstrap,"enrollment":invitation.enrollment,"offer":invitation.enrollment.as_ref().map(|v|v.id.to_string()),"fingerprint":invitation.fingerprint()?.to_string(),"enrolled":false}),
    )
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
            .take(16385)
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
    let proposed = Authority::bootstrap(invitation.issuer, &invitation.bootstrap)?;
    let conflict = home
        .path("pin-conflicts")
        .join(invitation.issuer.id.to_string());
    let mut replacing = None;
    for existing in names(&dir)? {
        let other: Authority = load(&dir.join(&existing))?;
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
            ensure!(
                other.endpoint == proposed.endpoint || (existing == name && args.replace_endpoint),
                "different endpoint requires explicit replacement"
            );
        }
    }
    ensure!(
        replacing.is_some() || args.replace_pin.is_none(),
        "no matching previous network pin"
    );
    let authority = invitation.verify(expected)?;
    if let Some(old) = replacing {
        let history = home
            .path("pin-history")
            .join(old.issuer.id.to_string())
            .join(Address::of(&old.issuer.key).to_string());
        save(&history, &old, true)?;
    }
    save(&path, &authority, true)?;
    if conflict.try_exists()? {
        fs::remove_file(&conflict)?;
        fs::File::open(conflict.parent().unwrap())?.sync_all()?;
    }
    result["attached"] = json!(name);
    Ok(result)
}
