//! A chooser issues one channel reference. The selected application gets
//! fresh operation tokens after each confirmed refresh, never a network key.
mod photo;
mod session;
use super::{
    Desktop, Input, Outcome, Page, Revision, policy,
    sandbox::{Entry, Intent, Item},
};
use crate::storage::Space;
use anyhow::{Context, Result, ensure};
use app_runtime::admission::Operation;
pub(super) use photo::Photo;
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};
use trust_network::{
    Address, Authority, Id, Signed, Signer,
    activity::{Operation as Step, Rule, Trace},
    agent::Persona,
    channel::{Channel, Definition, Pin},
};

pub(super) const CHANNEL: &str = "tn/channel/1";
const LABEL: &str = "tn/channel-label/1";
const DRAFT: &str = "tn/channel-draft/1";
const VIEW: &str = "tn/channel-view/1";
const WRITE: &str = "tn/channel-write/1";
const FILE: &str = "tn/channel-file/1";

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Selection {
    channel: Channel,
    authors: Vec<Id>,
}

impl Selection {
    fn revision(&self, owner: super::Context) -> Result<Revision> {
        let digest = self.channel.address()?;
        let bytes = digest.as_bytes();
        Ok(Revision {
            owner,
            schema: CHANNEL.into(),
            id: u64::from_le_bytes(bytes[..8].try_into()?),
            version: u64::from_le_bytes(bytes[8..16].try_into()?),
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Task {
    Refresh,
    Page(usize),
    Pin(Pin),
    Hide(Pin),
    File(Pin),
    Mark(Pin),
    Follow(bool),
    Post,
    Photo,
    Reply(Pin),
    Correct(Pin),
    Withdraw(Pin),
    Retry(Pin, trust_network::Credential),
    Retire(Pin),
}

impl Task {
    fn schema(self) -> &'static str {
        match self {
            Self::File(_) => FILE,
            Self::Post | Self::Photo | Self::Reply(_) | Self::Correct(_) => DRAFT,
            Self::Withdraw(_) | Self::Retry(..) | Self::Retire(_) => WRITE,
            _ => VIEW,
        }
    }
    fn operation(self) -> (Operation, Step) {
        match self.schema() {
            FILE => (Operation::SaveChannelFile, Step::SaveChannelFile),
            DRAFT | WRITE => (Operation::PostChannel, Step::PostChannel),
            _ => (Operation::ViewChannel, Step::ViewChannel),
        }
    }
}

#[derive(Default)]
pub(super) struct Session {
    actions: Vec<Task>,
    visible_messages: Vec<usize>,
    generation: u64,
    terms: Option<Signed<Definition>>,
}

pub(super) struct Prompt {
    instance: u64,
    generation: u64,
    release: policy::Pin,
    identity: trust_network::Credential,
    selection: Option<(Selection, Task)>,
    draft: Option<Draft>,
}

impl Prompt {
    pub(super) fn playground_permission(&self) -> Option<&'static str> {
        match self.selection.as_ref().map(|(_, task)| task) {
            None => Some("List channels"),
            Some(Task::Refresh | Task::Page(_)) => Some("Read channel"),
            Some(Task::Post | Task::Photo | Task::Reply(_) | Task::Correct(_)) => {
                Some("Post to channel")
            }
            Some(Task::Mark(_) | Task::Pin(_) | Task::Hide(_) | Task::Follow(_)) => {
                Some("Update channel view")
            }
            Some(Task::File(_)) => Some("Save attachment"),
            Some(Task::Withdraw(_) | Task::Retry(..) | Task::Retire(_)) => None,
        }
    }
}

struct Draft {
    text: String,
    photo: Option<Photo>,
}

struct Access {
    network: Authority,
    signer: Arc<Persona>,
    store: Space,
    path: PathBuf,
    export: Option<PathBuf>,
    photo_available: bool,
    offline: bool,
}

impl Access {
    fn selections(&self) -> Result<Vec<Selection>> {
        let entries: Vec<Selection> = serde_json::from_slice(&std::fs::read(&self.path)?)?;
        ensure!(entries.len() <= 48, "too many channels");
        for (i, r) in entries.iter().enumerate() {
            ensure!(
                r.channel.network == self.network.issuer
                    && entries[..i].iter().all(|e| e.channel != r.channel)
                    && !r.authors.is_empty()
                    && r.authors.len() <= 128
                    && r.authors
                        .iter()
                        .enumerate()
                        .all(|(j, id)| !r.authors[..j].contains(id)),
                "invalid private source list"
            );
        }
        Ok(entries)
    }

    fn selected(&self, page: &Page) -> Result<Selection> {
        let original = page
            .invocation
            .as_ref()
            .and_then(|v| v.original.as_ref())
            .context("missing selection")?;
        for r in self.selections()? {
            if r.revision(page.context)? == *original {
                return Ok(r);
            }
        }
        anyhow::bail!("stale private selection")
    }
}

impl Desktop {
    fn channel_access(&self) -> Result<Access> {
        let guest = self.page.guest.as_ref().context("missing application")?;
        ensure!(
            guest.live() && guest.waiting() && self.page.context == self.context,
            "inactive"
        );
        let work = self.library.work.as_ref().context("select a network")?;
        let files = work.files.as_ref().context("select a persona")?;
        let network = files.network.clone();
        let signer = files.signer.clone().context("no signer")?;
        let store = work
            .store
            .scope(network.issuer, signer.id(), "desktop/private-channels-v1")?;
        let path = work
            .home
            .join("channels")
            .join(network.issuer.storage_key().to_string())
            .join(format!("{}.json", signer.id()));
        Ok(Access {
            network,
            signer,
            store,
            path,
            export: self.export.clone(),
            photo_available: self.channel_attachment.is_some()
                && guest.permits(Operation::PostChannel),
            offline: files.options.offline,
        })
    }

    pub(super) fn channel_intent(&mut self, intent: Intent, manual: bool) {
        if intent.schema == CHANNEL && intent.action == "View" && intent.scope == "Reference" {
            return self.invoke(intent, manual);
        }
        let result = match (intent.action.as_str(), intent.scope.as_str(), intent.input) {
            ("Pick", "Reference", None) if intent.schema == CHANNEL => self.ask_channel(None, None),
            ("View", "Read", Some(item))
                if item.schema == intent.schema
                    && [CHANNEL, VIEW, FILE, WRITE].contains(&item.schema.as_str()) =>
            {
                self.ask_channel(Some(item), None)
            }
            _ => Err(anyhow::anyhow!("invalid proposal")),
        };
        if result.is_err() {
            self.refuse("Denied")
        }
    }

    pub(super) fn channel_write(&mut self, previous: Item, value: String) {
        if value.trim().is_empty()
            || value.len() > 4096
            || self.ask_channel(Some(previous), Some(value)).is_err()
        {
            self.refuse("Denied")
        }
    }

    fn ask_channel(&mut self, item: Option<Item>, text: Option<String>) -> Result<()> {
        let access = self.channel_access()?;
        let guest = self.page.guest.as_ref().context("no guest")?;
        let mut photo = None;
        let mut rows = vec![
            guest.pin.label(),
            format!(
                "Network {} key {}",
                access.network.issuer.id,
                Address::of(&access.network.issuer.key)
            ),
            format!("Persona {}", access.signer.id()),
        ];
        let selection = if let Some(item) = item {
            let handle = guest.resolve(&item).context("stale channel token")?;
            let selected = access.selected(&self.page)?;
            let task = if item.schema == CHANNEL {
                ensure!(*handle == selected.revision(self.context)?, "wrong channel");
                Task::Refresh
            } else {
                let session = &self.page.channel;
                ensure!(
                    handle.owner == self.context && handle.version == session.generation,
                    "stale action"
                );
                let task = *session
                    .actions
                    .get(usize::try_from(handle.id)?)
                    .context("unknown action")?;
                ensure!(task.schema() == item.schema, "wrong channel action");
                task
            };
            ensure!(
                guest.permits(task.operation().0) && text.is_some() == (task.schema() == DRAFT),
                "missing permission"
            );
            rows.push(format!("Private channel {}", selected.channel.id));
            rows.push(format!(
                "{} known sources. Check current workshop access.",
                selected.authors.len()
            ));
            if let Some(terms) = &self.page.channel.terms {
                rows.push(format!(
                    "{} · terms revision {}",
                    terms.body.title, terms.body.revision
                ));
            }
            match task {
                Task::Refresh | Task::Page(_) => rows.push(
                    "Show private messages to this application? No attachment downloads.".into(),
                ),
                Task::File(pin) => {
                    rows.push(format!(
                        "Save verified attachment from {} by {}?",
                        pin.digest, pin.author
                    ));
                    rows.push(match &access.export {
                        Some(path) => format!("Write a plaintext copy to {}", path.display()),
                        None => "Keep a private copy in the encrypted profile".into(),
                    });
                }
                Task::Mark(pin) => {
                    rows.push(format!("Mark this source read through {}?", pin.digest))
                }
                Task::Pin(pin) => rows.push(format!("Pin exact event {}?", pin.digest)),
                Task::Hide(pin) => rows.push(format!(
                    "Hide {} in your own views? Workshop policy stays unchanged.",
                    pin.digest
                )),
                Task::Follow(on) => rows.push(
                    if on {
                        "Follow in this profile? Refresh manually."
                    } else {
                        "Stop following here? Your membership stays unchanged."
                    }
                    .into(),
                ),
                _ => {
                    let d = &self
                        .page
                        .channel
                        .terms
                        .as_ref()
                        .context("refresh before posting")?
                        .body;
                    ensure!(d.channel == selected.channel, "wrong audience");
                    rows.push(format!(
                        "Readers by ID {}. Direct groups {}.",
                        d.readers.identities.len(),
                        d.readers.groups.len()
                    ));
                    for id in &d.readers.identities {
                        rows.push(format!("Reader {id}"));
                    }
                    for g in &d.readers.groups {
                        rows.push(format!("Members of {} at {}", g.id, g.provider.id));
                    }
                    rows.push("The workshop holds the key. Readers can retain copies.".into());
                    rows.push(match task {
                        Task::Post => "Send a new private post?".into(),
                        Task::Photo => {
                            photo = Some(self.channel_attachment.take().context("photo selection expired")?);
                            "Send this private post with the selected original photo?".into()
                        }
                        Task::Reply(p) => format!("Reply to {} by {}?", p.digest, p.author),
                        Task::Correct(p) => format!("Correct your post {}?", p.digest),
                        Task::Withdraw(p) => format!("Withdraw your post {}?", p.digest),
                        Task::Retry(p,destination) => format!("Retry signed operation {} at {} key {}?", p.digest,destination.id,Address::of(&destination.key)),
                        Task::Retire(p) => format!("Retire signed operation {}? The source sequence, signing key or terms changed. Keep its encrypted copy here and review a fresh draft separately.",p.digest),
                        _ => unreachable!(),
                    });
                    if let Some(selected) = &photo {
                        selected.describe(&mut rows);
                    }
                    if let Some(value) = &text {
                        rows.push(format!("Proposed text {value:?}"));
                    }
                }
            }
            Some((selected, task))
        } else {
            ensure!(
                guest.permits(Operation::ListChannels),
                "missing listing permission"
            );
            rows.push("Show local private channel identifiers to this application?".into());
            None
        };
        self.review_channel(
            Prompt {
                instance: self.page.instance,
                generation: guest.generation(),
                release: guest.pin.clone(),
                identity: access.signer.credential(),
                selection,
                draft: text.map(|text| Draft { text, photo }),
            },
            rows,
        );
        Ok(())
    }

    pub(super) fn decide_channel(&mut self, prompt: Prompt, yes: bool) {
        let (permission, step) = prompt
            .selection
            .as_ref()
            .map(|(_, task)| task.operation())
            .unwrap_or((Operation::ListChannels, Step::ListChannels));
        let allowed = yes
            && self.page.instance == prompt.instance
            && self.page.guest.as_ref().is_some_and(|guest| {
                guest.pin == prompt.release
                    && guest.generation() == prompt.generation
                    && guest.permits(permission)
            });
        let trace = self.library.decision(
            self.page.instance,
            &prompt.release,
            step,
            permission,
            Rule::Confirmation,
            allowed,
        );
        if !allowed {
            return self.refuse("Cancelled");
        }
        let recipient = super::observe::guest(&prompt.release);
        self.page.channel.visible_messages.clear();
        let result = self.watch_activity("Channel request", |desk| {
            desk.finish_channel(prompt, &trace)
        });
        let lengths = std::mem::take(&mut self.page.channel.visible_messages);
        let mut delivered = false;
        match result {
            Ok(outcome) => {
                self.send_checked(false, Input::Reply(outcome), || {
                    delivered = true;
                    for bytes in lengths {
                        trace.delivered_text(recipient, bytes);
                    }
                });
            }
            Err(_) => self.refuse("Failed"),
        }
        self.library.result(&trace, Some(permission), delivered);
    }

    fn finish_channel(&mut self, prompt: Prompt, trace: &Trace) -> Result<Outcome> {
        let mut access = self.channel_access()?;
        ensure!(
            access.signer.credential() == prompt.identity,
            "changed persona"
        );
        access.signer.check()?;
        access.network = access.network.observed(trace);
        let Some((selection, task)) = prompt.selection else {
            let guest = self.page.guest.as_mut().context("no guest")?;
            let mut rows = vec![];
            for selected in access.selections()? {
                let target = guest.bind(CHANNEL.into(), selected.revision(self.context)?);
                rows.push(Entry {
                    target,
                    label: format!("channel {}", selected.channel.id),
                });
            }
            return Ok(Outcome::Entries(rows));
        };
        ensure!(
            !access.offline && access.selected(&self.page)? == selection,
            "refresh the channel"
        );
        let result = access.run(&selection, task, prompt.draft, &mut self.page, trace)?;
        access.signer.check()?;
        Ok(result)
    }
}
