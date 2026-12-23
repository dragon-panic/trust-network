//! A post is one participant action with two independently recoverable
//! releases. Stop when the selected feed differs from the agreed terms.
use super::composer::Terms;
use super::*;
use app_runtime::publications::{WorkSource, WriteWork};
use serde::{Deserialize, Serialize};
use trust_network::{
    public::Release,
    publications::{Draft, Entry, Form, Reference, work},
    resolution::Assignment,
    resources::{Collection, MAX_PAGE, Query},
};

pub(super) enum Home {
    Feed(Box<List>),
    Protected(&'static str),
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct List {
    pub(super) item: Item,
    doc: Document,
    revision: u64,
    sequence: u64,
    assignment: Assignment,
}

#[derive(Serialize, Deserialize)]
enum Stage {
    Save,
    Changed(Box<Terms>),
    Publish(Box<decisions::Change>, List),
    Add(Exact, List),
    Release(Exact, Box<decisions::Change>, Box<Terms>),
}

#[derive(Serialize, Deserialize)]
pub(in crate::desktop) struct Post {
    key: String,
    id: String,
    text: String,
    destination: String,
    works: Option<Assignment>,
    stage: Stage,
}

impl Post {
    pub(super) fn direct(&self, a: &Access<'_>) -> Result<bool> {
        Ok(match &self.stage {
            Stage::Save => true,
            // A verified reply already resolved this exact release. Continue
            // with the original list check, never request a second release.
            Stage::Publish(change, _) | Stage::Release(_, change, _) => a.released(change)?,
            Stage::Changed(_) | Stage::Add(..) => false,
        })
    }

    pub(super) fn operation(&self) -> Operation {
        match self.stage {
            Stage::Save | Stage::Changed(_) => Operation::SaveWork,
            Stage::Add(..) => Operation::SaveEdition,
            _ => Operation::Release,
        }
    }

    pub(super) fn cancelled(&self) -> &'static str {
        match self.stage {
            Stage::Save | Stage::Changed(_) => "Cancelled. Your draft is still here.",
            Stage::Publish(..) => "Post saved. Check last submission before retrying.",
            _ => "Post public by link. Choose Post publicly to finish adding it.",
        }
    }

    fn slot(&self) -> works::Slot {
        works::Slot {
            entry_id: self.id.clone(),
            name: "post".into(),
        }
    }

    fn draft(&self, a: &Access<'_>) -> Result<Draft> {
        let item = work::item(a.destination(&self.destination)?.item(), &self.id, "post")?;
        work::prepare(item, 0, work::POST, self.text.as_bytes().to_vec())
    }

    pub(super) fn show(&self, a: &Access<'_>, rows: &mut Vec<String>) -> Result<()> {
        ensure!(!a.offline, "offline");
        // Ignore a stale approval after another window advances this draft.
        if let Some(saved) = a.space.load::<Post>(&self.key)? {
            ensure!(
                serde_json::to_vec(&saved)? == serde_json::to_vec(self)?,
                "post changed"
            );
        } else {
            ensure!(matches!(self.stage, Stage::Save), "post already completed");
        }
        rows.insert(
            0,
            format!("Public feed · {}", composer::name(&self.destination)?),
        );
        let title = match &self.stage {
            Stage::Save => "Post publicly",
            Stage::Changed(terms) => {
                rows.push(format!(
                    "Post publicly to {}?",
                    composer::name(&self.destination)?
                ));
                rows.push(self.text.clone());
                rows.push(
                    "Anyone can read and keep this post. Cancel to keep the draft here.".into(),
                );
                rows.push(format!(
                    "Feed {} r{} after sequence {}",
                    a.uri(a.destination(&self.destination)?),
                    terms.revision,
                    terms.sequence
                ));
                for assignment in [&terms.feed, &terms.works] {
                    rows.push(format!(
                        "Server {} key {} assignment r{}",
                        assignment.locator.ids.id,
                        Address::of(&assignment.locator.ids.key),
                        assignment.revision
                    ));
                }
                "The feed or its servers changed"
            }
            Stage::Publish(change, _) => {
                rows.push(self.text.clone());
                rows.push("Anyone with the link can read and keep this post.".into());
                rows.push("Resume this post and add it to the selected feed if the list is unchanged. Cancel to stop here.".into());
                change.show_target(a, rows);
                "Publish this post for everyone?"
            }
            Stage::Add(post, list) => {
                rows.push(self.text.clone());
                rows.push("Everyone can read the updated feed.".into());
                rows.push("The post is already public by link. Cancelling leaves it off your feed. Choose Post publicly again to finish.".into());
                if list.doc.entries.len() > 1 {
                    rows.push(format!(
                        "Keep all {} earlier entries.",
                        list.doc.entries.len() - 1
                    ));
                }
                rows.push(format!("Post {}", a.uri(Link::Revision(post.clone()))));
                rows.push(format!(
                    "Feed {} r{} after public sequence {}",
                    list.doc.title,
                    list.revision + 1,
                    list.sequence
                ));
                rows.push(format!(
                    "Server {} assignment r{}",
                    list.assignment.locator.ids.id, list.assignment.revision
                ));
                rows.push(format!(
                    "Proposed record {}",
                    list.draft(a)?.approval(a.issuer())?
                ));
                "Add this post to your public feed?"
            }
            Stage::Release(_, change, _) => {
                rows.push(self.text.clone());
                change.show_target(a, rows);
                "Finish publishing the saved feed?"
            }
        };
        rows.insert(0, title.into());
        Ok(())
    }

    fn keep(&self, a: &Access<'_>) -> Result<()> {
        a.space.save(&self.key, self)
    }

    fn confirm(mut self, a: &Access<'_>, stage: Stage) -> Result<Reply> {
        self.stage = stage;
        self.keep(a)?;
        Ok(Reply::Confirm(Request::Personal(Box::new(self))))
    }

    fn done(&self, a: &Access<'_>, post: Exact, terms: &Terms) -> Result<Reply> {
        a.space.save(&a.settings_key(&self.destination)?, terms)?;
        a.space.remove(&self.key)?;
        Ok(Reply::Work(a.accepted(
            self.slot(),
            post,
            "Posted to your feed.",
        )))
    }
}

impl List {
    pub(super) fn terms(&self, works: Assignment) -> Result<Terms> {
        Ok(Terms {
            feed: self.assignment.clone(),
            works,
            revision: self.revision,
            sequence: self.sequence,
            document: Address::of(&serde_json::to_vec(&self.doc)?),
        })
    }

