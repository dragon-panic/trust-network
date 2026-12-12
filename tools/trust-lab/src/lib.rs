//! Provisioning for a single-machine demonstration.
use anyhow::{Result, ensure};
use archive::{Archive, BLOCK, MAX_FILE};
use crypto::{Id, Signed, Wallet};
use custody::Provider;
use directory::{ChangeProof, KeyChange, Locator, Registration};
use identity::{Descriptor, IdentityData};
use payment::Payment;
pub use runtime::Attachment;
use runtime::Network;
use std::{collections::BTreeMap, fs, os::unix::fs::DirBuilderExt, path::Path};
use store::atomic_write;

const VILLAGE: &[&str] = &[
    "network",
    "ids",
    "ncs",
    "mira",
    "calculator",
    "observer",
    "player",
    "society",
];
const APPLICATION: &[&str] = &[
    "auditor",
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
    pub fn register(&self, participant: &Wallet) -> Result<()> {
        let network = self.wallet("network")?;
        let proof = participant.sign(Registration {
            network: network.id(),
            recovery: network.credential(),
        })?;
        self.directory()?.register(
            &network,
            proof,
            Locator {
                ids: self.attachment.role("ids")?,
                access_point: "local".into(),
            },
        )?;
        Ok(())
    }

    pub fn rotate(&self, old: &Wallet, next: &Wallet) -> Result<()> {
        let network = self.wallet("network")?;
        let directory = self.directory()?;
        let current = directory.answer(&network, &directory::Lookup::new(old.id(), None)?)?;
        let change = KeyChange {
            network: network.id(),
            previous: old.credential(),
            next: next.credential(),
            expected_revision: current.body.credential_revision,
        };
        directory.change(
            &network,
            ChangeProof {
                approval: old.sign(change.clone())?,
                possession: next.sign(change)?,
            },
        )?;
        Ok(())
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
            let owner = self.wallet(role)?;
            directory.register(
                &admin,
                owner.sign(Registration {
                    network: admin.id(),
                    recovery: admin.credential(),
                })?,
                locator.clone(),
            )?;
            let profile = match role.as_str() {
                "catalog-a" | "catalog-b" => "kerux/catalog/1",
                "runner" => "file-inspection/1",
                "archive" | "archive-b" => "content-archive/1",
                "calculator" => "addition/1",
                other => other,
            };
            ids.publish(
                &ids_admin,
                admin.credential(),
                Descriptor {
                    profile: profile.into(),
                    description: role.clone(),
                }
                .submission(&owner, ids_admin.id(), 1, 0)?,
                |q| directory.answer(&admin, q),
            )?;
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
            )?;
            Ok(())
        };
        connect("mira", "calculator")?;
        let owner = self.attachment.role("mira")?.id;
        let watchlist = protocol::resources::Collection::named(owner, "media/watchlist/1");
        directory.assign(&admin, owner, watchlist.collection, 0, locator.clone())?;
        if application {
            let receipts = protocol::resources::Collection::named(owner, "cas/inventories/1");
            directory.assign(&admin, owner, receipts.collection, 0, locator)?;
            connect("auditor", "archive")?;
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
    let dir = lab.directory()?;
    let locator = Locator {
        ids: ids_admin.credential(),
        access_point: "local".into(),
    };
    if dir.local_record(provider.issuer.id, None).is_err() {
        dir.register_service(&admin, provider, locator)?;
    }
    ensure!(
        dir.credential(provider.issuer.id)? == provider.issuer,
        "unrecognized provider key"
    );
    let ncs = lab.ncs()?;
    let controller = lab.wallet("ncs")?;
    for actor in callers {
        ncs.permit(&controller, *actor, provider.issuer.id, true)?;
    }
    Ok(())
}
