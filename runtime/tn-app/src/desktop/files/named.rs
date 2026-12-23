//! A public citation can identify a protected list. Only the participant's
//! separate link and current item grant can supply its contents.
use super::*;
use trust_network::community::Issue;
use trust_network::resources::{Link, address::ResourceAddress};

pub(in crate::desktop) struct Named {
    pub pin: Exact,
    pub issue: Option<Box<Issue>>,
    pub title: String,
    pub through: u64,
    pub members: Vec<Member>,
}

pub(in crate::desktop) struct Member {
    pub name: String,
    pub author: Signed<trust_network::resources::Record>,
    pub size: u64,
    pub mime: &'static str,
}

impl Settings {
    fn read_named(&self, target: &Link) -> Result<(Exact, Description)> {
        ensure!(
            !self.options.offline && self.options.guest.is_none(),
            "online persona required"
        );
        let path = self
            .options
            .private_link
            .as_ref()
            .context("choose a private link")?;
        let signer = self.signer.as_deref().context("no persona")?;
        signer.check()?;
        let ticket = actions::ticket(path)?;
        let address: ResourceAddress = ticket.address.parse()?;
        ensure!(
            ticket.bearer()?.is_none()
                && address.link.item() == target.item()
                && target.schema() == library::SHARE,
            "choose the matching named link"
        );
        let (pin, doc) = ticket.read(&self.network, signer)?;
        ensure!(target.matches(&pin), "changed share");
        Ok((pin, doc))
    }

    pub(in crate::desktop) fn named(&self, target: &Link, issue: Option<Issue>) -> Result<Named> {
        let (pin, doc) = self.program(target, issue.as_ref())?;
        let members = doc
            .members
            .into_iter()
            .map(|entry| Member {
                name: entry.name,
                author: entry.stream.author.clone(),
                size: entry.stream.length(),
                mime: entry.stream.mime(),
            })
            .collect();
        Ok(Named {
            issue: issue.map(Box::new),
            pin,
            members,
            title: doc.title,
            through: doc.through,
        })
    }

    fn program(&self, target: &Link, issue: Option<&Issue>) -> Result<(Exact, Description)> {
        let Some(issue) = issue else {
            return self.read_named(target);
        };
        ensure!(
            !self.options.offline
                && self.options.community == Some(issue.policy.club.desk.id)
                && target.matches(&issue.pin),
            "wrong club or issue"
        );
        let signer = self.signer.as_deref().context("no persona")?;
        signer.check()?;
        shares::read_community(&self.network, signer, issue)
    }

    pub(in crate::desktop) fn fetch_named(&self, list: &Named, index: usize) -> Result<Vec<u8>> {
        let (_, doc) = self.program(&Link::Revision(list.pin.clone()), list.issue.as_deref())?;
        let entry = doc.members.get(index).context("missing member")?;
        let selected = list.members.get(index).context("invalid selection")?;
        ensure!(
            entry.name == selected.name && entry.stream.author == selected.author,
            "changed member"
        );
        let signer = self.signer.as_deref().context("no persona")?;
        signer.check()?;
        let installation = Installation::open(&self.home.join("app-host"))?;
        let cache = installation.cache(self.options.quota.unwrap_or(512 << 20))?;
        let sealed =
            entry
                .stream
                .retrieve(&self.network, signer, &self.options.suppliers, &cache)?;
        let bytes = entry.stream.open(&sealed)?;
        signer.check()?;
        Ok(bytes)
    }
}
