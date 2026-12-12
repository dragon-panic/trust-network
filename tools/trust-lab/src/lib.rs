//! Provisioning for a single-machine demonstration.
use anyhow::{Result, ensure};
use archive::{Archive, BLOCK, MAX_FILE};
use crypto::{Id, Signed, Wallet};
use custody::Provider;
use directory::Locator;
use identity::{Descriptor, IdentityData};
use payment::Payment;
pub use runtime::Attachment;
use runtime::Network;
use std::{collections::BTreeMap, fs, os::unix::fs::DirBuilderExt, path::Path};
use store::atomic_write;

const VILLAGE: &[&str] = &["network", "ids", "ncs", "mira", "calculator", "observer"];
const APPLICATION: &[&str] = &[
    "jo",
    "reader",
    "archive",
    "archive-b",
    "runner",
    "clearer",
    "payment",
    "arbiter",
    "collection",
    "discovery",
    "relay",
    "insurer",
    "catalog-a",
    "catalog-b",
];

pub struct Lab(Network);
impl std::ops::Deref for Lab {
    type Target = Network;
    fn deref(&self) -> &Network {
        &self.0
    }
}
impl Lab {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self(Network::open(path)?))
    }
    pub fn add(&self, actor: &Wallet, a: i64, b: i64) -> Result<i64> {
        calculator::add(self, actor, a, b)
    }
    pub fn initialize(path: &Path, application: bool) -> Result<Self> {
        ensure!(!path.exists(), "network path already exists");
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let staging = parent.join(format!(".network-{}", Id::new()?));
        fs::DirBuilder::new().mode(0o700).create(&staging)?;
        let outcome = (|| -> Result<()> {
            let vault = staging.join("wallets");
            fs::create_dir(&vault)?;
            let mut roles = BTreeMap::new();
            let names = VILLAGE.iter().chain(if application {
                APPLICATION.iter()
            } else {
                [].iter()
            });
            for name in names {
                let wallet = Wallet::new()?;
                atomic_write(
                    &vault.join(format!("{name}.json")),
                    &serde_json::to_vec(&wallet)?,
                )?;
                roles.insert((*name).to_owned(), wallet.credential());
            }
            let attachment = Attachment {
                profile: "trust-internet-lab/1".to_owned(),
                collection: Id::new()?,
                roles,
            };
            atomic_write(
                &staging.join("attachment.json"),
                &serde_json::to_vec_pretty(&attachment)?,
            )?;
            let lab = Self::open(&staging)?;
            lab.bootstrap(application)?;
            fs::rename(&staging, path)?;
            fs::File::open(parent)?.sync_all()?;
            Ok(())
        })();
        if let Err(err) = outcome {
            let _ = fs::remove_dir_all(&staging);
            return Err(err);
        }
        Self::open(path)
    }
    fn bootstrap(&self, application: bool) -> Result<()> {
        let admin = self.wallet("network")?;
        let ids_admin = self.wallet("ids")?;
        let ncs_admin = self.wallet("ncs")?;
        let directory = self.directory()?;
        let ids = IdentityData::at(&self.providers, ids_admin.credential());
        let ncs = self.ncs()?;
        let locator = Locator {
            ids: ids_admin.credential(),
            access_point: "local".into(),
        };
        for (role, credential) in &self.attachment.roles {
            ids.associate(&ids_admin, None, *credential)?;
            directory.assign(&admin, credential.id, None, locator.clone())?;
            let owner = self.wallet(role)?;
            let profile = match role.as_str() {
                "catalog-a" | "catalog-b" => "kerux/catalog/1",
                "runner" => "file-inspection/1",
                "archive" | "archive-b" => "content-archive/1",
                "calculator" => "addition/1",
                other => other,
            };
            ids.publish(owner.sign(Descriptor {
                profile: profile.into(),
                description: role.clone(),
            })?)?;
            for bootstrap in [admin.id(), ids_admin.id()] {
                ncs.permit(&ncs_admin, credential.id, bootstrap, true)?;
            }
        }
        let connect = |actor: &str, service: &str| -> Result<()> {
            ncs.permit(
                &ncs_admin,
                self.attachment.role(actor)?.id,
                self.attachment.role(service)?.id,
                true,
            )
        };
        connect("mira", "calculator")?;
        if application {
            for actor in ["mira", "jo", "reader", "observer"] {
                for service in [
                    "runner",
                    "archive",
                    "archive-b",
                    "collection",
                    "clearer",
                    "discovery",
                    "catalog-a",
                    "catalog-b",
                ] {
                    connect(actor, service)?;
                }
            }
            for (actor, service) in [
                ("mira", "payment"),
                ("jo", "payment"),
                ("reader", "payment"),
                ("clearer", "payment"),
                ("arbiter", "payment"),
                ("runner", "archive"),
                ("archive", "clearer"),
                ("archive-b", "clearer"),
                ("runner", "discovery"),
                ("mira", "relay"),
                ("calculator", "relay"),
            ] {
                connect(actor, service)?;
            }
            let archive = self.wallet("archive")?;
            Archive::at(&self.providers, &archive).provision(
                self.attachment.role("mira")?.id,
                (MAX_FILE + BLOCK) as u64 * 8,
            )?;
            let cashier = self.wallet("payment")?;
            let payment = Payment::at(&self.providers, &cashier);
            payment.admit(self.attachment.role("clearer")?)?;
            payment.issue(self.attachment.role("mira")?.id, 1_000_000)?;
        }
        Ok(())
    }
}
/// The network operator chooses whom to introduce to this participant.
pub fn enroll(lab: &Network, provider: &Signed<Provider>, callers: &[Id]) -> Result<()> {
    provider.verify(provider.issuer)?;
    let admin = lab.wallet("network")?;
    let ids_admin = lab.wallet("ids")?;
    let ids = IdentityData::at(&lab.providers, ids_admin.credential());
    let dir = lab.directory()?;
    let locator = Locator {
        ids: ids_admin.credential(),
        access_point: "local".into(),
    };
    if ids.credential(provider.issuer.id).ok() != Some(provider.issuer) {
        ids.associate(&ids_admin, None, provider.issuer)?;
    }
    if dir
        .local_record(provider.issuer.id)
        .ok()
        .map(|b| b.body.locator)
        != Some(locator.clone())
    {
        dir.assign(&admin, provider.issuer.id, None, locator)?;
    }
    let ncs = lab.ncs()?;
    let controller = lab.wallet("ncs")?;
    for actor in callers {
        ncs.permit(&controller, *actor, provider.issuer.id, true)?;
    }
    Ok(())
}
