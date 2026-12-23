wit_bindgen::generate!({path:"../wit-host",world:"sandbox"});
use exports::tn::host_trial::application::*;

struct Sessions;
impl Guest for Sessions {
    fn step(mut state: Vec<u8>, event: Event) -> Result<Frame, String> {
        let mut status = String::new();
        let proposal = match event {
            Event::Open(_) => {
                state.clear();
                None
            }
            Event::Activate(1) => Some(Effect::Invoke(Intent {
                action: Verb::Pick,
                schema: "video/webm".into(),
                scope: Access::Read,
                input: None,
            })),
            Event::Activate(2) => Some(Effect::Present(Item {
                schema: "video/webm".into(),
                token: u64::from_le_bytes(state.as_slice().try_into().map_err(|_| "choose film")?),
            })),
            Event::Activate(3) => Some(Effect::StartJob),
            Event::Reply(Outcome::Completed(Some(item))) if item.schema == "video/webm" => {
                state = item.token.to_le_bytes().to_vec();
                None
            }
            Event::Reply(Outcome::Completed(None)) => {
                status = "Accepted".into();
                None
            }
            Event::Reply(Outcome::Refused(reason)) => {
                status = format!("{reason:?}");
                None
            }
            _ => return Err("event".into()),
        };
        let mut controls = vec![Control::Button((1, "Choose film".into()))];
        if !state.is_empty() {
            controls.push(Control::Button((2, "Play".into())));
        }
        controls.push(Control::Button((3, "Start test job".into())));
        controls.push(Control::Label(status));
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            controls,
            proposal,
            state,
        })
    }
}
export!(Sessions);
