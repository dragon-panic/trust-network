//! One user decision can cover several exact locations. Each disclosure
//! still requires a current, matching assignment at the directory.
use super::*;
use app_runtime::publications::WriteWork;
use trust_network::{
    resolution::{Assignment, Lookup},
    resources::Collection,
};

pub(super) enum Next {
    Post(WriteWork),
    Setup(String, Box<composer::Terms>),
    Personal(Box<feed::Post>, Box<feed::List>, Box<composer::Terms>),
    Release(Box<streams::Inspected>),
    Settings,
}

struct Location {
    collection: Collection,
    assignment: Assignment,
    digest: Address,
}

impl Location {
    fn works(&self) -> bool {
        self.collection == Collection::named(self.collection.subject, sdk::work::COLLECTION)
    }
}

pub(in crate::desktop) struct Discovery {
    locations: Vec<Location>,
    next: Next,
}

impl Discovery {
    pub(super) fn spanish(&self) -> Vec<String> {
        let scope = match self.locations.as_slice() {
            [one] if one.works() => {
                "Cualquier persona podrá localizar el servidor de tus publicaciones y otras obras."
            }
            [_] => "Cualquier persona podrá localizar el servidor de esta publicación.",
            _ => "Cualquier persona podrá localizar los servidores de tu canal y tus obras.",
        };
        let mut rows = vec![
            "¿Hacer públicas las ubicaciones de tus publicaciones?".into(),
            scope.into(),
            "El contenido sin publicar seguirá siendo privado.".into(),
            "Las ubicaciones seguirán siendo públicas aunque te detengas aquí.".into(),
            "Publicar el contenido requiere otra autorización.".into(),
        ];
        for location in &self.locations {
            let a = &location.assignment;
            let name = if location.works() {
                "Publicaciones y otras obras"
            } else {
                "Canal o publicación"
            };
            rows.extend([
                format!("{name} · colección {} r{}", a.collection, a.revision),
                format!(
                    "Proveedor {} clave {}",
                    a.locator.ids.id,
                    Address::of(&a.locator.ids.key)
                ),
                format!("Contacto \"{}\"", a.locator.access_point.escape_default()),
            ]);
        }
        rows
    }

    pub(super) fn show(&self, rows: &mut Vec<String>) {
        let scope = match self.locations.as_slice() {
            [one] if one.works() => "Anyone can find the server for your posts and works.",
            [_] => "Anyone can find the server for this publication.",
            _ => "Anyone can find the servers for your feed and works.",
        };
        rows.splice(
            0..0,
            [
                "Make your publications discoverable?".into(),
                scope.into(),
                "Unpublished content stays private.".into(),
                "Locations stay public even if you stop here.".into(),
                "Publishing the content takes separate approval.".into(),
            ],
        );
        for location in &self.locations {
            let a = &location.assignment;
            let name = if location.works() {
                "Posts and other works"
            } else {
                "Feed or publication"
            };
            rows.extend([
                format!("{name} · collection {} r{}", a.collection, a.revision),
                format!(
                    "Provider {} key {}",
                    a.locator.ids.id,
                    Address::of(&a.locator.ids.key)
                ),
                format!("Contact {:?}", a.locator.access_point),
            ]);
        }
    }
}

impl Access<'_> {
    pub(super) fn discover(&self, collections: &[Collection], next: Next) -> Result<Reply> {
        let mut locations = Vec::new();
        for &collection in collections {
            ensure!(collection.subject == self.subject(), "wrong owner");
            let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
            match self.client.network.public_recognition(lookup) {
                Ok(answer) => {
                    ensure!(
                        answer.body.assignment.is_some(),
                        "missing public assignment"
                    );
                    continue;
                }
                // Private locations refuse public lookup. Only offer a
                // disclosure after an authenticated owner lookup succeeds.
                Err(e) if e.is::<trust_network::Refusal>() => (),
                Err(e) => return Err(e),
            }
            let (assignment, digest) = self.client.placement(collection)?;
            locations.push(Location {
                collection,
                assignment,
                digest,
            });
        }
        if locations.is_empty() {
            return self.after_discovery(next);
        }
        Ok(Reply::Confirm(Request::Discovery(Box::new(Discovery {
            locations,
            next,
        }))))
    }

    pub(super) fn make_discoverable(&self, plan: Discovery) -> Result<Reply> {
        for location in plan.locations {
            let guest = self.page.guest.as_ref().context("worker lost")?;
            ensure!(guest.live() && guest.waiting(), "worker lost");
            if self
                .client
                .disclose(location.collection, location.digest)
                .is_err()
            {
                return Ok(Reply::DiscoveryFailed);
            }
        }
        self.after_discovery(plan.next)
    }

    fn after_discovery(&self, next: Next) -> Result<Reply> {
        match next {
            Next::Post(work) => self.write_work(work),
            Next::Setup(destination, terms) => self.finish_setup(&destination, &terms),
            Next::Personal(post, list, terms) => self.save_personal(*post, *list, &terms),
            Next::Release(inspection) => self.finish_inspection(*inspection),
            Next::Settings => Ok(Reply::Text("Server location is public.".into())),
        }
    }
}
