use super::*;
use serde_json::{Value, json};

fn shopping() -> Value {
    serde_json::from_str(include_str!(
        "../../../../guest-kit/compat/a2ui/shopping.json"
    ))
    .unwrap()
}

fn parse(v: &Value) -> Result<Form> {
    Form::parse(&serde_json::to_vec(v).unwrap())
}

fn snapshot(form: &Form) -> Value {
    serde_json::from_slice(&form.export().unwrap()).unwrap()
}

fn data(path: &str, value: &str) -> Value {
    json!({"version":"1.0","updateDataModel":{"surfaceId":"007","path":path,"value":value}})
}

#[test]
fn producer_and_fresh_consumer_agree_after_each_edit_and_update() {
    let case = shopping();
    let mut form = parse(&case["initial"]).unwrap();
    assert_eq!(snapshot(&form), case["initial"]);
    let mut consumer = Form::parse(&form.export().unwrap()).unwrap();
    assert_eq!(
        json!(form.controls()[0]),
        json!({"Group":{"kind":"List","label":"At the market","count":2}})
    );
    let now = case["action"]["action"]["timestamp"].as_str().unwrap();
    for (id, name) in [(1, "_1"), (0, "_01")] {
        let value = case["edits"][name].as_str().unwrap();
        for f in [&mut form, &mut consumer] {
            f.edit(id, value.into()).unwrap();
        }
        assert_eq!(snapshot(&form), snapshot(&consumer));
    }
    assert_eq!(json!(form.controls()[5]), json!({"Label":"Café"}));
    for f in [&mut form, &mut consumer] {
        let action: Value = serde_json::from_slice(&f.action(2, now).unwrap()).unwrap();
        assert_eq!(action, case["action"]);
    }
    for patch in case["updates"].as_array().unwrap() {
        let msg = serde_json::to_vec(patch).unwrap();
        form.update(&msg).unwrap();
        consumer.update(&msg).unwrap();
        assert_eq!(snapshot(&form), snapshot(&consumer));
        assert_eq!(json!(form.controls()), json!(consumer.controls()));
        consumer = Form::parse(&form.export().unwrap()).unwrap();
    }
    assert!(form.action(2, now).is_err());
    let mut order = Vec::new();
    form.walk("root", 0, &mut BTreeSet::new(), &mut order)
        .unwrap();
    assert_eq!(
        json!(order.iter().map(|(id, _)| id).collect::<Vec<_>>()),
        case["after"]
    );
    let delete = serde_json::to_vec(&case["delete"]).unwrap();
    form.update(&delete).unwrap();
    form.update(&delete).unwrap();
    assert!(form.deleted() && form.export().is_err() && form.action(2, now).is_err());
    assert!(
        form.update(&serde_json::to_vec(&case["updates"][0]).unwrap())
            .is_err()
    );
    assert_eq!(snapshot(&parse(&case["initial"]).unwrap()), case["initial"]);
}

#[test]
fn invalid_messages_never_replace_a_live_view() {
    let case = shopping();
    let mut form = parse(&case["initial"]).unwrap();
    let bad = [
        data("/item", "two\nlines"),
        data("/item", "bad\0text"),
        data("/absent", ""),
        data("/item/item", ""),
        data("item", ""),
        json!({"version":"1.0","updateDataModel":{"surfaceId":"7","path":"/note","value":"other"}}),
        json!({"version":"1.0","updateDataModel":{"surfaceId":"007","path":"/note","value":42}}),
        json!({"version":"1.0","updateComponents":{"surfaceId":"007","components":[]}}),
        json!({"version":"1.0","updateDataModel":["007","/note","other"]}),
        json!({"version":"1.0","deleteSurface":{"surfaceId":""}}),
        json!({"version":"1.0","deleteSurface":{"surfaceId":"e".repeat(65)}}),
        json!({"version":"1.0","updateComponents":{"surfaceId":"007","components":[{"component":"Column","id":"root","children":["root"]}]}}),
        case["initial"].clone(),
    ];
    for patch in bad {
        let batch = json!([case["updates"][0], patch]);
        assert!(
            form.update_batch(&serde_json::to_vec(&batch).unwrap())
                .is_err()
        );
        assert_eq!(snapshot(&form), case["initial"]);
    }
    let twice = br#"{"version":"1.0","deleteSurface":{"surfaceId":"7","surfaceId":"007"}}"#;
    assert!(form.update(twice).is_err());
    assert_eq!(snapshot(&form), case["initial"]);
}

