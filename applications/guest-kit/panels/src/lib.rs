//! A private calculation never proposes an order. Only a button can do that.
wit_bindgen::generate!({ path: "../wit-host", world: "sandbox" });
use exports::tn::host_trial::application::*;
#[path = "../../desktop/src/fields.rs"]
mod fields;
use fields::*;

struct Panels;

impl Guest for Panels {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut f = load(&state)?;
        if f.is_empty() {
            f = vec![
                "7".into(),
                "1".into(),
                String::new(),
                String::new(),
                String::new(),
            ];
        }
        if f.len() != 5 {
            return Err("invalid estimate state".into());
        }
        let mut message = String::new();
        let mut proposal = None;
        match input {
            Event::Open(_) => f[4].clear(),
            Event::Change((id @ 100..=102, value)) => {
                if id != 101 {
                    f[3].clear();
                }
                if id == 100 {
                    f[4].clear();
                }
                f[id as usize - 100] = value;
            }
            Event::Activate(id @ 1..=3) => {
                if let Ok(part) = f[0].parse::<u32>() {
                    proposal = Some(match id {
                        1 => Effect::Price(part),
                        2 => Effect::Order(OrderRequest::Stock(part)),
                        _ => Effect::Order(OrderRequest::Reserve(part)),
                    });
                } else {
                    message = "Enter a valid part number".into();
                }
            }
            Event::Activate(4) => proposal = Some(Effect::Order(OrderRequest::Cancel)),
            Event::Activate(5) => proposal = Some(Effect::Order(OrderRequest::Purchase)),
            Event::Activate(6) => proposal = Some(Effect::Order(OrderRequest::Reconcile)),
            Event::Activate(7) => (),
            Event::Reply(Outcome::Price(p)) if f[0].parse() == Ok(p.part) => {
                f[2] = p.unit.to_string();
                f[3] = format!(
                    "Catalog r{} valid {} to {} exclusive. Check date before use. {}",
                    p.revision, p.valid_from, p.valid_until, p.digest
                );
            }
            Event::Reply(Outcome::Stock((part, count))) => {
                if f[0].parse() == Ok(part) {
                    f[4] = count.to_string();
                } else {
                    message = format!("Stock for part {part} was {count}. Current part differs.");
                }
            }
            Event::Reply(Outcome::Refused(r)) => message = format!("{r:?}"),
            Event::Reply(Outcome::Content(s)) => message = s,
            _ => return Err("invalid estimate turn".into()),
        }
        let state = save(&f)?;
        let mut controls = form(&["Part", "Quantity", "Unit credits"], &f);
        match (f[1].parse::<u32>(), f[2].parse::<u64>()) {
            (Ok(n), Ok(unit)) if n > 0 && unit > 0 && unit.checked_mul(u64::from(n)).is_some() => {
                controls.push(Control::Label(format!(
                    "Total {} credits",
                    unit * u64::from(n)
                )));
                if let Ok(count) = f[4].parse::<u32>() {
                    controls.push(Control::Label(format!(
                        "Available {count} sufficient {}",
                        count >= n
                    )));
                }
            }
            _ => controls.push(Control::Label("Enter positive values within range".into())),
        }
        if !f[3].is_empty() {
            controls.push(Control::Label(f[3].clone()));
        }
        controls.extend([
            button(1, "Apply signed price"),
            button(2, "Check stock"),
            button(3, "Reserve one"),
            button(4, "Cancel reservation"),
            button(5, "Purchase reserved unit"),
            button(6, "Check order status"),
        ]);
        if !message.is_empty() {
            controls.push(Control::Label(message));
        }
        controls.push(button(7, "Return to estimate"));
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state,
            controls,
            proposal,
        })
    }
}

export!(Panels);
