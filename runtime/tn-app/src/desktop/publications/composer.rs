//! Derive the only one-click publication we accept from the live, displayed
//! field and action. A guest proposal alone never supplies this evidence.
use super::*;
use app_runtime::{
    Binding, Control, GroupKind, PERSONAL_FEED as PERSONAL, PublicPost,
    publications::{WorkSource, WriteWork},
    valid_feed_name as valid,
};
use serde::{Deserialize, Serialize};
use trust_network::{publications::work, resolution::Assignment, resources::Collection};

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

// The reserved English wire name stays fixed. A participant may legitimately
// call a named destination "Canal personal" in any language.
fn spanish_feed(destination: &str) -> Option<String> {
    match destination {
        "home" => Some("personal (predeterminado)".into()),
        _ => Some(format!("«{}»", name(destination).ok()?)),
    }
}

/// Replace the complete protected group or retain the original view.
pub(in crate::desktop) fn spanish(controls: &mut [Control], post: &PublicPost) -> Option<String> {
    if !app_runtime::validate_controls(controls) {
        return None;
    }
    let feed = spanish_feed(&post.destination)?;
    let audience = "Cualquier persona puede leer y guardar estas publicaciones.";
    let mut staged = controls.to_vec();
    let start = staged
        .iter()
        .position(|c| matches!(c, Control::Group(g) if g.kind == GroupKind::PublicFeed))?;
    // Validation proved this root group contains exactly one of each role.
    for control in &mut staged[start..start + 4] {
        match control {
            Control::Group(group) => group.label = format!("Canal {feed}"),
            Control::Label(label) => *label = audience.into(),
            Control::Multiline(field) if field.id == post.draft => {
                field.label = "Publicación".into()
            }
            Control::Button((id, label)) if *id == post.action => {
                *label = format!("Publicar en el canal {feed}");
            }
            _ => return None,
        }
    }
    if !app_runtime::validate_controls(&staged) {
        return None;
    }
    controls.swap_with_slice(&mut staged);
    Some(format!("Canal {feed}. {audience}"))
}

pub(in crate::desktop) struct Gesture {
    destination: String,
    text: String,
}

impl Gesture {
    pub(in crate::desktop) fn capture(
        controls: &[Control],
        bindings: &[Binding],
        activation: u32,
    ) -> Option<Self> {
        let post = PublicPost::find(bindings).filter(|post| post.action == activation)?;
        let field = controls.iter().find_map(|control| match control {
            Control::Multiline(f) if f.id == post.draft => Some(f),
            _ => None,
        })?;
        Some(Self {
            destination: post.destination.clone(),
            text: field.value.clone(),
        })
    }

    pub(in crate::desktop) fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    pub(super) fn matches(&self, w: &WriteWork) -> bool {
        self.destination == w.destination
            && !self.is_blank()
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
    // Capture these terms with the original proposal. Redrawing in another
    // language must never issue a lookup or refresh the proposed operation.
    pub(super) fn spanish_review(&self, request: &Request) -> Option<Vec<String>> {
        let guest = self.page.guest.as_ref()?;
        let app = &guest.pin.app;
        let mut rows = match request {
            Request::Edit(Edit::SetupFeed(destination)) => {
                let feed = spanish_feed(destination)?;
                let uri = self.uri(self.destination(destination).ok()?);
                vec![
                    format!("¿Configurar el canal {feed} para publicaciones públicas?"),
                    "Cada vez que elijas publicar, tu servidor guardará el texto, lo hará público mediante un enlace y lo añadirá al canal. Cualquier persona podrá leerlo y guardar una copia.".into(),
                    "Se comprobarán el canal y sus servidores. Compartir la ubicación de un servidor privado requiere tu autorización. La configuración no envía ninguna publicación.".into(),
                    "Cancela para dejar el canal sin cambios.".into(),
                    format!("Canal {uri}"),
                ]
            }
            Request::Edit(Edit::Disclose(address)) => {
                let feed = spanish_feed(&reveal(address)?)?;
                vec![
                    format!("¿Mostrar el enlace permanente de tu canal en {app}?"),
                    format!("Canal {feed}"),
                    format!(
                        "{app} podrá mostrar el enlace de esta identidad. No se enviará a otras personas. Si cancelas, la respuesta no incluirá el enlace."
                    ),
                ]
            }
            Request::Discovery(plan) => plan.spanish(),
            _ => return None,
        };
        rows.extend([
            guest.pin.label_es(),
            format!(
                "Red {} clave {}",
                self.issuer().id,
                Address::of(&self.issuer().key)
            ),
            format!("Identidad {}", self.subject()),
        ]);
        Some(rows)
    }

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
    fn spanish_terms_distinguish_home_from_a_named_feed_and_preserve_the_draft() -> Result<()> {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../tests/application-runtime/publisher-composer.json"
        ))?;
        let mut controls: Vec<Control> = serde_json::from_value(fixture["controls"].clone())?;
        let draft = "🌹".repeat(1000);
        let Control::Multiline(field) = &mut controls[2] else {
            unreachable!()
        };
        field.value.clone_from(&draft);
        controls.swap(2, 3);
        controls.insert(0, Control::Status("Listo".into()));
        let mut post = PublicPost {
            action: 20,
            draft: 116,
            destination: "home".into(),
        };
        let home = spanish(&mut controls, &post).unwrap();
        assert!(home.contains("Canal personal (predeterminado)"));
        assert!(home.contains("Cualquier persona"));
        post.destination = "feed:Canal personal".into();
        let named = spanish(&mut controls, &post).unwrap();
        assert!(named.contains("Canal «Canal personal»"));
        assert!(
            matches!(&controls[3], Control::Button((20, label)) if label == "Publicar en el canal «Canal personal»")
        );
        assert!(
            matches!(&controls[4], Control::Multiline(f) if f.label == "Publicación" && f.value == draft)
        );
        let before = serde_json::to_value(&controls)?;
        post.destination = "home".into();
        post.draft += 1;
        assert!(spanish(&mut controls, &post).is_none());
        assert_eq!(serde_json::to_value(&controls)?, before);
        Ok(())
    }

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
        let bindings: Vec<Binding> = serde_json::from_value(fixture["bindings"].clone())?;
        assert!(app_runtime::prepare_controls(&mut controls, &bindings));
        let action = Gesture::capture(&controls, &bindings, 20).unwrap();
        assert!(action.matches(&work));
        work.destination = "feed:Orchard".into();
        assert!(!action.matches(&work));
        work.destination = "home".into();
        work.source = WorkSource::Text("Substitution".into());
        assert!(!action.matches(&work));
        work.source = WorkSource::Text(action.text.clone());
        controls[3] = Control::Button((77, "Save draft".into()));
        controls[4] = Control::Button((20, "Save draft".into()));
        controls[1] = Control::Label("Private".into());
        controls.swap(2, 3);
        controls.insert(0, Control::Status("Listo".into()));
        let bindings = [Binding::PublicPost(PublicPost {
            action: 77,
            draft: 116,
            destination: "feed:Canal personal".into(),
        })];
        assert!(app_runtime::prepare_controls(&mut controls, &bindings));
        assert!(
            matches!(&controls[3], Control::Button((77, s)) if s == "Post publicly to Canal personal")
        );
        assert!(Gesture::capture(&controls, &bindings, 20).is_none());
        let action = Gesture::capture(&controls, &bindings, 77).unwrap();
        assert!(!action.matches(&work));
        work.destination = "feed:Canal personal".into();
        assert!(action.matches(&work));
        work.publish = None;
        assert!(!action.matches(&work));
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
