//! Derive the only one-click publication we accept from the live, displayed
//! field and action. A guest proposal alone never supplies this evidence.
use super::*;
use app_runtime::{
    Control, GroupKind,
    publications::{WorkSource, WriteWork},
};
use serde::{Deserialize, Serialize};
use trust_network::{publications::work, resolution::Assignment, resources::Collection};

pub(super) const PERSONAL: &str = "Personal feed";

fn valid(name: &str) -> bool {
    name.len() <= 40
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name.trim() == name
        && !name.eq_ignore_ascii_case(PERSONAL)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" .-_".contains(&b))
}

pub(super) fn name(destination: &str) -> Result<&str> {
    if destination == "home" {
        return Ok(PERSONAL);
    }
    destination
        .strip_prefix("feed:")
        .filter(|s| valid(s))
        .context("invalid feed name")
}

pub(super) fn reveal(key: &str) -> Option<String> {
    if key == "home-link" {
        Some("home".into())
    } else {
        key.strip_prefix("feed-link:")
            .filter(|s| valid(s))
            .map(|s| format!("feed:{s}"))
    }
}

pub(in crate::desktop) struct Gesture {
    destination: String,
    text: String,
}

impl Gesture {
    pub(in crate::desktop) fn shown(controls: &[Control]) -> bool {
        matches!(controls.first(), Some(Control::Group(g)) if g.kind == GroupKind::PublicFeed)
    }

    pub(in crate::desktop) fn capture(controls: &[Control]) -> Option<Self> {
        let [
            Control::Group(group),
            Control::Label(audience),
            Control::Multiline(field),
            Control::Button((20, caption)),
            ..,
        ] = controls
        else {
            return None;
        };
        let label = &group.label;
        if group.kind != GroupKind::PublicFeed
            || group.count != 3
            || field.id != 116
            || field.label != "Post"
            || audience != "Anyone can read and keep these posts."
            || *caption != format!("Post publicly to {label}")
        {
            return None;
        }
        let destination = if label == PERSONAL {
            "home".to_owned()
        } else if valid(label) {
            format!("feed:{label}")
        } else {
            return None;
        };
        Some(Self {
            destination,
            text: field.value.clone(),
        })
    }

    pub(super) fn matches(&self, w: &WriteWork) -> bool {
        self.destination == w.destination
            && !self.text.trim().is_empty()
            && matches!(&w.source, WorkSource::Text(text) if self.text == *text)
            && w.entry_id.is_empty()
            && w.name == "post"
            && w.expected == 0
            && w.publish == Some(0)
    }
}

// The setup is private to this network credential, persona, signed release
// and stable publication. It contains no standing authority to send text.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Terms {
    pub feed: Assignment,
    pub works: Assignment,
    pub revision: u64,
    pub sequence: u64,
    pub document: Address,
}

impl Access<'_> {
    pub(super) fn destination(&self, destination: &str) -> Result<Link> {
        let label = name(destination)?;
        if destination == "home" {
            return Ok(self.home());
        }
        Ok(Link::Address {
            item: self
                .home()
                .item()
                .collection
                .item(Address::of(format!("tn/feed/1:{label}").as_bytes())),
            schema: sdk::SCHEMA.into(),
        })
    }

    pub(super) fn settings_key(&self, destination: &str) -> Result<String> {
        let release = self
            .page
            .guest
            .as_ref()
            .context("publisher")?
            .pin
            .release_digest();
        Ok(format!(
            "feeds/{release}/{}",
            self.destination(destination)?.item().key
        ))
    }

    pub(super) fn preview_setup(&self, destination: &str, rows: &mut Vec<String>) -> Result<()> {
        let label = name(destination)?;
        rows.splice(0..0, [
            format!("Set up {label} for public posts?"),
            "Each time you choose Post publicly, your server saves the text and publishes it by link, then adds it to this feed. Anyone can read and keep a copy.".into(),
            "Check the feed and its servers now. Sharing a private server location needs your approval. No post is sent during setup.".into(),
            "Cancel to leave the feed unchanged.".into(),
            format!("Feed {}", self.uri(self.destination(destination)?)),
        ]);
        Ok(())
    }

    pub(super) fn setup(&self, destination: String) -> Result<Reply> {
        let list = match self.feed(&destination)? {
            feed::Home::Protected(message) => return Ok(Reply::Text(message.into())),
            feed::Home::Feed(list) => list,
        };
        let works = Collection::named(self.subject(), work::COLLECTION);
        let terms = list.terms(self.client.placement(works)?.0)?;
        self.discover(
            &[list.item.collection, works],
            discovery::Next::Setup(destination, Box::new(terms)),
        )
    }

    pub(super) fn finish_setup(&self, destination: &str, terms: &Terms) -> Result<Reply> {
        self.check_locations(terms)?;
        self.space.save(&self.settings_key(destination)?, terms)?;
        Ok(Reply::Configured)
    }

    pub(super) fn check_locations(&self, terms: &Terms) -> Result<()> {
        for assignment in [&terms.feed, &terms.works] {
            let lookup = trust_network::resolution::Lookup::new(
                self.subject(),
                Some(assignment.collection),
            )?;
            let answer = self.client.network.public_recognition(lookup)?;
            ensure!(
                answer.body.assignment.as_ref() == Some(assignment),
                "public assignment changed"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_public_action_only_covers_the_displayed_feed_and_draft() -> Result<()> {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../tests/application-runtime/publisher-composer.json"
        ))?;
        let mut controls: Vec<Control> = serde_json::from_value(fixture["controls"].clone())?;
        let mut work: WriteWork =
            serde_json::from_value(fixture["proposal"]["Editions"]["Work"].clone())?;
        let WorkSource::Text(ref text) = work.source else {
            unreachable!()
        };
        if let Control::Multiline(field) = &mut controls[2] {
            field.value = text.clone();
        }
        let action = Gesture::capture(&controls).unwrap();
        assert!(action.matches(&work));
        work.destination = "feed:Orchard".into();
        assert!(!action.matches(&work));
        work.destination = "home".into();
        work.source = WorkSource::Text("Substitution".into());
        assert!(!action.matches(&work));
        controls[3] = Control::Button((20, "Save draft".into()));
        assert!(Gesture::capture(&controls).is_none());
        for invalid in [
            "feed:",
            "feed:Personal Feed",
            "feed: foo",
            "feed:A\nB",
            "home-link",
            "feed:A/4",
        ] {
            assert!(name(invalid).is_err());
        }
        Ok(())
    }
}