#[test]
fn positional_arrays_cannot_replace_message_objects_or_bindings() {
    let original = shopping()["initial"].clone();
    assert!(parse(&json!(["1.0", original["createSurface"]])).is_err());
    let mut initial = original.clone();
    initial["createSurface"]["components"][8]["value"] = json!(["/item"]);
    assert!(parse(&initial).is_err());
    for key in ["children", "components"] {
        let mut initial = original.clone();
        initial["createSurface"]["components"][1]["action"]["event"]["context"] =
            json!({(key): ["/item"]});
        assert!(parse(&initial).is_err());
    }
    let button = [Control::Button((0, "Go".into()))];
    let form = Form::from_guest("guest", &button, &[]).unwrap();
    let action =
        json!({"version":"1.0","action":["guest","c0","activate","2026-12-24T09:00:00Z",{}]});
    assert!(
        form.submission(&serde_json::to_vec(&action).unwrap())
            .is_err()
    );
}

#[test]
fn unsupported_behavior_is_refused_before_display() {
    let original = shopping()["initial"].clone();
    for (path, bad) in [
        ("/version", json!("0.9")),
        (
            "/createSurface/catalogId",
            json!("https://example.invalid/"),
        ),
        ("/createSurface/sendDataModel", json!(true)),
        (
            "/createSurface/components/1/action",
            json!({"functionCall":{"@call":"openUrl"}}),
        ),
        ("/createSurface/components/1/child", json!("absent")),
        (
            "/createSurface/components/2/text",
            json!({"@call":"formatString"}),
        ),
        ("/createSurface/components/3/id", json!("_01")),
        ("/createSurface/components/3/variant", json!("obscured")),
        (
            "/createSurface/components/4",
            json!({"id":"echo","component":"Image","url":"file:/private"}),
        ),
        (
            "/createSurface/components/5/children",
            json!(["milk", "milk"]),
        ),
        ("/createSurface/components/6/component", json!("Status")),
        (
            "/createSurface/components/8/value",
            json!({"@path":"../note"}),
        ),
        (
            "/createSurface/components/9/@accessibility",
            json!({"hidden":true}),
        ),
    ] {
        let mut v = original.clone();
        *v.pointer_mut(path).unwrap() = bad;
        assert!(parse(&v).is_err(), "{path}");
    }
    let mut extended: Value =
        serde_json::from_str(include_str!("../../../../guest-kit/compat/a2ui/roles.json")).unwrap();
    let mut form = parse(&extended).unwrap();
    assert_eq!(snapshot(&form), extended);
    assert!(form.edit(0, "changed".into()).is_err());
    assert!(form.action(0, "2026-12-24T09:00:00Z").is_err());
    extended["createSurface"]["components"][6]["actionId"] = json!("go");
    assert!(parse(&extended).is_err());
}

#[test]
fn dirty_fields_survive_independent_changes_and_conflicts_stay_private() {
    let case = shopping();
    let mut form = parse(&case["initial"]).unwrap();
    form.edit(0, "Apples".into()).unwrap();
    form.edit(1, "Draft".into()).unwrap();
    form.update(&serde_json::to_vec(&data("/item", "Melons")).unwrap())
        .unwrap();
    assert_eq!(form.recovered("item"), Some("Apples"));
    let model = &snapshot(&form)["createSurface"]["dataModel"];
    assert_eq!(model["item"], "Melons");
    assert_eq!(model["note"], "Draft");
    form.cancel();
    assert_eq!(snapshot(&form)["createSurface"]["dataModel"]["note"], "");
    form.edit(1, "Other draft".into()).unwrap();
    let new_field = json!({"version":"1.0","updateComponents":{"surfaceId":"007","components":[
        {"id":"_1","component":"TextField","variant":"longText","label":"Replacement","value":{"@path":"/note"}}
    ]}});
    form.update(&serde_json::to_vec(&new_field).unwrap())
        .unwrap();
    assert_eq!(form.recovered("note"), Some("Other draft"));
    assert!(!snapshot(&form).to_string().contains("Other draft"));
}

