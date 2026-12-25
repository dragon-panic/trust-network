//! Local test display for signed forms. Keep the displayed snapshot with its
//! private ticket. Nothing from this adapter is dispatched as a host command.
use super::{Desktop, Event, Response, surface::Kind};
use app_runtime::a2ui::{Form, Submission};
use serde_json::Value;
use std::io;

pub(in crate::desktop) struct Displayed {
    form: Form,
    description: Option<String>,
    generation: u64,
}

pub(in crate::desktop) struct Activation {
    shown: Displayed,
    submission: Submission,
}

impl Displayed {
    pub(super) fn attach(desk: &Desktop, view: &mut Value) -> io::Result<Option<Self>> {
        let surface = desk.surface();
        if !desk.exchange || surface.kind != Kind::Form || !surface.fits() {
            return Ok(None);
        }
        let Some(guest) = &desk.visible_page().guest else {
            return Ok(None);
        };
        if guest.waiting() || !guest.live() {
            return Ok(None);
        }
        let id = format!("view{}", surface.instance);
        let form =
            Form::from_guest(&id, &surface.controls, guest.bindings()).map_err(io::Error::other)?;
        view["a2ui"] = serde_json::from_slice(&form.export().map_err(io::Error::other)?)?;
        Ok(Some(Self {
            form,
            description: surface.public_description,
            generation: guest.generation(),
        }))
    }

    pub(super) fn submit(self, action: &str) -> Option<Event> {
        let submission = self.form.submission(action.as_bytes()).ok()?;
        Some(Event::Exchange(Box::new(Activation {
            shown: self,
            submission,
        })))
    }
}

impl Activation {
    // Interaction already checked the session, context, generation and ticket.
    // A change may replace *any* other control, including a same-numbered
    // button with a new destination. Stop the moment the next frame diverges.
    pub(super) fn dispatch(self, desk: &mut Desktop) -> Response {
        let mut expected = self.shown.form;
        let instance = desk.visible_page().instance;
        let context = desk.context;
        let mut generation = self.shown.generation;
        for (field, value) in self.submission.changes {
            if expected.edit(field, value.clone()).is_err()
                || !desk.guest_event(&Event::Change(field, value))
                || desk.poll()
                || desk.context != context
                || desk.visible_page().instance != instance
                || desk.overlay.is_some()
            {
                return Response::Refresh;
            }
            let Some(guest) = &desk.visible_page().guest else {
                return Response::Refresh;
            };
            generation += 1;
            let now = desk.surface();
            if !guest.live()
                || guest.waiting()
                || guest.generation() != generation
                || now.controls.as_ref() != expected.controls()
                || guest.bindings() != expected.bindings()
                || now.public_description != self.shown.description
            {
                return Response::Refresh;
            }
        }
        desk.guest_event(&Event::FrameButton(
            instance,
            generation,
            self.submission.button,
        ));
        Response::Continue
    }
}
