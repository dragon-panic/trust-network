mod outbox;
use super::*;
use std::{collections::BTreeSet, io::Write, os::unix::fs::OpenOptionsExt};
use trust_network::{
    channel::{Action, Event, Header, Kind, Reply, Request},
    channels::{self, Delivery, Source, Visibility},
    resolution::Lookup,
};

#[derive(Default, Serialize, Deserialize)]
struct State {
    sources: Vec<Source>,
    followed: bool,
    pins: BTreeSet<Pin>,
    hidden: BTreeSet<Pin>,
}

struct Row(String, Option<Task>);

// A signed withdrawal remains evidence even if the next refresh fails.
// Never display cached plaintext or issue file controls for an unavailable row.
fn unavailable(visibility: Visibility, hidden: bool, gap: bool) -> Option<&'static str> {
    match visibility {
        Visibility::Withdrawn(_) if gap => Some("withdrawn · source unavailable"),
        Visibility::Withdrawn(_) => Some("withdrawn"),
        _ if gap => Some("source unavailable"),
        Visibility::Hidden => Some("hidden"),
        Visibility::Visible if hidden => Some("hidden"),
        Visibility::Visible => None,
    }
}

fn open(
    network: &Authority,
    actor: &impl Signer,
    channel: Channel,
    selected: Option<Address>,
) -> Result<(Signed<Definition>, [u8; 32])> {
    let Reply::Opened { definition, key } = network.channel_request(
        actor,
        None,
        &Request {
            channel,
            action: Action::Open { key: selected },
        },
    )?
    else {
        anyhow::bail!("expected workshop decision")
    };
    Ok((*definition, key))
}

