//! Independent view checks and a synthetic address handoff. No service calls.
use super::*;

pub(super) enum Target {
    Button,
    Edit,
    Address(String),
}

impl View {
    fn address(&self, id: u32) -> Option<&str> {
        match self.targets.get(&id) {
            Some(Target::Address(value)) => Some(value),
            _ => None,
        }
    }

    // Consume a group's exact slice. A nested group cannot claim a sibling.
    pub(super) fn controls(
        &mut self,
        mut rows: &[Control],
        depth: usize,
        remaining: &mut usize,
    ) -> Result<(), &'static str> {
        if depth > 8 {
            return Err("depth");
        }
        let count = rows.len();
        while let Some((control, rest)) = rows.split_first() {
            rows = rest;
            let (target, size) = match control {
                Control::Group(g) => {
                    if g.count == 0 {
                        return Err("empty group");
                    }
                    let (children, tail) =
                        rows.split_at_checked(g.count as usize).ok_or("group")?;
                    if g.kind == GroupKind::PublicFeed
                        && (rest.len() + 1 != count
                            || depth != 0
                            || !matches!(
                                children,
                                [Control::Label(_), Control::Multiline(_), Control::Button(_)]
                            ))
                    {
                        return Err("public composer");
                    }
                    self.controls(children, depth + 1, remaining)?;
                    rows = tail;
                    (None, g.label.len())
                }
                Control::Heading(t) | Control::Label(t) | Control::Status(t) => {
                    self.values.push(t.clone());
                    (None, t.len())
                }
                Control::Button((id, text)) => (Some((*id, Target::Button)), text.len()),
                Control::TextField(f) | Control::Multiline(f) => {
                    self.values.push(f.value.clone());
                    (Some((f.id, Target::Edit)), field_size(f))
                }
                Control::Address(f) => {
                    if f.value.is_empty() || !f.value.bytes().all(|b| b.is_ascii_graphic()) {
                        return Err("address");
                    }
                    (
                        Some((f.id, Target::Address(f.value.clone()))),
                        field_size(f),
                    )
                }
            };
            if let Some((id, target)) = target
                && self.targets.insert(id, target).is_some()
            {
                return Err("duplicate");
            }
            if size > 4096 {
                return Err("control");
            }
            *remaining = remaining.checked_sub(size).ok_or("view size")?;
        }
        Ok(())
    }
}

fn field_size(f: &Field) -> usize {
    f.label.len() + 2 + f.value.len()
}

const FEED: &str = concat!(
    "ids://74381cd1-6f0f-41f0-b137-596c31e40fd2/570ec364-a24c-45fe-bf3f-545914215f12/",
    "cac19624-252d-e6bf-95a7-3663efb6323e/",
    "4ea140588150773ce3aace786aeef7f4049ce100fa649c94fbbddb960f1da942?schema=tn/publication/1"
);

