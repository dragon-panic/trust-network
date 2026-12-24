//! The workshop signs the definition. The assigned operator checks fresh
//! eligibility before disclosing a key, a topic or an authorization decision.
use super::*;
use protocol::channel::{Definition, History, Secrets};

#[derive(Clone, Serialize, Deserialize)]
struct Revision {
    signed: Signed<Definition>,
    secrets: Secrets,
}

#[derive(Default)]
struct Controls(Vec<Revision>);

impl Aggregate for Controls {
    type Event = Revision;

    fn validate_event(&self, event: &Revision) -> Result<()> {
        let d = &event.signed.body;
        event.signed.verify(d.channel.network)?;
        d.validate(self.0.last().map(|r| &r.signed.body))?;
        event.secrets.check(d)?;
        // Never reopen an earlier generation after rotating away from it.
        if let Some(previous) = self.0.last() {
            let prior = &previous.signed.body;
            ensure!(
                prior.key == d.key || self.0.iter().all(|r| r.signed.body.key != d.key),
                "reused content key"
            );
            ensure!(
                prior.topic == d.topic || self.0.iter().all(|r| r.signed.body.topic != d.topic),
                "reused topic"
            );
        }
        Ok(())
    }

    fn apply(&mut self, revision: &Revision) {
        self.0.push(revision.clone())
    }
}

impl Collections<'_> {
    pub fn control(
        &self,
        actor: Credential,
        request: Request,
        resolve: impl Fn(&Lookup) -> Result<Signed<Resolution>>,
        member: impl Fn(Group, Id) -> Result<bool>,
    ) -> Result<Reply> {
        let channel = request.channel;
        ensure!(channel.network == self.network, "wrong channel network");
        let (_, resolution) = self.assigned(channel.controls(), &resolve)?;
        ensure!(
            resolution.body.credential == self.network
                && resolution
                    .body
                    .assignment
                    .as_ref()
                    .is_some_and(|a| a.revision == 1),
            "wrong control assignment"
        );
        let stream = Stream::<Controls>::new(
            self.root
                .join(self.provider.id().to_string())
                .join("channels")
                .join(self.network.storage_key().to_string())
                .join(channel.id.to_string()),
        );
        if let Action::Revise {
            definition,
            secrets,
        } = request.action
        {
            definition.verify(self.network)?;
            let d = &definition.body;
            ensure!(
                d.channel == channel
                    && d.actor == actor.id
                    && d.provider == self.provider.credential(),
                "wrong workshop decision"
            );
            let position = usize::try_from(d.revision.checked_sub(1).context("missing revision")?)?;
            let reference = definition.reference()?;
            return stream.decide(|state, _| {
                if let Some(saved) = state.0.get(position) {
                    ensure!(
                        saved.signed == *definition && secrets.is_none_or(|s| s == saved.secrets),
                        "channel revision conflict"
                    );
                    return Ok((None, Reply::Revised(reference)));
                }
                let secrets = secrets
                    .or_else(|| state.0.last().map(|s| s.secrets.clone()))
                    .context("missing channel secrets")?;
                Ok((
                    Some(Revision {
                        signed: *definition,
                        secrets,
                    }),
                    Reply::Revised(reference),
                ))
            });
        }
        let state = stream.state()?;
        let current = state.0.last().context("unknown channel")?;
        let d = &current.signed.body;
        ensure!(
            d.status == Status::Active
                && d.provider == self.provider.credential()
                && d.channel == channel,
            "channel unavailable"
        );
        let deny = "channel permission denied";
        let reply = match request.action {
            Action::Open { key } => {
                ensure!(d.readers.allows(actor.id, &member), deny);
                let requested = key.unwrap_or(d.key);
                let index = state
                    .0
                    .iter()
                    .rposition(|r| r.signed.body.key == requested)
                    .context(deny)?;
                if d.history == History::FromAdmission {
                    ensure!(
                        state.0[index..].iter().all(|revision| revision
                            .signed
                            .body
                            .readers
                            .identities
                            .contains(&actor.id)),
                        deny
                    );
                }
                let issue = &state.0[index];
                Reply::Opened {
                    definition: Box::new(issue.signed.clone()),
                    key: issue.secrets.key,
                }
            }
            Action::Observe => {
                ensure!(d.observers.allows(actor.id, member), deny);
                Reply::Topic {
                    definition: Box::new(current.signed.clone()),
                    topic: current.secrets.topic,
                }
            }
            Action::Check {
                actor: subject,
                author,
                purpose,
            } => {
                // Only the assigned source can ask about a caller on its circuit.
                let c = channel.source(author)?;
                let lookup = Lookup::new(author, Some(c.collection))?;
                let answer = resolve(&lookup)?;
                lookup.verify(&answer, self.network)?;
                ensure!(
                    answer
                        .body
                        .assignment
                        .is_some_and(|a| a.locator.ids == actor),
                    deny
                );
                let audience = match purpose {
                    Use::Post => {
                        ensure!(author == subject, deny);
                        &d.writers
                    }
                    Use::Read => &d.readers,
                    Use::Follow => &d.observers,
                };
                ensure!(audience.allows(subject, member), deny);
                Reply::Checked(Box::new(current.signed.clone()))
            }
            _ => anyhow::bail!("expected channel control"),
        };
        // A concurrent rotation, retirement or policy edit invalidates an
        // outstanding roster lookup. No network calls under the journal lock.
        ensure!(
            stream
                .state()?
                .0
                .last()
                .is_some_and(|r| r.signed == current.signed),
            "channel changed"
        );
        Ok(reply)
    }
}