    fn draft(&self, a: &Access<'_>) -> Result<Draft> {
        let draft = self.doc.prepare(a.issuer().id, self.item, self.revision)?;
        ensure!(draft.stream.is_none(), "stream needs storage approval");
        Ok(draft)
    }

    fn prepend(&mut self, id: &str, address: String) {
        let number = self.doc.entries.len() + 1;
        self.doc.entries.insert(
            0,
            Entry {
                id: id.to_owned(),
                title: Some(format!("post {number}")),
                summary: None,
                tags: vec![],
                date: None,
                attribution: None,
                references: vec![Reference {
                    name: "post".into(),
                    address,
                    review: None,
                }],
            },
        );
    }
}

pub(super) fn post_title<'a>(entry: &'a sdk::Entry, r: &sdk::Reference) -> Option<&'a str> {
    if r.name == "post"
        && entry.id.starts_with("post-")
        && entry.references.len() == 1
        && let Some(title) = &entry.title
        && title
            .strip_prefix("post ")
            .is_some_and(|n| n.parse::<usize>().is_ok())
    {
        Some(title)
    } else {
        None
    }
}

pub(super) fn label(entry: &sdk::Entry, r: &sdk::Reference) -> String {
    post_title(entry, r)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{} / {}", entry.id, r.name))
}

