//! Local attachment and service wiring. Wallets stand for different principals
//! on one trusted machine. Each provider owns a separate directory of streams.
use crate::{
    archive::{Archive, BLOCK, MAX_FILE},
    circuit::{Caller, Circuit, Ncs, Pattern},
    clearing::Parties,
    crypto::{Credential, Id, Wallet},
    identity::{Descriptor, Directory, IdentityData, Locator},
    payment::Payment,
    store::atomic_write,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub profile: String,
    pub collection: Id,
    pub roles: BTreeMap<String, Credential>,
}
impl Attachment {
    pub fn role(&self, name: &str) -> Result<Credential> {
        self.roles
            .get(name)
            .copied()
            .with_context(|| format!("unknown lab role {name}"))
    }
    pub fn parties(&self) -> Result<Parties> {
        Ok(Parties {
            owner: self.role("mira")?,
            runner: self.role("runner")?,
            clearer: self.role("clearer")?,
            custodian: self.role("payment")?,
        })
    }
}
pub struct Lab {
    pub path: PathBuf,
    pub providers: PathBuf,
    pub attachment: Attachment,
    pub access: Option<crate::operators::Access>,
}
impl Lab {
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
    pub fn open(path: &Path) -> Result<Self> {
        let bytes = fs::read(path.join("attachment.json"))?;
        let attachment: Attachment = serde_json::from_slice(&bytes)?;
        ensure!(
            matches!(
                attachment.profile.as_str(),
                "trust-internet-lab/1" | crate::operators::PROFILE
            ),
            "unsupported attachment profile"
        );
        Ok(Self {
            access: if attachment.profile == crate::operators::PROFILE {
                Some(serde_json::from_slice(&bytes)?)
            } else {
                None
            },
            path: path.to_path_buf(),
            providers: path.join("providers"),
            attachment,
        })
    }
    pub fn wallet(&self, name: &str) -> Result<Wallet> {
        let expected = self.attachment.role(name)?;
        let wallet: Wallet = crate::reader::load(&if self.access.is_some() {
            self.path.join("wallet.json")
        } else {
            self.path.join("wallets").join(format!("{name}.json"))
        })?;
        ensure!(
            wallet.credential() == expected,
            "wallet does not match attachment"
        );
        Ok(wallet)
    }
    pub fn directory(&self) -> Result<Directory> {
        Ok(Directory::attach(
            &self.providers,
            self.attachment.role("network")?,
        ))
    }
    pub fn ncs(&self) -> Result<Ncs> {
        Ok(Ncs::at(&self.providers, self.attachment.role("ncs")?))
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
    pub fn session<T>(
        &self,
        actor: &Wallet,
        service: &Wallet,
        f: impl FnOnce(&mut Circuit) -> Result<T>,
    ) -> Result<T> {
        let ncs = self.ncs()?;
        let mut circuit = ncs.establish(&self.providers, &self.directory()?, actor, service)?;
        let result = f(&mut circuit);
        circuit.close();
        result
    }
    pub fn call<I: Serialize + DeserializeOwned, O: Serialize + DeserializeOwned>(
        &self,
        actor: &Wallet,
        role: &str,
        pattern: Pattern,
        input: &I,
        handler: impl FnOnce(&Wallet, &Caller, I) -> Result<O>,
    ) -> Result<O> {
        let service = self.wallet(role)?;
        self.session(actor, &service, |session| {
            session.call(pattern, input, |caller, request| {
                handler(&service, caller, request)
            })
        })
    }
    pub fn lookup(&self, actor: &Wallet, subject: Id) -> Result<Credential> {
        if self.access.is_some() {
            return Ok(self.resolve(subject)?.credential);
        }
        let locator = self.call(
            actor,
            "network",
            Pattern::Query,
            &subject,
            |server, c, id| {
                c.for_service(server.credential(), Pattern::Query)?;
                self.directory()?.resolve(id)
            },
        )?;
        ensure!(
            locator.access_point == "local",
            "unavailable IDS access point"
        );
        let role = self
            .attachment
            .roles
            .iter()
            .find(|(_, p)| **p == locator.ids)
            .map(|(name, _)| name)
            .context("unavailable IDS provider")?;
        self.call(actor, role, Pattern::Query, &subject, |server, c, id| {
            c.for_service(server.credential(), Pattern::Query)?;
            IdentityData::at(&self.providers, locator.ids).credential(id)
        })
    }
    pub fn add(&self, actor: &Wallet, a: i64, b: i64) -> Result<i64> {
        let service = self.wallet("calculator")?;
        ensure!(
            self.lookup(actor, service.id())? == service.credential(),
            "calculator credential mismatch"
        );
        self.call(
            actor,
            "calculator",
            Pattern::Query,
            &(a, b),
            |server, caller, (x, y)| {
                caller.for_service(server.credential(), Pattern::Query)?;
                x.checked_add(y).context("addition overflow")
            },
        )
    }
}
