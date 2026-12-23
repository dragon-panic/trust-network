//! Keep the immutable source in the host. The guest can propose a rectangle,
//! then ask to keep that exact recipe or flatten it into a separate file.
use super::{Desktop, Input, Outcome};
use crate::storage::{Space, atomic};
use anyhow::{Context, Result, ensure};
use app_runtime::selections::{Dimensions, ImageRequest as Request, Rectangle};
use tn_app::{kit::preview, studio::Photo};
use trust_network::{Address, Signer};

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum InputFile {
    Original(Photo),
    Project {
        original: Photo,
        recipe: Option<Rectangle>,
    },
}

pub(super) struct Selection {
    photo: Photo,
    source: Address,
    prior: Option<Rectangle>,
    reviewed: Option<Rectangle>,
}

impl Desktop {
    fn image_space(&self) -> Result<Space> {
        let work = self
            .library
            .work
            .as_ref()
            .context("private profile required")?;
        let domain = "desktop/recipes-v1";
        match &work.files {
            None => work.store.local_scope(domain),
            Some(files) => {
                let signer = files.signer.as_ref().context("visitor")?;
                signer.check()?;
                work.store.scope(files.network.issuer, signer.id(), domain)
            }
        }
    }

    fn image_prompt(&self, request: &Request) -> Result<Vec<String>> {
        let guest = self.page.guest.as_ref().context("inactive")?;
        ensure!(
            guest.live() && guest.waiting() && self.page.context == self.context,
            "inactive"
        );
        let mut rows = vec![guest.pin.label()];
        if matches!(request, Request::Select) {
            rows.push(format!(
                "Open {:?} and share its dimensions and prior crop with this instance?",
                self.import.as_ref().context("select an input")?
            ));
            return Ok(rows);
        }
        let selected = self.page.image.as_ref().context("select an image")?;
        let crop = match request {
            Request::Preview(rect) => *rect,
            _ => selected.reviewed.context("preview first")?,
        };
        let photo = &selected.photo;
        let original = preview(&photo.pixels, photo.width.into(), photo.height.into(), crop)?;
        rows.push(format!("Source {}", selected.source));
        rows.push(format!("Rectangle {}", serde_json::to_string(&crop)?));
        rows.extend(original.lines().map(str::to_owned));
        rows.push(match request {
            Request::Select => unreachable!(),
            Request::Preview(_) => format!("Accept this {} x {} preview?", crop.width, crop.height),
            Request::SaveRecipe => "Save this recipe privately for the selected original?".into(),
            Request::ExportRendition => format!(
                "Write only the cropped pixels to new file {:?} without metadata?",
                self.export.as_ref().context("choose output")?
            ),
        });
        Ok(rows)
    }

    pub(super) fn ask_image(&mut self, request: Request) {
        if matches!(request, Request::Preview(_))
            && let Some(image) = self.page.image.as_mut()
        {
            image.reviewed = None;
        }
        match self.image_prompt(&request) {
            Ok(rows) => self.review_image(request, rows),
            Err(_) => self.refuse("Unavailable"),
        }
    }

    pub(super) fn accept_image(&mut self, request: Request) {
        let mut perform = || -> Result<Outcome> {
            self.image_prompt(&request)?;
            let space = self.image_space()?;
            let _lock = space.lock()?;
            if matches!(request, Request::Select) {
                let bytes = crate::release::read(self.import.as_ref().context("missing input")?)?;
                let (photo, initial) = match serde_json::from_slice(&bytes)? {
                    InputFile::Original(photo) => (photo, None),
                    InputFile::Project { original, recipe } => (original, recipe),
                };
                photo.check()?;
                let source = Address::of(&bytes);
                let prior: Option<Rectangle> = space.load(&source.to_string())?;
                let (width, height) = (photo.width.into(), photo.height.into());
                if let Some(crop) = prior.or(initial) {
                    crop.check(width, height)?;
                }
                self.page.image = Some(Box::new(Selection {
                    photo,
                    source,
                    prior,
                    reviewed: None,
                }));
                return Ok(Outcome::Image(Dimensions {
                    width,
                    height,
                    prior: prior.or(initial),
                }));
            }
            let selection = self.page.image.as_mut().context("select an image")?;
            if let Request::Preview(crop) = request {
                selection.reviewed = Some(crop);
                return Ok(Outcome::Completed(None));
            }
            let crop = selection.reviewed.context("preview first")?;
            let bytes = crate::release::read(self.import.as_ref().context("missing input")?)?;
            ensure!(Address::of(&bytes) == selection.source, "original changed");
            self.page
                .guest
                .as_ref()
                .context("inactive")?
                .live()
                .then_some(())
                .context("worker lost")?;
            if matches!(request, Request::SaveRecipe) {
                let key = selection.source.to_string();
                ensure!(space.load(&key)? == selection.prior, "competing edit");
                space.save(&key, &crop)?;
                selection.prior = Some(crop);
                Ok(Outcome::Content("Recipe saved".into()))
            } else {
                let file = self.export.as_ref().context("choose output")?;
                let rendition = selection.photo.rendition(crop)?;
                atomic(
                    &std::path::absolute(file)?,
                    &serde_json::to_vec(&rendition)?,
                    false,
                )?;
                Ok(Outcome::Content("Rendition exported".into()))
            }
        };
        match perform() {
            Ok(reply) => {
                self.send(false, Input::Reply(reply));
            }
            Err(_) => self.refuse("Failed"),
        }
    }
}