impl Access<'_> {
    pub(super) fn home(&self) -> Link {
        sdk::home(self.issuer().id, self.subject()).link
    }

    pub(super) fn composer(&self, w: WriteWork, gesture: Gesture) -> Result<Post> {
        ensure!(gesture.matches(&w), "post changed");
        let WorkSource::Text(text) = w.source else {
            anyhow::bail!("text required")
        };
        let key = format!(
            "composer/{}/{}",
            self.settings_key(&w.destination)?,
            Address::of(text.as_bytes())
        );
        match self.space.load::<Post>(&key)? {
            Some(post) => {
                ensure!(
                    post.key == key && post.text == text && post.destination == w.destination,
                    "changed draft"
                );
                Ok(post)
            }
            None => Ok(Post {
                key,
                id: format!("post-{}", Id::new()?),
                text,
                destination: w.destination,
                works: None,
                stage: Stage::Save,
            }),
        }
    }

    // Only a successful listing establishes an empty home. A failed read
    // must never be interpreted as permission to replace an existing feed.
    pub(super) fn feed(&self, destination: &str) -> Result<Home> {
        let home = self.destination(destination)?;
        let item = home.item();
        let c = &self.client;
        let mut route = c.network.open_collection(c.signer, item.collection)?;
        let assignment = route
            .resolution()
            .body
            .assignment
            .clone()
            .context("no provider")?;
        let mut client = route.client();
        let mut after = None;
        loop {
            let page = client.list(Query {
                collection: item.collection,
                schema: Some(sdk::SCHEMA.into()),
                linked_to: None,
                after,
                limit: MAX_PAGE,
            })?;
            if let Some(stored) = page
                .records
                .into_iter()
                .find(|s| s.record.body.item == item)
            {
                let Ok((pin, doc)) = Document::open(
                    self.issuer().id,
                    &home,
                    stored.resolution.body.credential,
                    &stored.record,
                    |_| anyhow::bail!("streamed feed"),
                ) else {
                    return Ok(Home::Protected(
                        "Use Advanced publishing for a larger home publication.",
                    ));
                };
                if destination != "home" && doc.title != composer::name(destination)? {
                    return Ok(Home::Protected(
                        "This address belongs to a different publication.",
                    ));
                }
                let own_posts = reader::references(&doc).all(|(_, r)| {
                    matches!(self.address(&r.address), Ok(Link::Revision(p))
                        if p.schema == work::POST && p.item.collection.subject == self.subject())
                });
                if doc.form != Form::Feed || !own_posts {
                    return Ok(Home::Protected(
                        "Your home lists other content. Use Advanced publishing to edit it.",
                    ));
                }
                // Inline documents have eight indexed links. Never evict
                // older posts to make space, or order storage implicitly.
                if reader::references(&doc).count() >= 8 {
                    return Ok(Home::Protected(
                        "This feed has eight links. Use Advanced publishing and Archive storage for a larger feed.",
                    ));
                }
                let proof = match self.observe(&home, None) {
                    Ok(proof) => proof,
                    Err(error) if error.is::<trust_network::Refusal>() => {
                        return Ok(Home::Protected(
                            "Your home is not public. Check it in Advanced publishing.",
                        ));
                    }
                    Err(error) => return Err(error),
                };
                let current = &proof.observation.body;
                if proof.route.body.assignment.as_ref() != Some(&assignment)
                    || current.release.as_ref().map(|r| &r.pin) != Some(&pin)
                {
                    return Ok(Home::Protected(
                        "Your home has unpublished changes. Check them in Advanced publishing.",
                    ));
                }
                return Ok(Home::Feed(Box::new(List {
                    item,
                    doc,
                    revision: pin.revision,
                    sequence: current.sequence,
                    assignment,
                })));
            }
            after = page.next;
            if after.is_none() || after.is_some_and(|key| key > item.key) {
                break;
            }
        }
        Ok(Home::Feed(Box::new(List {
            item,
            doc: Document {
                title: if destination == "home" {
                    "Posts"
                } else {
                    composer::name(destination)?
                }
                .into(),
                description: String::new(),
                presentation: None,
                form: Form::Feed,
                entries: vec![],
            },
            revision: 0,
            sequence: 0,
            assignment,
        })))
    }

    pub(super) fn personal(&self, mut post: Post) -> Result<Reply> {
        if self.pending() {
            return Ok(Reply::Text(
                "Check last submission before posting again.".into(),
            ));
        }
        let stage = std::mem::replace(&mut post.stage, Stage::Save);
        match stage {
            Stage::Save | Stage::Changed(_) => {
                let settings = self.settings_key(&post.destination)?;
                let agreed = match stage {
                    Stage::Changed(t) => *t,
                    _ => self
                        .space
                        .load::<Terms>(&settings)?
                        .context("set up this feed first")?,
                };
                let list = match self.feed(&post.destination)? {
                    Home::Feed(list) => list,
                    Home::Protected(message) => return Ok(Reply::Text(message.into())),
                };
                let works = Collection::named(self.subject(), work::COLLECTION);
                let current = list.terms(self.client.placement(works)?.0)?;
                if current != agreed {
                    return post.confirm(self, Stage::Changed(Box::new(current)));
                }
                self.discover(
                    &[list.item.collection, works],
                    discovery::Next::Personal(Box::new(post), list, Box::new(current)),
                )
            }
            Stage::Publish(change, list) => {
                let pin = change.release.as_ref().context("no post")?.pin.clone();
                self.finish_release(*change)?;
                post.stage = Stage::Add(pin.clone(), list.clone());
                post.keep(self)?;
                self.add_post(post, pin, list)
            }
            Stage::Add(pin, list) => self.add_post(post, pin, list),
            Stage::Release(pin, change, terms) => {
                self.finish_release(*change)?;
                post.done(self, pin, &terms)
            }
        }
    }

    fn add_post(&self, mut post: Post, pin: Exact, list: List) -> Result<Reply> {
        let draft = list.draft(self)?;
        let approval = draft.approval(self.issuer())?;
        let prior = self
            .space
            .load::<(Address, Exact, Assignment)>("accepted-edition")?;
        let (saved, assignment) =
            if let Some((_, exact, where_)) = prior.filter(|(key, ..)| *key == approval) {
                (exact, where_)
            } else {
                // A different device may have added a post while
                // we were waiting. Keep it and ask about the new list.
                let mut current = match self.feed(&post.destination)? {
                    Home::Feed(list) => list,
                    Home::Protected(message) => {
                        return Ok(Reply::Text(format!("Post public by link. {message}")));
                    }
                };
                current.prepend(&post.id, self.uri(Link::Revision(pin.clone())));
                if current.sequence != list.sequence
                    || current.revision != list.revision
                    || current.assignment != list.assignment
                    || current.doc != list.doc
                {
                    return post.confirm(self, Stage::Add(pin, *current));
                }
                self.submit_at(draft, None, None, Some(&list.assignment))?
            };
        ensure!(list.assignment == assignment, "feed moved");
        let change = self.publication(
            assignment,
            list.sequence,
            Release {
                pin: saved,
                material: None,
            },
        )?;
        let mut next = list.terms(post.works.clone().context("missing works location")?)?;
        next.revision = next.revision.checked_add(1).context("revision limit")?;
        next.sequence = next.sequence.checked_add(1).context("sequence limit")?;
        post.stage = Stage::Release(pin.clone(), Box::new(change.clone()), Box::new(next));
        post.keep(self)?;
        self.decide(change)?;
        let Stage::Release(_, _, ref terms) = post.stage else {
            unreachable!()
        };
        post.done(self, pin, terms)
    }

    pub(super) fn save_personal(
        &self,
        mut post: Post,
        mut list: List,
        terms: &Terms,
    ) -> Result<Reply> {
        self.check_locations(terms)?;
        post.works = Some(terms.works.clone());
        ensure!(!self.pending(), "check pending submission first");
        let draft = post.draft(self)?;
        let prior = self.space.load::<(works::Slot, Exact)>("accepted-work")?;
        // A submission recovered by Check last submission already owns
        // this slot. Never allocate a second one for the same attempt.
        let (pin, assignment) =
            if let Some((_, pin)) = prior.filter(|(_, pin)| pin.item == draft.record.item) {
                let (assignment, _) = self.client.placement(pin.item.collection)?;
                ensure!(assignment == terms.works, "works moved");
                let stored = self
                    .client
                    .network
                    .open_collection(self.client.signer, pin.item.collection)?
                    .client()
                    .inspect(pin.item, Some(work::POST))?;
                pin.verify(&stored.record, stored.resolution.body.credential)?;
                ensure!(stored.record.body == draft.record, "changed post");
                (pin, assignment)
            } else {
                post.keep(self)?;
                self.submit_at(draft, None, Some(post.slot()), Some(&terms.works))?
            };
        list.prepend(&post.id, self.uri(Link::Revision(pin.clone())));
        list.draft(self)?;
        let change = self.publication(
            assignment,
            0,
            Release {
                pin,
                material: None,
            },
        )?;
        post.stage = Stage::Publish(Box::new(change), list);
        post.keep(self)?;
        self.personal(post)
    }
}
