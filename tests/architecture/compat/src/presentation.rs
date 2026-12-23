//! Independent view checks and a synthetic address handoff. No service calls.
use super::*;

pub(super) enum Target {
    Button,
    Edit,
    Address(String),
}

pub(super) struct Composer {
    binding: PublicPost,
    text: String,
}

impl Composer {
    pub(super) fn blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    fn read(
        group: &mut Group,
        children: &mut [Control],
        binding: PublicPost,
    ) -> Result<Self, &'static str> {
        let name = match binding.destination.as_str() {
            "home" => "Personal feed",
            key => {
                let name = key.strip_prefix("feed:").ok_or("destination")?;
                if !(1..=40).contains(&name.len())
                    || !name.as_bytes()[0].is_ascii_alphanumeric()
                    || name.ends_with(' ')
                    || name.eq_ignore_ascii_case("Personal feed")
                    || name
                        .chars()
                        .any(|c| !c.is_ascii_alphanumeric() && !" .-_".contains(c))
                {
                    return Err("feed name");
                }
                name
            }
        };
        group.label = name.into();
        let mut text = None;
        let mut action = false;
        let mut audience = false;
        for control in children {
            match control {
                Control::Button((id, label)) if *id == binding.action && !action => {
                    *label = format!("Post publicly to {name}");
                    action = true;
                }
                Control::Multiline(f) if f.id == binding.draft && text.is_none() => {
                    f.label = "Post".into();
                    text = Some(f.value.clone());
                }
                Control::Label(label) if !audience => {
                    *label = "Anyone can read and keep these posts.".into();
                    audience = true;
                }
                _ => return Err("unrelated composer control"),
            }
        }
        if !action || !audience {
            return Err("incomplete composer");
        }
        Ok(Self {
            binding,
            text: text.ok_or("missing draft")?,
        })
    }
}

impl View {
    fn address(&self, id: u32) -> Option<&str> {
        match self.targets.get(&id) {
            Some(Target::Address(value)) => Some(value),
            _ => None,
        }
    }

    pub(super) fn bound_post(&self, action: u32) -> Option<&Composer> {
        self.composer
            .as_ref()
            .filter(|post| post.binding.action == action)
    }

    pub(super) fn check_effect(&self, action: u32, effect: &Effect) -> Result<(), &'static str> {
        if !matches!(self.targets.get(&action), Some(Target::Button)) || self.waiting {
            return Err("inactive button");
        }
        if let Some(post) = self.bound_post(action) {
            let Effect::Editions(EditionRequest::Work(w)) = effect else {
                return Err("substituted operation");
            };
            if w.destination != post.binding.destination
                || !w.entry_id.is_empty()
                || w.expected != 0
                || w.name != "post"
                || w.publish != Some(0)
                || post.blank()
                || !matches!(&w.source, WorkSource::Text(value) if *value == post.text)
            {
                return Err("substituted post");
            }
            return Ok(());
        }
        match effect {
            Effect::Navigate(_) | Effect::Overview => Err("unsupported navigation"),
            _ => Ok(()),
        }
    }

    pub(super) fn present(
        &mut self,
        controls: &mut [Control],
        mut bindings: Vec<Binding>,
    ) -> Result<(), &'static str> {
        // This host has no navigation feature and never provides shortcuts.
        let mut binding = match bindings.pop() {
            None => None,
            Some(Binding::PublicPost(post)) if bindings.is_empty() => Some(post),
            _ => return Err("unsupported or ambiguous binding"),
        };
        check_budget(controls)?;
        self.controls(controls, 0, &mut binding)?;
        if binding.is_some() {
            return Err("unused public binding");
        }
        check_budget(controls)
    }

    // Consume a group's exact slice. A nested group cannot claim a sibling.
    fn controls(
        &mut self,
        mut rows: &mut [Control],
        depth: usize,
        binding: &mut Option<PublicPost>,
    ) -> Result<(), &'static str> {
        if depth > 8 {
            return Err("depth");
        }
        while let Some((control, rest)) = rows.split_first_mut() {
            rows = rest;
            let target = match control {
                Control::Group(g) => {
                    if g.count == 0 {
                        return Err("empty group");
                    }
                    let (children, tail) =
                        rows.split_at_mut_checked(g.count as usize).ok_or("group")?;
                    if g.kind == GroupKind::PublicFeed {
                        if depth != 0 {
                            return Err("nested composer");
                        }
                        self.composer = Some(Composer::read(
                            g,
                            children,
                            binding.take().ok_or("missing public binding")?,
                        )?);
                    }
                    self.controls(children, depth + 1, binding)?;
                    rows = tail;
                    None
                }
                Control::Heading(_) | Control::Label(_) | Control::Status(_) => None,
                Control::Button((id, _)) => Some((*id, Target::Button)),
                Control::TextField(f) | Control::Multiline(f) => Some((f.id, Target::Edit)),
                Control::Address(f) => {
                    if f.value.is_empty() || !f.value.bytes().all(|b| b.is_ascii_graphic()) {
                        return Err("address");
                    }
                    Some((f.id, Target::Address(f.value.clone())))
                }
            };
            if let Some((id, target)) = target
                && self.targets.insert(id, target).is_some()
            {
                return Err("duplicate");
            }
        }
        Ok(())
    }
}

