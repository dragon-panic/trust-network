// Compiled in a disposable copy of the Caller target. Keep the probe out of
// the application catalogue and let the scenario's publisher sign its bytes.
include!("../../../guest-kit/bindings.rs");
sandbox!(Probe, "../../guest-kit/wit-host");

struct Probe;

impl Guest for Probe {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut controls = vec![
            Control::Button((1, "Request inventory".into())),
            Control::Button((2, "Request private view".into())),
        ];
        let mut next = Vec::new();
        let mut proposal = None;
        match input {
            Event::Open(_) => (),
            Event::Activate(1) => {
                proposal = Some(Effect::Manage(ApplicationRequest::Show(
                    ApplicationView::Installed,
                )));
            }
            Event::Activate(2) => {
                next.push(2);
                proposal = Some(Effect::Invoke(Intent {
                    action: Verb::View,
                    scope: Access::Reference,
                    input: None,
                    schema: "tn/desktop/running/1".into(),
                }));
            }
            Event::Activate(100) => {
                proposal = Some(Effect::Manage(ApplicationRequest::Inspect(Item {
                    token: u64::from_le_bytes(state.try_into().map_err(|_| "no selection")?),
                    schema: "tn/application-release/1".into(),
                })));
            }
            Event::Reply(Outcome::Completed(None)) if state == [2] => {
                controls.push(Control::Status("Acknowledgement only.".into()));
            }
            Event::Reply(Outcome::Refused(_)) => {
                controls.push(Control::Status("Access denied.".into()));
            }
            Event::Reply(Outcome::Entries(rows)) if state.is_empty() && rows.len() == 1 => {
                let row = rows.into_iter().next().unwrap();
                next.extend(row.target.token.to_le_bytes());
                controls.push(Control::Button((100, row.label)));
            }
            Event::Reply(Outcome::Completed(None) | Outcome::Content(_)) if state.is_empty() => (),
            _ => return Err("unexpected reply or activation".into()),
        }
        Ok(Frame {
            state: next,
            controls,
            proposal,
            messages: vec![],
            bindings: vec![],
        })
    }
}
