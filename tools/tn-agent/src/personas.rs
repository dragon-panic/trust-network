//! The terminal selects the subject. Only that verified connection can activate
//! a credential and use its handle. A remembered selection permits a fresh choice.
use crate::{
    policy::{Application, Operation, Target},
    sign::{Session, check_key, check_name},
};
use anyhow::{Context, Result, ensure};
use trust_network::{
    Credential, Id,
    agent::{self, Change, Key, Reply},
};

pub struct Approval {
    pub application: String,
    pub subject: Id,
    pub signer: Option<(Id, Key)>,
    pub pending: Option<(Id, agent::task::Task)>,
    pub task: Option<crate::task::Bound>,
}

impl Session<'_> {
    fn describe(&self, app: &Application) -> Result<agent::Application> {
        let binding = self.vault.binding(app);
        let mut personas = vec![];
        let mut active = None;
        let keys = self.keys();
        for key in keys
            .iter()
            .filter(|k| binding.subjects.contains(&k.credential.id))
        {
            if Some(key.credential.id) == binding.active {
                active = Some(key.identity.clone());
            }
            personas.push(key.identity.clone());
        }
        personas.dedup();
        Ok(agent::Application {
            name: app.name.clone(),
            program: app.program.clone(),
            manager: app.manager,
            interactive: app.interactive,
            confirm_connect: app.confirm_connect,
            allow: app.permissions()?,
            effective: app.effective(&keys, binding.active)?,
            personas,
            active,
            review: None,
        })
    }

    pub fn applications(&self) -> Result<Reply> {
        let local = self.app.can_review().then(|| self.vault.keys());
        Ok(Reply::Applications(
            self.policy
                .applications
                .iter()
                .map(|a| {
                    let mut application = self.describe(a)?;
                    let Some(local) = &local else {
                        return Ok(application);
                    };
                    let activated = self
                        .clients
                        .iter()
                        .filter(|(_, approval)| {
                            approval.application == a.name && approval.task.is_none()
                        })
                        .filter_map(|(_, approval)| approval.signer.as_ref().map(|(_, key)| key))
                        .collect::<Vec<_>>();
                    application.review = Some(a.review(&activated, local, &self.policy.external));
                    Ok(application)
                })
                .collect::<Result<_>>()?,
        ))
    }

    pub fn manage(&mut self, name: String, change: Change) -> Result<Reply> {
        let app = self
            .policy
            .applications
            .iter()
            .find(|a| a.name == name && !a.manager)
            .context("unknown application")?;
        let mut binding = self.vault.binding(app);
        let keys = self.keys();
        let subject = |label: &str| -> Result<Id> {
            Ok(keys
                .iter()
                .find(|k| k.identity == label)
                .context("unknown persona")?
                .credential
                .id)
        };
        let mut invalidate = true;
        let details = match change {
            Change::Bind(label) => {
                let id = subject(&label)?;
                ensure!(
                    keys.iter()
                        .any(|k| k.credential.id == id && app.eligible(&label, &k.name)),
                    "ineligible"
                );
                ensure!(!binding.subjects.contains(&id), "already bound");
                invalidate = binding.subjects.is_empty();
                if invalidate {
                    binding.active = Some(id);
                }
                binding.subjects.push(id);
                format!("Bind {label} ({id}). Reusing a persona lets applications correlate it.")
            }
            Change::Unbind(label) => {
                let id = subject(&label)?;
                ensure!(binding.subjects.contains(&id), "unbound");
                binding.subjects.retain(|s| *s != id);
                if binding.active == Some(id) {
                    binding.active = None;
                }
                format!("Unbind {label} ({id})")
            }
            Change::Use(label) => {
                let id = subject(&label)?;
                ensure!(binding.subjects.contains(&id), "unbound");
                binding.active = Some(id);
                format!("Select {label} ({id})")
            }
            Change::Clear => {
                binding.active = None;
                "Clear the default".into()
            }
        };
        self.console.approve(
            &format!(
                "{details} for {} {:?}\nPermissions {}",
                name,
                app.program,
                app.permissions()?
            ),
            self.until,
        )?;
        self.vault.remember(&name, binding);
        if invalidate {
            *self.invalidate = Some(name);
        }
        Ok(Reply::Applications(vec![self.describe(app)?]))
    }

    fn prompt(&mut self) -> Result<Id> {
        let app = self.app;
        ensure!(app.interactive, "selection disabled");
        let keys = self.keys();
        let eligible: std::collections::BTreeSet<_> = keys
            .iter()
            .filter(|k| app.eligible(&k.identity, &k.name))
            .map(|k| k.identity.as_str())
            .collect();
        let creation = if app.offers_creation() {
            " Insert new before NAME to create."
        } else {
            ""
        };
        let prompt = format!(
            "\n{} {:?} requests a persona\nPermissions {}\nEligible {:?}\nSharing a persona lets applications correlate it. New personas need enrollment.\nType once NAME or remember NAME.{creation} Enter refuses > ",
            app.name,
            app.program,
            app.permissions()?,
            eligible
        );
        let answer = self.console.decision(&prompt, self.until)?;
        let words: Vec<_> = answer.split_whitespace().collect();
        let (mode, label, create) = match words.as_slice() {
            [mode, name] => (*mode, *name, false),
            [mode, "new", name] => (*mode, *name, true),
            _ => anyhow::bail!("no choice"),
        };
        ensure!(matches!(mode, "once" | "remember"), "no choice");
        let id = if create {
            check_name(&keys, label, "initial")?;
            ensure!(
                app.allows(Operation::Create, label, "initial", &Target::default())
                    && app.eligible(label, "initial"),
                "creation denied"
            );
            let wallet = crypto::Wallet::new()?;
            let key = Key {
                identity: label.into(),
                name: "initial".into(),
                credential: wallet.credential(),
            };
            check_key(&keys, &key)?;
            self.vault.insert(&key, wallet)?;
            key.credential.id
        } else {
            ensure!(eligible.contains(label), "ineligible");
            keys.iter()
                .find(|k| k.identity == label)
                .context("no such key")?
                .credential
                .id
        };
        if mode == "remember" {
            let mut binding = self.vault.binding(app);
            if !binding.subjects.contains(&id) {
                binding.subjects.push(id);
            }
            binding.active = Some(id);
            self.vault.remember(&app.name, binding);
        }
        *self.invalidate = Some(app.name.clone());
        Ok(id)
    }

    pub fn choose(&mut self, different: bool) -> Result<Reply> {
        ensure!(
            !self.app.manager && self.approval.is_none(),
            "invalid choice"
        );
        let binding = self.vault.binding(self.app);
        let subject =
            match binding.active {
                Some(id) if !different => {
                    ensure!(
                        binding.subjects.contains(&id)
                            && self.keys().iter().any(|k| k.credential.id == id
                                && self.app.eligible(&k.identity, &k.name)),
                        "selection unavailable"
                    );
                    id
                }
                _ => self.prompt()?,
            };
        *self.approval = Some(Approval {
            application: self.app.name.clone(),
            subject,
            signer: None,
            pending: None,
            task: None,
        });
        Ok(Reply::Selected(subject))
    }

    pub fn activate(&mut self, recognized: Option<Credential>) -> Result<Reply> {
        let keys = self.keys();
        let approval = self.approval.as_mut().context("no selection")?;
        ensure!(approval.signer.is_none(), "already selected");
        let key = keys
            .into_iter()
            .find(|k| {
                k.credential.id == approval.subject
                    && recognized.map_or(k.name == "initial", |c| c == k.credential)
                    && self.app.eligible(&k.identity, &k.name)
            })
            .context("no matching key")?;
        let handle = Id::new()?;
        let credential = key.credential;
        approval.signer = Some((handle, key));
        Ok(Reply::Ready { credential, handle })
    }
}