impl Access {
    pub(super) fn run(
        &self,
        selection: &Selection,
        task: Task,
        draft: Option<Draft>,
        page: &mut Page,
        trace: &Trace,
    ) -> Result<Outcome> {
        let channel = selection.channel;
        let actor = self.signer.observed(trace);
        let name = channel.address()?.to_string();
        let pending = format!("outbox/{name}");
        let (terms, key) = open(&self.network, &actor, channel, None)?;
        let initial = self.store.load_versioned::<State>(&name)?;
        let version = initial.as_ref().map(|(_, v)| *v);
        let mut state = initial.map(|(s, _)| s).unwrap_or_default();
        let save = |s: &State| -> Result<()> {
            let _guard = self.store.lock()?;
            ensure!(
                self.store.load_versioned::<State>(&name)?.map(|(_, v)| v) == version,
                "channel changed"
            );
            self.store.save(&name, s)
        };
        if matches!(task, Task::Refresh | Task::Page(_)) {
            state
                .sources
                .retain(|s| selection.authors.contains(&s.author));
            for author in &selection.authors {
                let source = if let Some(i) = state.sources.iter().position(|s| s.author == *author)
                {
                    &mut state.sources[i]
                } else {
                    state
                        .sources
                        .push(Source::new(channel, actor.id(), *author));
                    state.sources.last_mut().unwrap()
                };
                // A source with a failed check retains a cursor for repair.
                // Suppress cached text from this refresh until it succeeds.
                if source.refresh(&self.network, &actor).is_err() {
                    source.gap = true;
                }
            }
            save(&state)?;
            return self.page(page, &actor, &state, terms, key, task);
        }
        ensure!(
            page.channel.terms.as_ref() == Some(&terms),
            "changed channel terms"
        );
        let entries = channels::merge(&terms, &state.sources, true)?;
        let selected = |pin: Pin| entries.iter().find(|e| e.pin == pin).context("stale event");
        let message = match task {
            Task::Follow(on) => {
                state.followed = on;
                if on {
                    "Following privately. Refresh manually."
                } else {
                    "Private follow stopped."
                }
            }
            Task::Pin(pin) => {
                selected(pin)?;
                state.pins.insert(pin);
                "Pinned exact event."
            }
            Task::Hide(pin) => {
                selected(pin)?;
                state.hidden.insert(pin);
                "Hidden on this installation."
            }
            Task::Mark(pin) => {
                let seq = selected(pin)?.event.header.sequence;
                state
                    .sources
                    .iter_mut()
                    .find(|s| s.author == pin.author)
                    .context("missing source")?
                    .mark_read(seq)?;
                "Reading position saved."
            }
            Task::File(pin) => {
                let entry = selected(pin)?;
                let hash = entry.event.header.key;
                let key = if hash == terms.body.key {
                    key
                } else {
                    open(&self.network, &actor, channel, Some(hash))?.1
                };
                let bytes = channels::attachment(&self.network, &actor, entry, &key)?;
                if let Some(path) = &self.export {
                    let mut file = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .mode(0o600)
                        .open(path)?;
                    file.write_all(&bytes)?;
                    file.sync_all()?;
                } else {
                    self.store
                        .save(&format!("attachment/{}", pin.digest), &bytes)?;
                }
                return Ok(Outcome::Content(format!(
                    "Saved {} verified bytes.",
                    bytes.len()
                )));
            }
            Task::Retire(pin) => {
                self.retire(&pending, &state, &terms, pin)?;
                page.channel.actions.clear();
                return Ok(Outcome::Content(
                    "Retired superseded operation. Refresh before sending.".into(),
                ));
            }
            Task::Retry(pin, provider) => {
                self.retry(&pending, &actor, &terms, pin, provider)?;
                page.channel.actions.clear();
                return Ok(Outcome::Content(
                    "Recovered the exact signed operation.".into(),
                ));
            }
            Task::Refresh | Task::Page(_) => unreachable!(),
            _ => {
                ensure!(
                    self.store.load::<Delivery>(&pending)?.is_none(),
                    "recover pending event first"
                );
                let source = state
                    .sources
                    .iter()
                    .find(|s| s.author == actor.id() && !s.gap)
                    .context("refresh own source")?;
                let kind = match task {
                    Task::Withdraw(pin) => Kind::Withdraw(pin),
                    Task::Correct(pin) => {
                        let Kind::Post {
                            work,
                            revision,
                            reply,
                        } = selected(pin)?.event.header.kind
                        else {
                            anyhow::bail!("cannot correct")
                        };
                        ensure!(!entries.iter().any(|entry|entry.pin.author==actor.id() &&
                            matches!(entry.event.header.kind,Kind::Post{work:id,revision:n,..} if id==work && n>revision)), "use the latest correction");
                        Kind::Post {
                            work,
                            revision: revision.checked_add(1).context("overflow")?,
                            reply,
                        }
                    }
                    Task::Reply(pin) => Kind::Post {
                        work: Id::new()?,
                        revision: 1,
                        reply: Some(pin),
                    },
                    Task::Post | Task::Photo => Kind::Post {
                        work: Id::new()?,
                        revision: 1,
                        reply: None,
                    },
                    _ => unreachable!(),
                };
                let provider = self.provider(channel, &actor)?;
                let header = Header {
                    channel,
                    author: actor.id(),
                    operation: Id::new()?,
                    sequence: source.entries().len() as u64 + 1,
                    terms: terms.reference()?,
                    key: terms.body.key,
                    kind,
                    attachment: None,
                };
                let (text, bytes) = match draft {
                    Some(Draft { text, photo }) => {
                        ensure!(
                            photo.is_some() == matches!(task, Task::Photo),
                            "wrong attachment"
                        );
                        (text, photo.map(Photo::approved_bytes).transpose()?)
                    }
                    None if matches!(task, Task::Withdraw(_)) => (String::new(), None),
                    None => anyhow::bail!("missing private draft"),
                };
                let pending_event = Event::seal(&actor, header, &key, &text, bytes.as_deref())?;
                let mut delivery = Delivery {
                    pending: pending_event,
                    provider,
                    accepted: None,
                    announced: false,
                };
                {
                    let _guard = self.store.lock()?;
                    ensure!(
                        self.store.load::<Delivery>(&pending)?.is_none(),
                        "concurrent send"
                    );
                    self.store.save(&pending, &delivery)?;
                }
                self.deliver(&pending, &actor, &mut delivery)?;
                page.channel.actions.clear();
                return Ok(if matches!(task, Task::Withdraw(_)) {
                    Outcome::Content("Withdrawal accepted.".into())
                } else {
                    Outcome::Completed(None)
                });
            }
        };
        save(&state)?;
        Ok(Outcome::Content(message.into()))
    }