pub(super) fn check_budget(controls: &[Control]) -> Result<(), &'static str> {
    let mut remaining: usize = 32768;
    for control in controls {
        let (label, value) = match control {
            Control::Group(g) => (&g.label, None),
            Control::Heading(t)
            | Control::Label(t)
            | Control::Status(t)
            | Control::Button((_, t)) => (t, None),
            Control::TextField(f) | Control::Multiline(f) | Control::Address(f) => {
                (&f.label, Some(&f.value))
            }
        };
        if label.len() > 4096 || value.is_some_and(|s| s.len() > 4096) {
            return Err("control");
        }
        let size = label.len() + value.map_or(0, |s| s.len() + 2);
        remaining = remaining.checked_sub(size).ok_or("view size")?;
    }
    Ok(())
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
    assert!(mira.composer.is_none());
    assert!(matches!(
        mira.send(&publisher, Event::Activate(25)),
        Some(Effect::Editions(EditionRequest::SetupFeed(key))) if key == "home"
    ));
    assert!(
        mira.send(&publisher, Event::Reply(Outcome::Completed(None)))
            .is_none()
    );
    let field = mira.composer.as_ref().unwrap().binding.draft;
    for blank in ["", "\u{a0}", " \n\u{3000}"] {
        mira.send(&publisher, Event::Change((field, blank.into())));
        let generation = mira.generation;
        let action = mira.composer.as_ref().unwrap().binding.action;
        assert!(mira.send(&publisher, Event::Activate(action)).is_none());
        assert_eq!(mira.generation, generation);
        assert_eq!(mira.composer.as_ref().unwrap().text, blank);
    }
    let draft = "Come see the roses.\nFriday 🌹".to_owned();
    assert!(
        mira.send(&publisher, Event::Change((field, draft.clone())))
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
    // Exercise the bound action with the actual signed guest, then decline it.
    let action = mira.composer.as_ref().unwrap().binding.action;
    assert!(matches!(mira.send(&publisher, Event::Activate(action)),
        Some(Effect::Editions(EditionRequest::Work(w))) if w.destination == "home"
            && matches!(&w.source, WorkSource::Text(text) if *text == draft)));
    mira.send(&publisher, Event::Reply(Outcome::Refused(Refusal::Denied)));
    assert_eq!(mira.composer.as_ref().unwrap().text, draft);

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

    fn composer() -> Frame {
        Frame {
            state: vec![5],
            controls: vec![
                Control::Button((7, "Save".into())),
                Control::Group(Group {
                    label: "Personal feed".into(),
                    kind: GroupKind::PublicFeed,
                    count: 3,
                }),
                Control::Button((54, "Save".into())),
                Control::Multiline(Field {
                    id: 39,
                    label: "x".repeat(4096),
                    value: "🌹".repeat(1000),
                }),
                Control::Label("This is private.".into()),
            ],
            messages: vec![],
            bindings: vec![Binding::PublicPost(PublicPost {
                action: 54,
                draft: 39,
                destination: "feed:Canal personal".into(),
            })],
            proposal: None,
        }
    }

    #[test]
    fn public_action_follows_the_previous_view_across_a_reordered_composer() {
        let mut frame = composer();
        let mut view = View::default();
        view.present(&mut frame.controls, frame.bindings).unwrap();
        assert!(matches!(&frame.controls[1], Control::Group(g) if g.label == "Canal personal"));
        assert!(
            matches!(&frame.controls[2], Control::Button((54, s)) if s == "Post publicly to Canal personal")
        );
        assert!(matches!(&frame.controls[3], Control::Multiline(f) if f.label == "Post"));
        assert!(
            matches!(&frame.controls[4], Control::Label(s) if s == "Anyone can read and keep these posts.")
        );
        let work = || WriteWork {
            destination: "feed:Canal personal".into(),
            entry_id: String::new(),
            name: "post".into(),
            expected: 0,
            source: WorkSource::Text("🌹".repeat(1000)),
            publish: Some(0),
        };
        let send = |view: &mut View, action, effect| {
            view.accept(
                Frame {
                    state: vec![6],
                    controls: vec![],
                    messages: vec![],
                    bindings: vec![],
                    proposal: Some(effect),
                },
                Some(action),
                None,
            )
        };
        let post = |w| Effect::Editions(EditionRequest::Work(w));
        assert!(send(&mut view, 7, Effect::Navigate(8)).is_err());
        assert!(send(&mut view, 54, Effect::ListItems).is_err());
        for wrong in [
            WriteWork {
                destination: "home".into(),
                ..work()
            },
            WriteWork {
                source: WorkSource::Text("replacement".into()),
                ..work()
            },
            WriteWork {
                publish: None,
                ..work()
            },
            WriteWork {
                expected: 2,
                ..work()
            },
        ] {
            assert!(send(&mut view, 54, post(wrong)).is_err());
            assert!(!view.waiting);
        }
        assert!(send(&mut view, 54, post(work())).is_ok());
        assert!(view.waiting);
        assert!(send(&mut view, 54, post(work())).is_err());
    }

    fn publisher_catalog() -> messages::Catalog {
        let declaration: Declaration = serde_json::from_str(include_str!(
            "../../../../applications/guest-kit/fixtures/publisher.json"
        ))
        .unwrap();
        let catalog = declaration.inventory.unwrap();
        catalog.check().unwrap();
        catalog
    }

    #[test]
    fn public_labels_are_never_translation_targets() {
        let catalog = publisher_catalog();
        for index in 1..=4 {
            let mut frame = composer();
            frame.messages.push(Message {
                index,
                key: "feed.choose".into(),
                arguments: vec![],
            });
            assert_eq!(
                messages::resolve(&mut frame.controls, &frame.messages, Some(&catalog)),
                Err("protected or duplicate label")
            );
        }
    }

    #[test]
    fn protected_wording_must_fit_before_an_application_label_can_shrink() {
        let catalog = publisher_catalog();
        let mut view = View::default();
        let candidate = |extra| {
            let mut frame = composer();
            frame.messages.push(Message {
                index: 0,
                key: "feed.choose".into(),
                arguments: vec![],
            });
            frame.controls[0] = Control::Button((7, "x".repeat(100)));
            if let Control::Multiline(field) = &mut frame.controls[3] {
                field.label.clear();
            }
            let protected = "Canal personal".len()
                + "Post publicly to Canal personal".len()
                + "Anyone can read and keep these posts.".len()
                + "Post".len()
                + 2
                + 4000;
            frame
                .controls
                .extend(vec![Control::Label("x".repeat(4096)); 6]);
            frame
                .controls
                .push(Control::Label("x".repeat(8192 - protected - 100 + extra)));
            frame
        };
        view.accept(candidate(0), None, Some(&catalog)).unwrap();
        let too_long = candidate(1);
        check_budget(&too_long.controls).unwrap();
        assert!(matches!(
            view.accept(too_long, None, Some(&catalog)),
            Err("view size")
        ));
        assert_eq!(view.generation, 1);
    }

    #[test]
    fn unsupported_navigation_and_mismatched_bindings_never_install_state() {
        let mut view = View::default();
        let mut invalid = vec![
            vec![],
            vec![Binding::Navigate((7, 1))],
            vec![composer().bindings.pop().unwrap(); 2],
        ];
        for (action, draft, destination) in [
            (7, 39, "home"),
            (54, 55, "home"),
            (54, 39, "feed:Personal feed"),
            (54, 39, "feed:"),
            (54, 39, "feed:A/4"),
            (54, 39, "feed: trailing "),
        ] {
            invalid.push(vec![Binding::PublicPost(PublicPost {
                action,
                draft,
                destination: destination.into(),
            })]);
        }
        for bindings in invalid {
            assert!(
                view.accept(
                    Frame {
                        bindings,
                        ..composer()
                    },
                    None,
                    None
                )
                .is_err()
            );
        }
        let mut navigation = composer();
        navigation.controls.truncate(1);
        navigation.bindings = vec![Binding::Navigate((7, 1))];
        assert!(view.accept(navigation, None, None).is_err());
        let mut unrelated = composer();
        unrelated.controls[3] = address(FEED);
        assert!(view.accept(unrelated, None, None).is_err());
        let mut nested = composer();
        nested.controls[0] = group(4);
        assert!(view.accept(nested, None, None).is_err());
        let mut missing = composer();
        missing.controls.truncate(1);
        assert!(view.accept(missing, None, None).is_err());
        let mut duplicate = composer();
        duplicate
            .controls
            .extend(composer().controls.into_iter().skip(1));
        assert!(view.accept(duplicate, None, None).is_err());
        let mut large = composer();
        if let Control::Multiline(f) = &mut large.controls[3] {
            f.label.push('x');
        }
        assert!(view.accept(large, None, None).is_err());
        assert_eq!(view.generation, 0);
        assert!(view.state.is_empty());
    }

    fn publisher() -> Installed {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../applications/guest-kit/fixtures");
        let mut config = Config::new();
        config.consume_fuel(true).wasm_component_model(true);
        let engine = Engine::new(&config).unwrap();
        inspect(&engine, &root, "publisher", false).unwrap()
    }

    #[test]
    fn an_empty_entry_id_outside_the_composer_gets_a_local_refusal() {
        let publisher = publisher();
        let mut mira = View::open(&publisher, None);
        mira.send(&publisher, Event::Activate(22));
        mira.send(&publisher, Event::Change((105, String::new())));
        let draft = "Orchard gates".to_owned();
        mira.send(&publisher, Event::Change((116, draft.clone())));
        let before = mira.generation;
        assert!(mira.send(&publisher, Event::Activate(14)).is_none());
        assert_eq!(mira.generation, before + 2);
        assert!(!mira.waiting);
        assert!(mira.values.contains(&draft));
        assert!(mira.values.iter().any(|s| s == "Refusal::Denied"));
        mira.send(&publisher, Event::Change((105, "spring".into())));
        assert!(matches!(mira.send(&publisher, Event::Activate(14)),
            Some(Effect::Editions(EditionRequest::Work(w))) if w.entry_id == "spring"));
    }

    #[test]
    fn a_full_profile_retains_other_feeds_and_can_still_switch() {
        let publisher = publisher();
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
            let field = mira.composer.as_ref().unwrap().binding.draft;
            mira.send(&publisher, Event::Change((field, text.clone())));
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
            messages: vec![],
            bindings: vec![],
            proposal: None,
        };
        assert!(view.accept(valid, None, None).is_ok());
        let mut deep: Vec<_> = (1..=9).rev().map(group).collect();
        deep.push(address(FEED));
        for controls in [
            vec![group(0)],
            vec![group(1), group(1), address(FEED)],
            vec![address("")],
            vec![address("ids://broken link")],
            vec![address("ids://broken\nlink")],
            vec![address(FEED), Control::Button((24, "Copy".into()))],
            vec![Control::Heading("a".repeat(4097))],
            vec![Control::Status("a".repeat(4096)); 9],
            deep,
        ] {
            let frame = Frame {
                state: vec![9],
                controls,
                messages: vec![],
                bindings: vec![],
                proposal: None,
            };
            assert!(view.accept(frame, None, None).is_err());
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
        d.interface = "tn:host-trial@0.10.0".into();
        assert!(matches!(negotiate(&d, false), Err("interface")));
    }
}