#[test]
fn public_action_must_include_its_draft() {
    let mut initial: Value =
        serde_json::from_str(include_str!("../../../../guest-kit/compat/a2ui/roles.json")).unwrap();
    initial["createSurface"]["dataModel"]["other"] = json!("Unrelated");
    for invalid in [json!({}), json!({"body":{"@path":"/other"}})] {
        initial["createSurface"]["components"][9]["action"]["event"]["context"] = invalid;
        assert!(parse(&initial).is_err());
    }
}

#[test]
fn changed_destinations_or_consumers_retire_only_affected_drafts() {
    let mut initial: Value =
        serde_json::from_str(include_str!("../../../../guest-kit/compat/a2ui/roles.json")).unwrap();
    let surface = &mut initial["createSurface"];
    surface["dataModel"]["other"] = json!("Original");
    let components = surface["components"].as_array_mut().unwrap();
    components[0]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!("other"));
    components.push(json!({"id":"other","component":"TextField","label":"Other",
        "variant":"shortText","value":{"@path":"/other"}}));
    let now = "2026-12-24T09:00:00Z";
    for (index, path, replacement) in [
        (6, "/destination", json!("feed:Market")),
        (7, "/text", json!("A different audience")),
        (9, "/action/event/name", json!("publish")),
        (
            9,
            "/action/event/context",
            json!({"new":{"@path":"/draft"}}),
        ),
        (10, "/text", json!("Send elsewhere")),
        (
            4,
            "/action/event/context",
            json!({"body":{"@path":"/draft"}}),
        ),
        (4, "/target", json!(1)),
    ] {
        let mut initial = initial.clone();
        let nodes = &mut initial["createSurface"]["components"];
        if path == "/target" {
            nodes[4]["action"]["event"]["context"] = json!({"body":{"@path":"/draft"}});
        }
        let mut node = nodes[index].clone();
        *node.pointer_mut(path).unwrap() = replacement;
        let patch =
            json!({"version":"1.0","updateComponents":{"surfaceId":"7","components":[node]}});
        let mut form = parse(&initial).unwrap();
        form.edit(2, "Private".into()).unwrap();
        form.edit(4, "Independent".into()).unwrap();
        form.update(&serde_json::to_vec(&patch).unwrap()).unwrap();
        assert_eq!(form.recovered("draft"), Some("Private"), "{path}");
        let model = &snapshot(&form)["createSurface"]["dataModel"];
        assert_eq!(model["draft"], "Meet at the mill");
        assert_eq!(model["other"], "Independent");
        for button in [1, 3] {
            let message = String::from_utf8(form.action(button, now).unwrap()).unwrap();
            assert!(!message.contains("Private"));
        }
    }
}

#[test]
fn changed_public_terms_can_arrive_through_a_data_binding() {
    let mut initial: Value =
        serde_json::from_str(include_str!("../../../../guest-kit/compat/a2ui/roles.json")).unwrap();
    initial["createSurface"]["dataModel"]["audience"] = json!("The village");
    initial["createSurface"]["components"][7]["text"] = json!({"@path":"/audience"});
    let mut form = parse(&initial).unwrap();
    form.edit(2, "Private".into()).unwrap();
    let patch = json!({"version":"1.0","updateDataModel":{
        "surfaceId":"7","path":"/audience","value":"Everyone"
    }});
    form.update(&serde_json::to_vec(&patch).unwrap()).unwrap();
    assert_eq!(form.recovered("draft"), Some("Private"));
    assert!(!snapshot(&form).to_string().contains("Private"));
}

#[test]
fn exact_wire_model_id_path_edit_and_batch_limits() {
    let mut initial = shopping()["initial"].clone();
    let mut wire = serde_json::to_vec(&initial).unwrap();
    wire.resize(MAX_WIRE_BYTES, b' ');
    let mut form = Form::parse(&wire).unwrap();
    wire.push(b' ');
    assert!(Form::parse(&wire).is_err());
    form.edit(1, "é".repeat(2000)).unwrap();
    assert!(form.edit(1, "é".repeat(2000) + "!").is_err());
    let mut batch = vec![data("/result", "ok"); 64];
    form.update_batch(&serde_json::to_vec(&batch).unwrap())
        .unwrap();
    batch.push(data("/result", "bad"));
    assert!(
        form.update_batch(&serde_json::to_vec(&batch).unwrap())
            .is_err()
    );
    let surface = &mut initial["createSurface"];
    let name = "a".repeat(64);
    surface["components"][0]["children"][3] = json!(name);
    surface["components"][4]["id"] = json!(name);
    surface["components"][4]["text"]["@path"] = json!(format!("/{name}"));
    surface["dataModel"][&name] = json!("x".repeat(4096));
    for i in 0..60 {
        surface["dataModel"][format!("attr{i}")] = json!("");
    }
    parse(&initial).unwrap();
    initial["createSurface"]["dataModel"]["extra"] = json!("");
    assert!(parse(&initial).is_err());
    initial["createSurface"]["dataModel"]
        .as_object_mut()
        .unwrap()
        .remove("extra");
    initial["createSurface"]["dataModel"][&name] = json!("x".repeat(4097));
    assert!(parse(&initial).is_err());
}

