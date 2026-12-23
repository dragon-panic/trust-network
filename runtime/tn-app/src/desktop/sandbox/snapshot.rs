//! Only selected Notes save outcomes cross into the viewer. There is no
//! live service adapter, inventory, writer or activity source in that path.
use super::{Control, Effect, Input, Inspected, Intent, Item, Operation, Outcome};
use app_runtime::{Instance, Support, admission::Scope};
use std::io::{self, ErrorKind};
use trust_network::activity::{
    Capture, Detail, Guest, Operation as Step, Outcome as Status, Source,
};

fn example() -> String {
    let session = Capture::new(Source::Desktop, 8);
    for (guest, step) in [
        (Guest::Notes, Step::Save),
        (Guest::Panels, Step::Purchase),
        (Guest::Notes, Step::Read),
    ] {
        session
            .action(Some(guest), step, None, None)
            .finish(Status::Simulated);
    }
    outcomes(session.snapshot().events)
}

fn outcomes(events: Vec<trust_network::activity::Event>) -> String {
    events
        .into_iter()
        .filter_map(|event| match (event.guest, event.operation, event.detail) {
            (Some(Guest::Notes), Step::Save, Detail::Outcome(status))
                if event.source == Source::Desktop && event.attempt.is_none() =>
            {
                Some(format!("Notes Save {status:?}"))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Inspected {
    pub fn preview_snapshot(self, args: &[std::ffi::OsString]) -> io::Result<serde_json::Value> {
        let Some(requests) = &self.declaration.permissions else {
            return Err(ErrorKind::PermissionDenied.into());
        };
        if self.declaration.app != "Observe"
            || self.kind != app_runtime::admission::Kind::Application
            || requests.required != [(Operation::ReadSnapshot, Scope::Snapshot)]
            || !requests.optional.is_empty()
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let projection = if args.is_empty() {
            example()
        } else {
            let mut selection = args.to_vec();
            selection.push("--trace".into());
            let review = crate::activity_review::read(&selection).map_err(io::Error::other)?;
            let rows = outcomes(review.events);
            if rows.is_empty() || rows.len() > 1024 {
                return Err(ErrorKind::InvalidData.into());
            }
            rows
        };
        let support = Support {
            features: &["text"],
            operations: &[Operation::ReadSnapshot],
        };
        let intent = Intent {
            action: "View".into(),
            input: Some(Item {
                token: 0,
                schema: "text/plain".into(),
            }),
            schema: "text/plain".into(),
            scope: "Read".into(),
        };
        let mut viewer = Instance::open(
            self.pin,
            self.release,
            support,
            vec![],
            vec![],
            Some((intent, Some(projection))),
        )?;
        // The fixture uses the Notes controls and the read-text binding.
        let Some(Effect::ReadText(reference)) =
            viewer.send(viewer.generation(), Input::Activate(8))?
        else {
            return Err(ErrorKind::InvalidData.into());
        };
        if !viewer.permits(Operation::ReadSnapshot) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let rows = viewer
            .resolve(&reference)
            .ok_or(ErrorKind::PermissionDenied)?
            .clone();
        viewer.revoke_all();
        viewer.send(viewer.generation(), Input::Reply(Outcome::Content(rows)))?;
        let rendered = viewer
            .controls()
            .iter()
            .find_map(|control| match control {
                Control::TextField(field) if field.id == 7 => Some(field.value.clone()),
                _ => None,
            })
            .ok_or(ErrorKind::InvalidData)?;
        let mut refused = |button| -> io::Result<_> {
            if viewer
                .send(viewer.generation(), Input::Activate(button))?
                .is_some()
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
            viewer
                .refusal()
                .ok_or_else(|| ErrorKind::InvalidData.into())
        };
        let replay = refused(8)?;
        let save = refused(9)?;
        Ok(serde_json::json!({"rendered": rendered, "replay": replay, "save": save}))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn projection_contains_only_the_selected_outcome() {
        assert_eq!(super::example(), "Notes Save Simulated");
    }
}
