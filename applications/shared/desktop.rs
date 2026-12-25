//! Request a trusted view. No address, reference or panel contents cross the boundary.
use super::*;

pub type Panel = (u32, &'static str, &'static str);

pub fn buttons(panels: &[Panel]) -> impl Iterator<Item = Control> {
    panels
        .iter()
        .map(|&(id, label, _)| Control::Button((id, label.into())))
}

pub fn open(panels: &[Panel], button: u32) -> Result<Effect, String> {
    let (_, _, schema) = panels
        .iter()
        .find(|(id, _, _)| *id == button)
        .ok_or("unknown panel")?;
    Ok(Effect::Invoke(Intent {
        action: Verb::View,
        input: None,
        schema: (*schema).into(),
        scope: Access::Reference,
    }))
}

pub fn reply(result: Outcome) -> Result<String, String> {
    match result {
        Outcome::Completed(None) => Ok(String::new()),
        Outcome::Refused(Refusal::Denied) => Ok("Access denied.".into()),
        Outcome::Refused(Refusal::Cancelled) => Ok("Cancelled.".into()),
        Outcome::Refused(_) => Ok("This view is unavailable.".into()),
        _ => Err("unexpected panel reply".into()),
    }
}