#[test]
fn exact_action_context_excludes_other_values() {
    let mut initial = shopping()["initial"].clone();
    let button = &mut initial["createSurface"]["components"][1];
    button["action"]["event"]["context"] = json!({"item":{"@path":"/item"}});
    initial["createSurface"]["components"][2]["text"] = json!("Allow");
    let mut form = parse(&initial).unwrap();
    form.edit(1, "private".into()).unwrap();
    let action: Value =
        serde_json::from_slice(&form.action(2, "2026-12-24T09:00:00Z").unwrap()).unwrap();
    assert_eq!(action["action"]["context"], json!({"item":"Pears"}));
    assert_eq!(action["action"]["name"], "append");
    form.cancel();
    assert_eq!(snapshot(&form), initial);
}

// Construct a stream without going through the guest exporter. Each element
// specifies the number of bindings on one button. Captions count as wire nodes.
fn buttons(slots: &[usize]) -> Value {
    let mut children = vec![];
    let mut components = vec![];
    for (i, count) in slots.iter().enumerate() {
        let id = format!("b{i}");
        let child = format!("t{i}");
        let mut context = json!({});
        for n in 0..*count {
            context[format!("arg{n}")] = json!({"@path": "/v"});
        }
        components.push(json!({"id":id, "component":"Button", "child":child,
            "action":{"event":{"name":"press", "context":context}}}));
        components.push(json!({"id":child, "component":"Text", "text":""}));
        children.push(id);
    }
    components.push(json!({"id":"root", "component":"Column", "children":children}));
    json!({"version":"1.0","createSurface":{"surfaceId":"007","catalogId":BASIC,
        "sendDataModel":false,"components":components,"dataModel":{"v":""}}})
}

#[test]
fn identifiers_measure_bytes_and_paths_allow_one_leading_slash() {
    fn named(component: &str, key: &str, event: &str, argument: &str) -> Value {
        json!({"version":"1.0","createSurface":{
            "surfaceId":"007","catalogId":BASIC,"sendDataModel":false,
            "dataModel": {(key):"Tea"},
            "components":[
                {"id":"root","component":"Column","children":[component]},
                {"id":component,"component":"Button","child":"caption",
                 "action":{"event":{"name":event,"context":{
                     (argument):{"@path":format!("/{key}")}
                 }}}},
                {"id":"caption","component":"Text","text":"Add"}
            ]
        }})
    }
    let max = "_".repeat(64);
    let mut form = parse(&named(&max, &max, &max, &max)).unwrap();
    let path = format!("/{max}");
    assert_eq!(path.len(), 65);
    form.update(&serde_json::to_vec(&data(&path, "Milk")).unwrap())
        .unwrap();
    let timestamp = "2024-02-29T23:59:59.123456789Z";
    let action: Value = serde_json::from_slice(&form.action(0, timestamp).unwrap()).unwrap();
    assert_eq!(action["action"]["context"], json!({(&max):"Milk"}));
    assert_eq!(action["action"]["sourceComponentId"], max);
    assert_eq!(action["action"]["name"], max);
    assert!(form.action(0, "2024-02-29T23:59:59.1234567890Z").is_err());
    for invalid in ["", "01", "x-y", "é", &"x".repeat(65)] {
        assert!(parse(&named(invalid, "v", "go", "arg")).is_err());
        assert!(parse(&named("b", invalid, "go", "arg")).is_err());
        assert!(parse(&named("b", "v", invalid, "arg")).is_err());
        assert!(parse(&named("b", "v", "go", invalid)).is_err());
    }
    let mut initial = named("b", "v", "go", "arg");
    initial["createSurface"]["surfaceId"] = json!("é".repeat(32));
    parse(&initial).unwrap();
    for invalid in [String::new(), "é".repeat(32) + "a"] {
        initial["createSurface"]["surfaceId"] = json!(invalid);
        assert!(parse(&initial).is_err());
    }
}

