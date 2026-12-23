//! Count seed packets in private state. Only Save locally changes a stored count.
wit_bindgen::generate!({ path: "../wit-host", world: "sandbox" });
use exports::tn::host_trial::application::*;
#[path = "../../desktop/src/fields.rs"]
mod fields;
use fields::button;

struct Seeds;

const CROPS: [&str; 4] = ["Basil", "Calendula", "Kale", "Tomato"];

fn packets(value: &str) -> Option<u32> {
    value.trim().parse().ok().filter(|&n| n <= 9999)
}

fn field(id: u32, label: &str, value: &str) -> Control {
    Control::TextField(Field {
        id,
        label: label.into(),
        value: value.into(),
    })
}

impl Guest for Seeds {
    fn step(state: Vec<u8>, event: Event) -> Result<Frame, String> {
        // The first three fields hold the filter, selected row and unsaved text.
        let mut values = if state.is_empty() {
            ["", "", "", "3", "2", "5", "4"].map(String::from).to_vec()
        } else {
            fields::load(&state)?
        };
        let [search, selection, draft, counts @ ..] = values.as_mut_slice() else {
            return Err("Missing inventory".into());
        };
        if counts.len() != CROPS.len() || counts.iter().any(|s| packets(s).is_none()) {
            return Err("Invalid inventory".into());
        }
        let mut status = None;
        if let Event::Open(_) = event {
            search.clear();
            selection.clear();
            draft.clear();
        } else if selection.is_empty() {
            match event {
                Event::Change((100, text)) => *search = text,
                Event::Activate(3) => search.clear(),
                Event::Activate(id @ 10..=13) => {
                    let row = (id - 10) as usize;
                    *selection = row.to_string();
                    *draft = counts[row].clone();
                }
                _ => return Err("Invalid list event".into()),
            }
        } else {
            let row = selection.parse::<usize>().map_err(|_| "Invalid row")?;
            let crop = CROPS.get(row).ok_or("Unknown crop")?;
            match event {
                Event::Change((101, text)) => *draft = text,
                Event::Activate(1) => {
                    if let Some(n) = packets(draft) {
                        counts[row] = n.to_string();
                        status = Some(format!("Saved {crop}"));
                        selection.clear();
                        draft.clear();
                    } else {
                        status = Some("Enter a whole number from 0 to 9999".into());
                    }
                }
                Event::Activate(2) => {
                    selection.clear();
                    draft.clear();
                }
                _ => return Err("Invalid edit event".into()),
            }
        }

        let mut controls = if selection.is_empty() {
            let total: u32 = counts.iter().filter_map(|s| packets(s)).sum();
            let mut list = vec![
                Control::Heading("Seed inventory".into()),
                Control::Label(format!("Total packets {total}")),
                field(100, "Search", search),
                button(3, "Clear search"),
            ];
            let query = search.trim().to_ascii_lowercase();
            for (i, crop) in CROPS.iter().enumerate() {
                if crop.to_ascii_lowercase().contains(&query) {
                    list.push(button(10 + i as u32, &format!("{crop} ({})", counts[i])));
                }
            }
            if list.len() == 4 {
                list.push(Control::Label("No matching crops".into()));
            }
            list
        } else {
            let row = selection.parse::<usize>().map_err(|_| "Invalid row")?;
            vec![
                Control::Heading(CROPS[row].into()),
                field(101, "Packets", draft),
                button(1, "Save locally"),
                button(2, "Cancel"),
            ]
        };
        if let Some(message) = status {
            controls.push(Control::Status(message));
        }
        Ok(Frame {
            state: fields::save(&values)?,
            controls,
            messages: vec![],
            bindings: vec![],
            proposal: None,
        })
    }
}

export!(Seeds);