    fn page(
        &self,
        page: &mut Page,
        actor: &impl Signer,
        state: &State,
        terms: Signed<Definition>,
        key: [u8; 32],
        task: Task,
    ) -> Result<Outcome> {
        let entries = channels::merge(&terms, &state.sources, true)?;
        let channel = terms.body.channel;
        let mut rows = vec![Row(
            format!(
                "{} · {} events · {} source gaps",
                terms.body.title,
                entries.len(),
                state.sources.iter().filter(|s| s.gap).count()
            ),
            None,
        )];
        rows.push(Row(
            if state.followed {
                "Stop private follow"
            } else {
                "Follow privately"
            }
            .into(),
            Some(Task::Follow(!state.followed)),
        ));
        if let Some(row) = self.queued(state, &terms, actor)? {
            rows.push(row);
        } else if state
            .sources
            .iter()
            .any(|s| s.author == actor.id() && !s.gap)
        {
            rows.push(Row("Send privately".into(), Some(Task::Post)));
            if self.photo_available {
                rows.push(Row("Send with selected photo".into(), Some(Task::Photo)));
            }
        }
        let end = match task {
            Task::Page(end) => end.min(entries.len()),
            _ => entries.len(),
        };
        let start = end.saturating_sub(2);
        if start > 0 {
            rows.push(Row("Earlier messages".into(), Some(Task::Page(start))))
        }
        if end < entries.len() {
            rows.push(Row("Later messages".into(), Some(Task::Page(end + 2))))
        }
        for entry in &entries[start..end] {
            let pin = entry.pin;
            let h = entry.event.header;
            let source = state
                .sources
                .iter()
                .find(|s| s.author == pin.author)
                .context("missing source")?;
            let mut label = format!(
                "{} · {}{}",
                pin.author,
                h.sequence,
                if source.read >= h.sequence {
                    " · read"
                } else {
                    " · unread"
                }
            );
            if state.pins.contains(&pin) {
                label.push_str(" · pinned")
            }
            if let Some(status) =
                unavailable(entry.visibility, state.hidden.contains(&pin), source.gap)
            {
                rows.push(Row(format!("{label} · {status}"), None));
                continue;
            }
            let Kind::Post {
                revision, reply, ..
            } = h.kind
            else {
                rows.push(Row(format!("{label} · withdrawal"), None));
                continue;
            };
            if revision > 1 {
                label.push_str(&format!(" · correction {revision}"))
            }
            if let Some(target) = reply {
                label.push_str(&format!(
                    " · reply to {}{}",
                    target.digest,
                    if entry.missing_parent {
                        " (missing)"
                    } else {
                        ""
                    }
                ))
            }
            rows.push(Row(label, None));
            let key = if h.key == terms.body.key {
                key
            } else {
                let Ok((_, old)) = open(&self.network, actor, channel, Some(h.key)) else {
                    rows.push(Row("Key unavailable for this issue".into(), None));
                    continue;
                };
                old
            };
            let text = entry.event.open(&key)?;
            page.channel.visible_messages.push(text.len());
            rows.push(Row(text, None));
            for (label, task) in [
                ("Reply", Task::Reply(pin)),
                ("Pin original", Task::Pin(pin)),
                ("Mark read", Task::Mark(pin)),
                ("Hide locally", Task::Hide(pin)),
            ] {
                rows.push(Row(label.into(), Some(task)))
            }
            if h.attachment.is_some() {
                rows.push(Row("Save attachment".into(), Some(Task::File(pin))))
            }
            if pin.author == actor.id() {
                rows.push(Row("Correct privately".into(), Some(Task::Correct(pin))));
                rows.push(Row("Withdraw post".into(), Some(Task::Withdraw(pin))));
            }
        }
        let session = &mut page.channel;
        session.generation = session
            .generation
            .checked_add(1)
            .context("too many refreshes")?;
        session.actions.clear();
        session.terms = Some(terms);
        let guest = page.guest.as_mut().context("missing application")?;
        let mut out = Vec::new();
        for Row(label, task) in rows {
            let schema = task.map(Task::schema).unwrap_or(LABEL);
            let revision = Revision {
                owner: page.context,
                id: session.actions.len() as u64,
                version: session.generation,
                schema: schema.into(),
            };
            if let Some(task) = task {
                session.actions.push(task);
            }
            let target = guest.bind(schema.into(), revision);
            out.push(Entry { target, label });
        }
        Ok(Outcome::Entries(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_preserves_a_verified_withdrawal_without_inferring_one() -> Result<()> {
        let withdrawn = Visibility::Withdrawn(Pin {
            author: Id::new()?,
            operation: Id::new()?,
            digest: Address::of(b"withdrawal"),
        });
        assert_eq!(unavailable(withdrawn, false, false), Some("withdrawn"));
        assert_eq!(
            unavailable(withdrawn, false, true),
            Some("withdrawn · source unavailable")
        );
        assert_eq!(
            unavailable(Visibility::Visible, false, true),
            Some("source unavailable")
        );
        assert_eq!(unavailable(Visibility::Visible, false, false), None);
        Ok(())
    }
}