#[test]
fn component_and_control_limits_apply_to_patches_and_the_resulting_tree() {
    let initial = buttons(&[0; 64]);
    let nodes = initial["createSurface"]["components"].as_array().unwrap();
    assert_eq!(nodes.len(), 129);
    let mut form = parse(&initial).unwrap();
    assert_eq!(form.controls().len(), 64);
    let patch = |nodes: &[Value]| {
        serde_json::to_vec(&json!({
            "version":"1.0", "updateComponents":{"surfaceId":"007","components":nodes}
        }))
        .unwrap()
    };
    form.update(&patch(nodes)).unwrap();
    let mut too_many = nodes.clone();
    too_many.push(json!({"id":"extra","component":"Text","text":"!"}));
    assert!(form.update(&patch(&too_many)).is_err());
    // A small, reachable patch can also overflow the mounted tree.
    let mut root = nodes.last().unwrap().clone();
    root["children"]
        .as_array_mut()
        .unwrap()
        .push(json!("extra"));
    assert!(
        form.update(&patch(&[root, too_many.pop().unwrap()]))
            .is_err()
    );
    assert_eq!(snapshot(&form), initial);

    // Separate the native control budget from the size of a children array.
    let mut nested = buttons(&[0; 63]);
    let nodes = nested["createSurface"]["components"]
        .as_array_mut()
        .unwrap();
    let moved = nodes.last_mut().unwrap()["children"]
        .as_array_mut()
        .unwrap();
    moved[0] = json!("group");
    nodes.push(json!({"id":"group","component":"List","children":["b0"]}));
    assert_eq!(parse(&nested).unwrap().controls().len(), 64);
    let nodes = nested["createSurface"]["components"]
        .as_array_mut()
        .unwrap();
    nodes.last_mut().unwrap()["children"] = json!(["b0", "extra"]);
    nodes.push(json!({"id":"extra","component":"Text","text":"!"}));
    assert_eq!(nodes.len(), 129);
    assert!(parse(&nested).is_err());
}

#[test]
fn repeated_paths_count_per_action_and_across_the_whole_form() {
    let mut initial = buttons(&[64; 16]);
    assert!(parse(&buttons(&[65])).is_err());
    let mut too_many = vec![64; 16];
    too_many.push(1);
    assert!(parse(&buttons(&too_many)).is_err());
    let mut form = parse(&initial).unwrap();
    let mut node = initial["createSurface"]["components"][0].clone();
    node["action"]["event"]["context"]["extra"] = json!({"@path":"/v"});
    let patch = json!({"version":"1.0","updateComponents":{"surfaceId":"007","components":[node]}});
    assert!(form.update(&serde_json::to_vec(&patch).unwrap()).is_err());
    assert_eq!(snapshot(&form), initial);

    // Repeating a small model value can overflow a resolved action context.
    initial["createSurface"]["dataModel"] = json!({"v":"x".repeat(520), "other":"y".repeat(8)});
    for i in (0..32).step_by(2) {
        initial["createSurface"]["components"][i]["action"]["event"]["context"]["arg0"] =
            json!({"@path":"/other"});
    }
    let mut form = parse(&initial).unwrap();
    let event: Value =
        serde_json::from_slice(&form.action(0, "2026-12-24T00:00:00Z").unwrap()).unwrap();
    let values = event["action"]["context"].as_object().unwrap();
    assert_eq!(values.len(), 64);
    assert_eq!(
        values
            .values()
            .map(|v| v.as_str().unwrap().len())
            .sum::<usize>(),
        32768
    );
    assert!(
        form.update(&serde_json::to_vec(&data("/other", "123456789")).unwrap())
            .is_err()
    );
    assert_eq!(snapshot(&form), initial);
}

