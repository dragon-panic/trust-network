//! Each page uses the same projection whether focused or shown beside Home.
//! A review supersedes both pages entirely.
use super::{Control, Desktop, Overlay, PublicPost};
use crate::desktop::{Home, Page, PageKind, theme::Theme};
use serde::Serialize;
use std::borrow::Cow;

pub(super) const EDIT_BYTES: usize = 4000;

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Form,
    List,
    Review,
}

#[derive(Serialize)]
pub(super) struct Surface<'a> {
    pub mode: &'static str,
    pub context: String,
    pub notice: &'a str,
    pub theme: &'a Theme,
    pub preview: bool,
    pub navigating: bool,
    pub instance: u64,
    pub title: &'a str,
    pub kind: Kind,
    pub focus: usize,
    pub rows: Cow<'a, [String]>,
    pub controls: Cow<'a, [Control]>,
    pub max_edit_bytes: usize,
    pub direction: &'static str,
    pub language: &'a str,
    pub host_language: &'static str,
    pub requested_language: &'a str,
    pub translation_source: Option<String>,
    pub allow_label: &'static str,
    pub deny_label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_action: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_draft: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_description: Option<String>,
}

impl Desktop {
    pub(super) fn visible_page(&self) -> &Page {
        if self.navigating {
            self.nav.as_ref().unwrap_or(&self.page)
        } else {
            &self.page
        }
    }

    pub(super) fn surface(&self) -> Surface<'_> {
        self.page_surface(self.visible_page(), self.navigating, self.overlay.as_ref())
    }

    pub(super) fn companion_page(&self) -> Option<&Page> {
        let nav = self.nav.as_ref()?;
        if (self.overlay.is_some() && !(self.graphical && self.playground && !self.prompt()))
            || self.file_request.is_some()
            || self.networks.focus.is_some()
            || self.imported.is_some()
            || self.page.kind == PageKind::Host
            || self.page.context != self.context
            || nav.context != self.context
            || (matches!(self.home, Home::None | Home::Failed) && self.collapsed)
            || [nav, &self.page]
                .iter()
                .any(|p| p.guest.as_ref().is_some_and(|g| g.waiting()))
        {
            return None;
        }
        Some(if self.navigating { &self.page } else { nav })
    }

    pub(super) fn companion(&self) -> Option<Surface<'_>> {
        let view = self.page_surface(self.companion_page()?, !self.navigating, None);
        view.fits().then_some(view)
    }

    fn page_surface<'a>(
        &'a self,
        page: &'a Page,
        navigating: bool,
        overlay: Option<&'a Overlay>,
    ) -> Surface<'a> {
        let (place, subject) = self.labels();
        let mode = match self.library.work.as_ref() {
            None => "Simulation",
            Some(work) => match &work.files {
                Some(files) if files.options.offline => "Offline",
                Some(_) => "Network",
                None => "Private",
            },
        };
        let mut view = Surface {
            mode,
            context: format!("{place} / {subject}"),
            notice: if self.languages.damaged {
                "Damaged language preferences. Use catalog reset."
            } else if self.themes.invalid() {
                "Invalid stored theme. Using defaults."
            } else {
                self.notice
            },
            theme: self.themes.active(),
            preview: self.themes.previewing(),
            navigating,
            instance: page.instance,
            title: &page.release,
            kind: Kind::List,
            focus: page.focus,
            rows: Cow::Borrowed(&[]),
            controls: Cow::Borrowed(&[]),
            max_edit_bytes: EDIT_BYTES,
            direction: "ltr",
            language: "en",
            requested_language: self.languages.requested(),
            translation_source: None,
            host_language: "en",
            allow_label: "Allow",
            deny_label: "Cancel",
            release_digest: None,
            public_action: None,
            public_draft: None,
            public_description: None,
        };
        match overlay {
            Some(Overlay::Dialog(d)) => {
                if d.approval() {
                    view.kind = Kind::Review;
                    view.host_language = d.language;
                    view.language = d.language;
                    if d.paused() {
                        view.allow_label = "Continue once";
                        view.deny_label = "Refuse";
                    } else if d.language == "es" {
                        view.allow_label = "Permitir";
                        view.deny_label = "Denegar";
                    }
                }
                view.title = &d.title;
                view.rows = Cow::Borrowed(&d.rows);
                view.focus = d.focus;
            }
            Some(Overlay::Overview { instance }) => {
                view.kind = Kind::Review;
                view.title = "Host approval";
                view.instance = *instance;
                view.focus = 0;
                view.rows = Cow::Owned(
                    if let Some(nav) = &self.nav
                        && nav.instance == *instance
                    {
                        vec![
                            format!("{} / {subject} / {place}", nav.release),
                            "Read library overview once?".into(),
                        ]
                    } else if let Some(item) = self.page.rows.get(self.page.focus)
                        && self.page.instance == *instance
                    {
                        vec![
                            format!("Viewer / {subject} / {place}"),
                            format!("Read {item} once?"),
                        ]
                    } else {
                        Vec::new()
                    },
                );
            }
            Some(Overlay::Menu(menu, focus)) => {
                view.title = menu.title();
                view.focus = *focus;
                view.rows = Cow::Owned(menu.rows(self));
            }
            None if self.in_system() && !navigating && self.can_inspect() => {
                // Keep the editor alive behind the workspace. It contributes
                // neither a draft nor an actionable binding to this frame.
                view.title = "System Manager";
                view.focus = 0;
            }
            None if page.suspended => {
                view.focus = 0;
                view.rows = Cow::Owned(vec!["Suspended · open Running apps to resume".into()]);
            }
            None => {
                if let Some(local) = &self.imported {
                    view.mode = "Local";
                    view.context = "No service access".into();
                    view.kind = Kind::Form;
                    view.controls = Cow::Borrowed(local.form.controls());
                } else if let Some(guest) = &page.guest {
                    view.kind = Kind::Form;
                    view.release_digest = Some(guest.pin.release_digest().to_string());
                    let rendered = self.languages.render(guest);
                    view.language = rendered.language;
                    view.direction = match rendered.language.split('-').next() {
                        Some("ar" | "he" | "fa" | "ur") => "rtl",
                        _ => "ltr",
                    };
                    view.translation_source = rendered.source;
                    view.controls = rendered.controls;
                    if self.playground && navigating && page.rows.len() < view.controls.len() {
                        view.controls.to_mut().truncate(page.rows.len());
                    }
                    view.host_language = rendered.host_language;
                    if !navigating && let Some(post) = PublicPost::find(guest.bindings()) {
                        view.public_action = Some(post.action);
                        view.public_draft = Some(post.draft);
                        view.public_description = Some(rendered.description.unwrap_or_else(|| {
                            format!(
                                "{}. Anyone can read and keep these posts.",
                                post.label().expect("validated public destination")
                            )
                        }));
                    }
                } else {
                    view.rows = Cow::Borrowed(&page.rows);
                }
            }
        }
        if view.kind == Kind::Review && view.language == "en" && self.languages.requested() != "en"
        {
            view.title = "Host approval · English";
        }
        view
    }
}

impl Surface<'_> {
    // A view which cannot be delivered intact must never accept an approval.
    // Guest frames also pass the tighter per-field and aggregate runtime limits.
    pub fn fits(&self) -> bool {
        (self.kind != Kind::Review || !self.rows.is_empty())
            && self.rows.len() <= 4096
            && self.rows.iter().map(String::len).sum::<usize>() <= 256 * 1024
            && self.title.len() <= 4096
            && self.context.len() <= 4096
    }
}
