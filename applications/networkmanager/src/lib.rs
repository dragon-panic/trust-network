include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

#[path = "../../shared/desktop.rs"]
mod desktop;

struct App;

const PANELS: &[desktop::Panel] = &[
    (1, "Connection", "tn/desktop/connection/1"),
    (2, "Providers and storage", "tn/desktop/providers/1"),
    (3, "Application traffic", "tn/desktop/activity/1"),
    (4, "Compute and costs", "tn/desktop/compute/1"),
    (6, "Switch network", "tn/desktop/networks/1"),
];

impl Guest for App {
    fn step(_: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut controls = vec![Control::Heading("Network Manager".into())];
        controls.extend(desktop::buttons(PANELS));
        let proposal = match input {
            Event::Open(_) => None,
            Event::Activate(id) => Some(desktop::open(PANELS, id)?),
            Event::Reply(result) => {
                let status = desktop::reply(result)?;
                if !status.is_empty() {
                    controls.push(Control::Status(status));
                }
                None
            }
            _ => return Err("unexpected event".into()),
        };
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state: Vec::new(),
            controls,
            proposal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_only_requests_its_trusted_view() {
        let start = Event::Open(Start {
            available: vec![Feature::Applications],
            request: None,
            shortcuts: vec![],
        });
        let frame = App::step(vec![42], start).unwrap();
        assert!(frame.state.is_empty() && frame.proposal.is_none());
        assert_eq!(frame.controls.len(), PANELS.len() + 1);
        for (index, &(id, label, expected)) in PANELS.iter().enumerate() {
            assert!(
                matches!(&frame.controls[index + 1], Control::Button((button, text)) if *button == id && text == label)
            );
            let view = App::step(vec![], Event::Activate(id)).unwrap();
            assert!(matches!(view.proposal, Some(Effect::Invoke(Intent {
                action: Verb::View, scope: Access::Reference, input: None, schema,
            })) if schema == expected));
        }
        assert!(App::step(vec![], Event::Activate(5)).is_err());
        assert!(App::step(vec![], Event::Activate(7)).is_err());
    }

    #[test]
    fn a_reply_never_starts_another_action_or_retains_private_data() {
        for result in [Outcome::Completed(None), Outcome::Refused(Refusal::Denied)] {
            let frame = App::step(vec![], Event::Reply(result)).unwrap();
            assert!(frame.proposal.is_none() && frame.state.is_empty());
        }
        assert!(App::step(vec![], Event::Reply(Outcome::Content("private".into()))).is_err());
    }
}