#[test]
fn independent_model_and_rendered_text_budgets_count_every_utf8_byte() {
    let mut initial = buttons(&[0]);
    for i in 0..8 {
        initial["createSurface"]["dataModel"][format!("k{i}")] = json!("🌹".repeat(1024));
    }
    let mut form = parse(&initial).unwrap();
    assert!(
        form.update(&serde_json::to_vec(&data("/v", "x")).unwrap())
            .is_err()
    );
    assert_eq!(snapshot(&form), initial);

    // A 4 KiB model value displayed eight times uses the full 32 KiB view.
    let mut nodes = vec![json!({"id":"root","component":"Column",
        "children":["a","b","c","d","e","f","g","h","tail"]})];
    for id in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        nodes.push(json!({"id":id,"component":"Text","text":{"@path":"/v"}}));
    }
    nodes.push(json!({"id":"tail","component":"Text","text":{"@path":"/other"}}));
    initial["createSurface"]["components"] = json!(nodes);
    initial["createSurface"]["dataModel"] = json!({"v":"é".repeat(2048),"other":""});
    let mut form = parse(&initial).unwrap();
    assert!(
        form.update(&serde_json::to_vec(&data("/other", "x")).unwrap())
            .is_err()
    );
    assert_eq!(snapshot(&form), initial);
}

#[test]
fn raw_wire_depth_and_batch_byte_limits_are_inclusive() {
    let mut nested = json!(true);
    for _ in 0..12 {
        nested = json!({"field":nested});
    }
    decode::<Value>(&serde_json::to_vec(&nested).unwrap()).unwrap();
    assert!(decode::<Value>(&serde_json::to_vec(&json!({"field":nested})).unwrap()).is_err());

    let mut form = parse(&shopping()["initial"]).unwrap();
    form.update_batch(b"[]").unwrap();
    let mut batch = serde_json::to_vec(&[data("/result", "changed")]).unwrap();
    batch.resize(MAX_WIRE_BYTES, b' ');
    form.update_batch(&batch).unwrap();
    let current = snapshot(&form);
    batch.push(b' ');
    assert!(form.update_batch(&batch).is_err());
    assert_eq!(snapshot(&form), current);
}

#[test]
fn guest_exports_reject_strings_unreadable_by_a_fresh_consumer() {
    assert!(Form::from_guest("a\0b", &[], &[]).is_err());
    assert!(Form::from_guest("a", &[Control::Label("a\0b".into())], &[]).is_err());
}

#[test]
fn a_small_update_cannot_make_the_merged_wire_snapshot_unexportable() {
    // Legal model and caption bytes expand sixfold in JSON. A full set of
    // long paths leaves less room on the wire than either text budget alone.
    let mut initial = buttons(&[0; 16]);
    let surface = &mut initial["createSurface"];
    let key = "a".repeat(64);
    surface["dataModel"][&key] = json!("");
    let mut context = json!({});
    for n in 0..64 {
        context[format!("arg{n:061}")] = json!({"@path":format!("/{key}")});
    }
    for i in 0..16 {
        surface["components"][2 * i]["action"]["event"]["context"] = context.clone();
        surface["components"][2 * i + 1]["text"] = json!("\u{1}".repeat(2048));
    }
    for i in 0..7 {
        surface["dataModel"][format!("k{i}")] = json!("\u{1}".repeat(4096));
    }
    let mut form = parse(&initial).unwrap();
    let remaining = MAX_WIRE_BYTES - form.export().unwrap().len();
    let value = "\u{1}".repeat(remaining / 6) + &"x".repeat(remaining % 6);
    assert!(value.len() < 4096);
    form.update(&serde_json::to_vec(&data("/v", &value)).unwrap())
        .unwrap();
    let exact = form.export().unwrap();
    assert_eq!(exact.len(), MAX_WIRE_BYTES);
    assert_eq!(Form::parse(&exact).unwrap().export().unwrap(), exact);
    assert!(
        form.update(&serde_json::to_vec(&data("/v", &(value + "x"))).unwrap())
            .is_err()
    );
    assert_eq!(form.export().unwrap(), exact);
}

#[test]
fn shortcut_targets_accept_the_whole_unsigned_handle_range() {
    let mut initial = buttons(&[0]);
    initial["createSurface"]["catalogId"] = json!(FORMS);
    initial["createSurface"]["components"][0]["component"] = json!("Shortcut");
    for target in [0, u32::MAX] {
        initial["createSurface"]["components"][0]["target"] = json!(target);
        let form = parse(&initial).unwrap();
        assert_eq!(form.bindings(), &[Binding::Navigate((0, target))]);
    }
    for invalid in [-1, i64::from(u32::MAX) + 1] {
        initial["createSurface"]["components"][0]["target"] = json!(invalid);
        assert!(parse(&initial).is_err());
    }
}