pub(super) fn feed(engine: &Engine, root: &Path) {
    assert!(matches!(
        inspect(engine, root, "reader", true),
        Err("incompatible")
    ));
    let publisher = inspect(engine, root, "publisher", false).unwrap();
    let reader = inspect(engine, root, "reader", false).unwrap();
    let mut mira = View::open(&publisher, None);
    assert!(!mira.targets.contains_key(&116));
    assert!(matches!(
        mira.send(&publisher, Event::Activate(25)),
        Some(Effect::Editions(EditionRequest::SetupFeed(key))) if key == "home"
    ));
    assert!(
        mira.send(&publisher, Event::Reply(Outcome::Completed(None)))
            .is_none()
    );
    let draft = "Come see the roses.\nFriday 🌹".to_owned();
    assert!(
        mira.send(&publisher, Event::Change((116, draft.clone())))
            .is_none()
    );
    for reply in [
        Outcome::Refused(Refusal::Cancelled),
        Outcome::Address(FEED.into()),
    ] {
        assert!(matches!(
            mira.send(&publisher, Event::Activate(21)),
            Some(Effect::Editions(EditionRequest::Disclose(key))) if key == "home-link"
        ));
        let cancelled = matches!(reply, Outcome::Refused(_));
        assert!(mira.send(&publisher, Event::Reply(reply)).is_none());
        assert!(mira.values.contains(&draft));
        assert_eq!(mira.address(24).is_none(), cancelled);
    }
    // Reading the accepted view is local. Neither click nor edit may send
    // this address control to the guest as an activation or field change.
    let copied = mira.address(24).unwrap().to_owned();
    assert_eq!(copied, FEED);
    for event in [Event::Activate(24), Event::Change((24, String::new()))] {
        assert!(mira.turn(&publisher, mira.generation, event).is_err());
    }
    let mut jo = View::open(&reader, None);
    let before = jo.generation;
    assert!(jo.send(&reader, Event::Change((100, copied))).is_none());
    assert!(jo.turn(&reader, before, Event::Activate(2)).is_err());
    let Some(Effect::Reading(ReadingRequest::Public(request))) =
        jo.send(&reader, Event::Activate(2))
    else {
        panic!("missing explicit lookup")
    };
    assert_eq!(request.address, FEED);
    assert!(request.directory.is_empty() && request.max_age == 0);
    println!(
        "{}",
        json!({"name":"feed-address", "observed": request.address})
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(count: u32) -> Control {
        Control::Group(Group {
            label: "Feed".into(),
            kind: GroupKind::Section,
            count,
        })
    }

    fn address(value: &str) -> Control {
        Control::Address(Field {
            id: 24,
            label: "Link".into(),
            value: value.into(),
        })
    }

    #[test]
    fn a_full_profile_retains_other_feeds_and_can_still_switch() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../applications/guest-kit/fixtures");
        let mut config = Config::new();
        config.consume_fuel(true).wasm_component_model(true);
        let engine = Engine::new(&config).unwrap();
        let publisher = inspect(&engine, &root, "publisher", false).unwrap();
        let mut mira = View::open(&publisher, None);
        for i in 0..5 {
            let name = format!("Feed {i}");
            mira.send(&publisher, Event::Change((118, name.clone())));
            assert!(matches!(
                mira.send(&publisher, Event::Activate(26)),
                Some(Effect::Editions(EditionRequest::SetupFeed(key))) if key == format!("feed:{name}")
            ));
            mira.send(&publisher, Event::Reply(Outcome::Completed(None)));
            let text = format!("{i}🌹").repeat(800);
            let previous = mira.state.clone();
            mira.send(&publisher, Event::Change((116, text.clone())));
            if i < 4 {
                assert!(mira.values.contains(&text));
            } else {
                assert_eq!(mira.state, previous);
                assert!(!mira.values.contains(&text));
                assert!(mira.values.iter().any(|v| v.contains("Draft full")));
            }
            assert!(mira.send(&publisher, Event::Activate(27)).is_none());
        }
        assert!(mira.send(&publisher, Event::Activate(30)).is_none());
        assert!(mira.values.contains(&"0🌹".repeat(800)));
    }

    #[test]
    fn invalid_groups_addresses_and_budgets_leave_the_last_view_in_place() {
        let mut view = View::default();
        let valid = Frame {
            state: vec![7],
            controls: vec![group(1), address(FEED)],
            proposal: None,
        };
        assert!(view.accept(valid, false).is_ok());
        let mut deep: Vec<_> = (1..=9).rev().map(group).collect();
        deep.push(address(FEED));
        let composer = || {
            Control::Group(Group {
                label: "Feed".into(),
                kind: GroupKind::PublicFeed,
                count: 3,
            })
        };
        let field = || {
            Control::Multiline(Field {
                id: 116,
                label: "Post".into(),
                value: String::new(),
            })
        };
        let action = || Control::Button((20, "Publish".into()));
        for controls in [
            vec![group(0)],
            vec![group(1), group(1), address(FEED)],
            vec![address("")],
            vec![address("ids://broken link")],
            vec![address("ids://broken\nlink")],
            vec![address(FEED), Control::Button((24, "Copy".into()))],
            vec![Control::Heading("a".repeat(4097))],
            vec![Control::Status("a".repeat(4096)); 9],
            vec![
                composer(),
                Control::Label("Public".into()),
                address(FEED),
                action(),
            ],
            vec![
                Control::Label(String::new()),
                composer(),
                Control::Label("Public".into()),
                field(),
                action(),
            ],
            vec![
                group(4),
                composer(),
                Control::Label("Public".into()),
                field(),
                action(),
            ],
            deep,
        ] {
            let frame = Frame {
                state: vec![9],
                controls,
                proposal: None,
            };
            assert!(view.accept(frame, false).is_err());
            assert_eq!(view.address(24).unwrap(), FEED);
            assert_eq!(view.state, [7]);
            assert_eq!(view.generation, 1);
        }
    }

    #[test]
    fn reject_older_world_or_missing_required_feature_before_opening() {
        let mut d: Declaration = serde_json::from_str(include_str!(
            "../../../../applications/guest-kit/fixtures/reader.json"
        ))
        .unwrap();
        assert!(matches!(negotiate(&d, true), Err("incompatible")));
        d.interface = "tn:host-trial@0.9.0".into();
        assert!(matches!(negotiate(&d, false), Err("interface")));
    }
}
