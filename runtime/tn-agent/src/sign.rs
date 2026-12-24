//! Parse the signed type before applying any policy. No generic byte signing.
use crate::{
    console::Console,
    policy::{
        Application, External,
        Operation::{Create, Import, Lock, Register, Rotate},
        Policy, Target,
    },
    vault::Vault,
};
use anyhow::{Context, Result, ensure};
use serde::de::DeserializeOwned;
use std::{
    io::{Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use trust_network::{
    Address, Connect, Credential, Signed, Statement,
    agent::{Key, Reply},
    audit::Audit,
    invitation::Claim,
    resolution::{KeyChange, Registration},
    resources::{Content, Record, schema::Schema},
};

fn adapter(signer: &External, bytes: &[u8], until: Instant) -> Result<Vec<u8>> {
    // Bound both directions, including adapters that never close stdout.
    let (mut parent, child) = UnixStream::pair()?;
    let mut process = Command::new(&signer.program)
        .args(&signer.args)
        .stdin(OwnedFd::from(child.try_clone()?))
        .stdout(OwnedFd::from(child))
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| -> Result<Vec<u8>> {
        parent.set_write_timeout(Some(until.saturating_duration_since(Instant::now())))?;
        parent.write_all(bytes)?;
        parent.shutdown(std::net::Shutdown::Write)?;
        let mut signature = [0; 65];
        let mut n = 0;
        while n < signature.len() {
            parent.set_read_timeout(Some(until.saturating_duration_since(Instant::now())))?;
            let count = parent.read(&mut signature[n..])?;
            if count == 0 {
                break;
            }
            n += count;
        }
        ensure!(n == 64, "invalid signer output");
        while Instant::now() < until {
            if let Some(status) = process.try_wait()? {
                ensure!(status.success(), "external signer failed");
                return Ok(signature[..64].to_vec());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        anyhow::bail!("external signer timed out")
    })();
    if result.is_err() {
        let _ = process.kill();
        let _ = process.wait();
    }
    result
}

fn introduction(b: &Connect) -> Result<(Target<'_>, String)> {
    ensure!(b.supported(), "invalid profile");
    let mode = if b.profile == protocol::RESTRICTED_PROFILE {
        " restricted circuit (the agent cannot see the requested permissions)"
    } else {
        ""
    };
    Ok((
        Target {
            issuer: Some(b.network),
            service: Some(b.service),
            profile: Some(&b.service_profile),
            mode: Some(&b.profile),
            ..Default::default()
        },
        format!(
            "network {} key {} service {} key {} profile {}{mode}",
            b.network.id,
            Address::of(&b.network.key),
            b.service.id,
            Address::of(&b.service.key),
            b.service_profile
        ),
    ))
}

pub struct Session<'a> {
    pub clients: &'a mut [(UnixStream, crate::personas::Approval)],
    pub confirmation: &'a mut Option<bool>,
    pub approval: &'a mut Option<crate::personas::Approval>,
    pub invalidate: &'a mut Option<(String, Option<Credential>)>,
    pub vault: &'a mut Vault,
    pub policy: &'a Policy,
    pub app: &'a Application,
    pub console: &'a mut Console,
    pub until: Instant,
    pub fingerprint: Address,
    pub choices: &'a crate::policy::Choices,
    pub pending_choice: &'a mut Option<crate::policy::Choice>,
}

pub fn check_label(label: &str) -> Result<()> {
    ensure!(
        (1..=80).contains(&label.len())
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
        "invalid name"
    );
    Ok(())
}

pub fn check_name(keys: &[Key], identity: &str, name: &str) -> Result<()> {
    check_label(identity)?;
    check_label(name)?;
    ensure!(
        !keys
            .iter()
            .any(|k| k.identity == identity && k.name == name),
        "name already installed"
    );
    ensure!(
        name == "initial" || keys.iter().any(|k| k.identity == identity),
        "missing identity"
    );
    Ok(())
}

pub fn check_key(keys: &[Key], key: &Key) -> Result<()> {
    check_name(keys, &key.identity, &key.name)?;
    for k in keys {
        ensure!(
            (key.identity == k.identity) == (key.credential.id == k.credential.id),
            "inconsistent identity"
        );
        ensure!(key.credential.key != k.credential.key, "duplicate key");
    }
    Ok(())
}

impl Session<'_> {
    pub(crate) fn check_issuer(&self, issuer: Credential) -> Result<()> {
        ensure!(
            self.approval.as_ref().and_then(|p| p.network) == Some(issuer),
            "missing or wrong network authority"
        );
        Ok(())
    }

    pub fn keys(&self) -> Vec<Key> {
        let mut keys = self.vault.keys();
        keys.extend(self.policy.external.iter().map(|e| e.key.clone()));
        keys.sort_by(|a, b| (&a.identity, &a.name).cmp(&(&b.identity, &b.name)));
        keys
    }

    pub fn install(
        &mut self,
        identity: String,
        name: String,
        path: Option<std::path::PathBuf>,
        fresh: Option<trust_network::Id>,
    ) -> Result<Reply> {
        let operation = if path.is_some() { Import } else { Create };
        let keys = self.keys();
        ensure!(
            self.app
                .allows(operation, &identity, &name, &Target::default()),
            "denied"
        );
        if let Some(id) = fresh {
            ensure!(
                self.app.manager && path.is_none() && name == "initial",
                "expected fresh initial key"
            );
            if let Some(key) = keys
                .iter()
                .find(|k| k.identity == identity && k.name == name)
            {
                ensure!(
                    key.credential.id == id && self.vault.wallet(key).is_some(),
                    "conflicting initial key"
                );
                return Ok(Reply::Installed(key.clone()));
            }
            ensure!(
                keys.iter()
                    .all(|k| k.identity != identity && k.credential.id != id),
                "conflicting identity"
            );
        }
        check_name(&keys, &identity, &name)?;
        let source = path
            .as_ref()
            .map(|p| format!(" from {p:?}"))
            .or_else(|| fresh.map(|id| format!(" with new subject {id}")))
            .unwrap_or_default();
        self.console.approve(
            &format!(
                "{:?} requests {operation:?} {identity}/{name}{source}\nrequest {}",
                self.app.program, self.fingerprint
            ),
            self.until,
        )?;
        let wallet = if let Some(path) = path {
            crate::vault::import(&path)?
        } else if let Some(id) = fresh {
            crypto::Wallet::for_id(id)?
        } else if let Some(k) = keys.iter().find(|k| k.identity == identity) {
            crypto::Wallet::for_id(k.credential.id)?
        } else {
            crypto::Wallet::new()?
        };
        let key = Key {
            identity,
            name,
            credential: wallet.credential(),
        };
        check_key(&keys, &key)?;
        self.vault.insert(&key, wallet)?;
        Ok(Reply::Installed(key))
    }

    pub fn sign<T: Statement + DeserializeOwned>(
        &mut self,
        key: Key,
        body: String,
        op: crate::policy::Operation,
        inspect: impl FnOnce(&T) -> Result<(Target<'_>, String)>,
    ) -> Result<Reply> {
        let issuer = key.credential;
        let local = self.vault.wallet(&key);
        let external = self.policy.external.iter().find(|e| e.key == key);
        ensure!(local.is_some() || external.is_some(), "unknown credential");
        let statement: T = serde_json::from_str(&body)?;
        ensure!(
            serde_json::to_string(&statement)? == body,
            "noncanonical request"
        );
        let (target, details) = inspect(&statement)?;
        let pin = self.approval.as_ref().and_then(|p| p.network);
        if self.app.interactive
            && op == crate::policy::Operation::Record
            && let Some(channel_network) = target.issuer
        {
            self.check_issuer(channel_network)?;
        }
        if let Some(pin) = pin {
            ensure!(
                target.network.is_none_or(|id| id == pin.id)
                    && target.issuer.is_none_or(|c| c == pin),
                "wrong network"
            );
            if target.profile == Some(trust_network::profiles::IRS) {
                ensure!(target.service == Some(pin), "wrong directory pin");
            }
        }
        let control = self.app.control(op, &key, &target)?;
        if let Some(index) = control.ask {
            let scope = crate::policy::Choices::scope(
                &crate::vault::binding_name(&self.app.name, pin),
                index,
                &key,
                op,
                &target,
                T::SCHEMA,
                &body,
            )?;
            if !self.choices.contains(&scope) {
                let prompt = format!(
                    "\n{} {:?} control {index} for {op:?} as {}/{} ({} key {})\n{details}\n{}\nType once or session. Enter refuses > ",
                    self.app.name,
                    self.app.program,
                    key.identity,
                    key.name,
                    issuer.id,
                    Address::of(&issuer.key),
                    control.describe(op)
                );
                match self.console.decision(&prompt, self.until)?.as_str() {
                    "once" => {}
                    "session" => *self.pending_choice = Some(scope),
                    _ => anyhow::bail!("permission declined"),
                }
                self.check_task_parent()?;
            }
        }
        if op != crate::policy::Operation::Connect || self.app.confirm_connect {
            let confirmed = self.console.approve(
                &format!(
                    "{:?} requests {op:?} as {}/{} ({} key {})\n{details}\nrequest {}",
                    self.app.program,
                    key.identity,
                    key.name,
                    issuer.id,
                    Address::of(&issuer.key),
                    self.fingerprint
                ),
                self.until,
            );
            *self.confirmation = Some(confirmed.is_ok());
            confirmed?;
            self.check_task_parent()?;
        }
        control.check()?;
        let signed = if let Some(wallet) = local {
            wallet.sign(statement)?
        } else {
            let bytes = crypto::signing_bytes(issuer, &statement)?;
            let signature = adapter(external.context("no adapter")?, &bytes, self.until)?;
            Signed {
                issuer,
                body: statement,
                signature,
            }
        };
        signed.verify(issuer)?;
        control.check()?;
        Ok(Reply::Signature(signed.signature))
    }

    pub(crate) fn selected(&self, handle: trust_network::Id) -> Result<Key> {
        let (token, key) = self
            .approval
            .as_ref()
            .and_then(|a| a.signer.as_ref())
            .context("no handle")?;
        ensure!(*token == handle, "wrong handle");
        Ok(key.clone())
    }

    fn reader(
        &mut self,
        key: Key,
        details: &trust_network::agent::reader::Reader,
        previous: Option<&Signed<trust_network::authorization::Grant>>,
        op: crate::policy::Operation,
    ) -> Result<Reply> {
        use trust_network::{
            agent::reader::Access,
            authorization::{Grant, Revoke},
        };
        let grant = details.grant()?;
        let c = details.collection;
        ensure!(key.credential.id == c.subject, "wrong owner");
        let rights = match details.access {
            Access::Item(key) => format!("Read item {key}"),
            Access::List => "List collection records".into(),
            Access::Subscribe => "Subscribe to CollectionChanged notices".into(),
            Access::ListAndSubscribe => {
                "List collection records and Subscribe to CollectionChanged notices".into()
            }
        };
        let info = format!(
            "{} reader {} IDS {} key {} collection {}/{} rights {rights} through {} inclusive",
            crate::personas::destination(Some(details.network)),
            details.reader,
            details.provider.id,
            Address::of(&details.provider.key),
            c.subject,
            c.collection,
            grant.through
        );
        let target = Target {
            service: Some(details.provider),
            collection: Some(c.collection),
            ..Default::default()
        };
        if let Some(signed) = previous {
            ensure!(
                signed.issuer.id == key.credential.id && signed.body == grant,
                "wrong grant"
            );
            signed.verify(signed.issuer)?;
            let claim = Revoke {
                grant: signed.reference()?,
            };
            self.sign(key, serde_json::to_string(&claim)?, op, |_: &Revoke| {
                Ok((target, format!("Withdraw {info} grant {}", claim.grant)))
            })
        } else {
            ensure!(
                grant.through
                    >= std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_secs(),
                "expired grant"
            );
            self.sign(key, serde_json::to_string(&grant)?, op, |_: &Grant| {
                Ok((target, format!("Grant {info}")))
            })
        }
    }

    pub(crate) fn typed(&mut self, request: trust_network::agent::Request) -> Result<Reply> {
        use trust_network::agent::Request;
        let (key, schema, body) = match request {
            Request::PrepareTask { handle, task } => return self.prepare_task(handle, *task),
            Request::ActivateTask { ticket } => return self.activate_task(ticket),
            Request::ManagerReadTask { key, route } => return self.manager_read_task(key, route),
            Request::Choose { network, different } => return self.choose(network, different),
            Request::Activate { recognized } => return self.activate(recognized),
            Request::Check { handle } => {
                return Ok(Reply::Selected(self.selected(handle)?.credential.id));
            }
            Request::ReaderAs {
                handle,
                details,
                previous,
            } => {
                ensure!(details.access.item().is_some(), "only item readers");
                self.check_issuer(details.network)?;
                return self.reader(
                    self.selected(handle)?,
                    &details,
                    previous.as_deref(),
                    crate::policy::Operation::ItemReader,
                );
            }
            Request::PrivateAs {
                handle,
                domain,
                operation,
            } => {
                self.check_issuer(domain.issuer)?;
                return self.private(domain, operation, Some(self.selected(handle)?));
            }
            Request::SignAs {
                handle,
                schema,
                body,
            } => (self.selected(handle)?, schema, body),
            Request::Lock => {
                ensure!(
                    self.app.allows(Lock, "", "", &Target::default()),
                    "lock denied"
                );
                return Ok(Reply::Locked);
            }
            Request::Secrets { domain, op } => return self.secrets(domain, *op),
            _ if !self.app.manager => anyhow::bail!("management denied"),
            Request::Retention {
                key,
                offer,
                agreement,
            } => {
                use trust_network::custody::{Agreement, inventory};
                offer.verify(offer.issuer)?;
                let service = offer.issuer;
                let address = offer.reference()?;
                let terms = offer.body;
                return self.sign(key,serde_json::to_string(&agreement)?,crate::policy::Operation::Retain, |a:&Agreement|{
                    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
                    let duration=a.end.checked_sub(a.start).context("negative duration")?;
                    let step=terms.period_seconds;
                    ensure!(a.offer==address && a.end>now && step>0 && duration.is_multiple_of(step)
                       && (1..=128).contains(&(duration/step)), "invalid retention terms");
                    let (digest, bytes)=inventory(&a.inventory)?;
                    ensure!(bytes<=terms.capacity, "inventory exceeds capacity");
                    let cost=terms.installment.checked_mul(duration/step).context("price overflow")?;
                    Ok((Target{service:Some(service),..Default::default()},
                        format!("Retain {} blocks ({bytes} bytes, inventory {digest}) at {} from {} through {}. Pay {} up to {cost} credits for this agreement",a.inventory.len(),service.id,a.start,a.end,terms.payout.id)))
                });
            }
            Request::Backup(op) => return self.backup(*op),
            Request::Transfer(op) => return self.transfer(*op),
            Request::Reader {
                key,
                details,
                previous,
            } => {
                return self.reader(
                    key,
                    &details,
                    previous.as_deref(),
                    crate::policy::Operation::Reader,
                );
            }
            Request::Private { domain, operation } => return self.private(domain, operation, None),
            Request::Applications => return self.applications(None),
            Request::ApplicationsAt(issuer) => return self.applications(Some(issuer)),
            Request::Manage {
                network,
                application,
                change,
            } => return self.manage(application, network, change),
            Request::List => return Ok(Reply::Keys(self.app.list(self.keys())?)),
            Request::Create {
                identity,
                name,
                fresh,
            } => return self.install(identity, name, None, fresh),
            Request::Import {
                identity,
                name,
                path,
            } => return self.install(identity, name, Some(path), None),
            Request::Sign { key, schema, body } => (key, schema, body),
        };
        let issuer = key.credential;
        use trust_network::custody::{Ack, Order};
        match schema.as_str() {
            Order::SCHEMA if self.app.manager => self.sign(key,body,crate::policy::Operation::Delivery,|o:&Order|{
                let q=&o.quote.0;
                q.verify(q.issuer)?;
                let b=q.body.block;
                let t=&q.body.terms;
                let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
                ensure!(t.expires>now && t.price<=o.ceiling && matches!(b.bytes,4096|262144), "invalid delivery quote");
                Ok((Target{service:Some(q.issuer),..Default::default()},
                    format!("Buy {} ({} bytes) from {} for {} credits payable to {}, expires {}. Session {} ceiling {} credits", b.hash,b.bytes,q.issuer.id,t.price,t.payout.id,t.expires,o.session,o.ceiling)))
            }),
            Ack::SCHEMA if self.app.manager => self.sign(key,body,crate::policy::Operation::Delivery,|a:&Ack|{
                ensure!(matches!(a.item.bytes,4096|262144), "invalid delivery");
                Ok((Target::default(),format!("Acknowledge verified block {} ({} bytes), dispatch {} for settlement",a.item.address,a.item.bytes,a.dispatch)))
            }),
            Connect::SCHEMA => self.sign(key, body, crate::policy::Operation::Connect, introduction),
            Claim::SCHEMA => self.sign(key,body,Register,|b:&Claim|{
                b.check(issuer,b.network)?;
                Ok((Target{network:Some(b.network.id),..Default::default()},format!("Redeem offer {} for application {} on {} with network recovery key {}. Enrollment only.",b.offer,b.application.reference()?,b.network.id,Address::of(&b.network.key))))
            }),
            Registration::SCHEMA => self.sign(key, body, Register, |b: &Registration| {
                Ok((
                    Target {
                        network: Some(b.network),
                        ..Default::default()
                    },
                    format!(
                        "network {} recovery {} key {}\nSharing a recovery credential can link identities.",
                        b.network,
                        b.recovery.id,
                        Address::of(&b.recovery.key)
                    ),
                ))
            }),
            KeyChange::SCHEMA => self.sign(key, body, Rotate, |b: &KeyChange| {
                ensure!(
                    b.previous.id == b.next.id
                        && b.previous != b.next
                        && [b.previous, b.next].contains(&issuer),
                    "invalid rotation"
                );
                Ok((
                    Target {
                        network: Some(b.network),
                        ..Default::default()
                    },
                    format!(
                        "network {} at revision {} replace {} with {}",
                        b.network,
                        b.expected_revision,
                        Address::of(&b.previous.key),
                        Address::of(&b.next.key)
                    ),
                ))
            }),
            Record::SCHEMA => {
                let keys = self.keys();
                self.sign(key, body, crate::policy::Operation::Record, |b: &Record| {
                    b.validate(issuer, b.item, &b.schema)?;
                    let collection = b.item.collection.collection;
                    let mut links = String::new();
                    let channel = if b.schema == trust_network::channel::EVENT {
                        let h = trust_network::channel::Event::inspect(issuer.id, b)?.header;
                        links.push_str(&format!("\nPrivate channel {} on {} key {}. Terms {}. Event {} sequence {}. The agent cannot read the ciphertext.",
                            h.channel.id, h.channel.network.id, Address::of(&h.channel.network.key), h.terms, h.operation, h.sequence));
                        if let Some(payload) = h.attachment {
                            links.push_str(&format!("\nEncrypted attachment {} bytes, digest {}.", payload.length, payload.sha256));
                        }
                        Some(h.channel.network)
                    } else { None };
                    if b.schema == trust_network::community::CHANGE {
                        let seat: trust_network::community::Seat = serde_json::from_value(b.content.json()?)?;
                        ensure!(seat.club.authority == issuer && seat.record(b.revision)? == *b, "invalid roster decision");
                        links.push_str(&format!("\nClub roster on {} at desk {} for {} key {} · reader {} editor {} through {}",
                            seat.club.network.id,seat.club.desk.id,seat.person.id,Address::of(&seat.person.key),seat.reader,seat.editor,seat.through));
                    }
                    for (relation, link) in b.content.links() {
                        let subject = link.item().collection.subject;
                        let address = trust_network::resources::address::ResourceAddress { network: None, link: link.clone() };
                        links.push_str(&format!("\n{relation} -> {address}"));
                        if subject != issuer.id && keys.iter().any(|k| k.credential.id == subject) {
                            links.push_str(" (another locally controlled identity)");
                        }
                    }
                    let action = if b.content == Content::Removed {
                        "remove"
                    } else {
                        "write"
                    };
                    Ok((
                        Target {
                            collection: Some(collection),
                            schema: Some(&b.schema),
                            item: Some(b.item.key),
                            issuer: channel,
                            ..Default::default()
                        },
                        format!(
                            "{action} {collection}/{} revision {} schema {} links {} content {}{links}",
                            b.item.key,
                            b.revision,
                            b.schema,
                            b.content.links().count(),
                            Address::of(&serde_json::to_vec(&b.content)?)
                        ),
                    ))
                })
            }
            Schema::SCHEMA => {
                self.sign(key, body, crate::policy::Operation::Schema, |b: &Schema| {
                    b.validate()?;
                    Ok((
                        Target {
                            schema: Some(&b.name),
                            ..Default::default()
                        },
                        format!("publish schema {}", b.name),
                    ))
                })
            }
            Audit::SCHEMA => self.sign(key, body, crate::policy::Operation::Audit, |b: &Audit| {
                ensure!(!b.samples.is_empty(), "empty audit");
                Ok((
                    Target::default(),
                    format!(
                        "report inventory {} deadline {} samples {}",
                        b.inventory,
                        b.deadline,
                        b.samples.len()
                    ),
                ))
            }),
            _ => anyhow::bail!("unknown statement"),
        }
    }
}

#[test]
fn introduction_uses_the_same_policy_target_and_reports_only_the_signed_mode() -> Result<()> {
    use protocol::{Opening, profiles};
    use trust_network::Wallet;
    let network = Wallet::new()?.credential();
    let actor = Wallet::new()?;
    let service = Wallet::new()?.credential();
    let ordinary = Opening::begin(network, &actor, service, profiles::IDS)?;
    let restricted = Opening::restricted(network, &actor, service, profiles::IDS)?;
    for (request, limited) in [(&ordinary.request, false), (&restricted.request, true)] {
        let (target, prompt) = introduction(&request.body)?;
        assert!(target.network.is_none());
        assert_eq!(target.issuer, Some(network));
        assert!(prompt.contains(&Address::of(&network.key).to_string()));
        assert_eq!(target.service, Some(service));
        assert!(target.collection.is_none() && target.schema.is_none());
        assert!(prompt.contains(profiles::IDS));
        assert_eq!(prompt.contains("restricted circuit"), limited);
    }
    let mut unsupported = restricted.request.body;
    unsupported.service_profile = profiles::ARCHIVE.into();
    assert!(introduction(&unsupported).is_err());
    unsupported.profile = "unknown/1".into();
    assert!(introduction(&unsupported).is_err());
    Ok(())
}
