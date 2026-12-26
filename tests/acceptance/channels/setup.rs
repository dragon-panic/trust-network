use super::*;
use crate::{
    personal_network::launch,
    record_directory::service,
    tn::{start, tn},
};
use std::time::{SystemTime, UNIX_EPOCH};
use trust_network::{Authority, directory::topic::Topic, local_operator};

#[when("Mira creates the workshop channel and follows it again after removing her shortcut")]
fn create(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(24))?);
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (_node, discovery) = service(root, "discovery", "directory", &[])?;
    let jo = Wallet::new()?;
    let lee = Wallet::new()?;
    for member in [&jo, &lee] {
        local_operator::enroll(&network, member)?;
    }
    w.agent = Some(start(root)?);
    tn(root, &["persona", "create", "mira"])?;
    let mira = tn(root, &["network", "enroll", "mira", "--network", "home"])?;
    tn(root, &["persona", "use", "mira", "--network", "home"])?;
    let setup = [
        "channel",
        "create",
        "water",
        "--directory",
        &discovery.id.to_string(),
        "--member",
        &jo.id().to_string(),
        "--member",
        &lee.id().to_string(),
    ];
    let receipt = tn(root, &setup)?;
    assert_eq!(receipt, tn(root, &setup)?);
    let channel: Id = receipt["channel"].as_str().unwrap().parse()?;
    assert_eq!(receipt["authors"].as_array().unwrap().len(), 3);
    tn(root, &["channel", "unfollow", &channel.to_string()])?;
    let renewed = tn(
        root,
        &[
            "channel",
            "follow",
            &channel.to_string(),
            "--author",
            mira["subject"].as_str().unwrap(),
            "--author",
            &jo.id().to_string(),
        ],
    )?;
    assert_eq!(receipt["groups"], renewed["groups"]);
    assert_eq!(renewed["authors"].as_array().unwrap().len(), 2);
    store::save(&root.join("setup"), &(jo, lee, channel, discovery))?;
    Ok(())
}

#[then("Jo can repair a lost announcement without resending the photograph")]
fn announce(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (jo, lee, id, discovery): (Wallet, Wallet, Id, trust_network::Credential) =
        store::load(&root.join("setup"))?;
    let channel = Channel {
        network: network.issuer,
        id,
    };
    let call = |action| network.channel_request(&jo, None, &Request { channel, action });
    let Reply::Opened { definition, key } = call(Action::Open { key: None })? else {
        anyhow::bail!("missing key")
    };
    let Reply::Topic { topic, .. } = call(Action::Observe)? else {
        anyhow::bail!("missing topic")
    };
    let pending = Event::seal(
        &jo,
        Header {
            channel,
            author: jo.id(),
            operation: Id::new()?,
            sequence: 1,
            terms: definition.reference()?,
            key: definition.body.key,
            kind: post(None)?,
            attachment: None,
        },
        &key,
        "Overflow",
        Some(b"fresh"),
    )?;
    let mut delivery = Delivery {
        pending,
        provider: definition.body.provider,
        accepted: None,
        announced: false,
    };
    let pin = delivery.send(&network, &jo, |_| Ok(()))?;
    let topic = Topic {
        network: network.issuer,
        owner: network.issuer.id,
        name: topic,
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let marker = jo.sign(topic.record(
        jo.id(),
        channel.address()?,
        Some(pin.digest),
        1,
        now,
        now + 3600,
    )?)?;
    // The Directory was stopped before sending. Explicit refresh still works.
    assert!(
        delivery
            .announce(&network, &jo, &marker, |_| Ok(()))
            .is_err()
    );
    assert!(delivery.accepted.is_some() && !delivery.announced);
    let mut source = Source::new(channel, lee.id(), jo.id());
    assert_eq!(source.refresh(&network, &lee)?, 1);
    let (node, again) = service(root, "discovery", "directory", &[])?;
    assert_eq!(again, discovery);
    let mut retry = delivery.clone();
    assert!(
        delivery
            .announce(&network, &jo, &marker, |_| anyhow::bail!("lost reply"))
            .is_err()
    );
    retry.announce(&network, &jo, &marker, |_| Ok(()))?;
    let page = network
        .directory(&lee, discovery)?
        .lookup_topic(topic, channel.address()?, None)?;
    assert_eq!(page.body.records, vec![marker]);
    let mut watch = channels::Discovery::new(channel, lee.id());
    let cold = watch.poll(&network, &lee, &mut [])?;
    assert!(cold.snapshot && cold.unknown.contains(&jo.id()));
    watch.cancel();
    let mut known = [Source::new(channel, lee.id(), jo.id())];
    assert_eq!(watch.poll(&network, &lee, &mut known)?.added, 1);
    let renewal = jo.sign(topic.record(
        jo.id(),
        channel.address()?,
        Some(pin.digest),
        2,
        now,
        now + 3600,
    )?)?;
    retry.announce(&network, &jo, &renewal, |_| Ok(()))?;
    use trust_network::activity::{
        Capture, Category, Detail, Direction, Operation, Recipient, Source as Origin,
    };
    let capture = Capture::new(Origin::Desktop, 256);
    let trace = capture.action(
        None,
        Operation::ObserveChannel,
        Some(network.issuer.id),
        Some(lee.id()),
    );
    let repeat = watch.poll(&network.observed(&trace), &lee, &mut known)?;
    let (snapshot, info) = capture.inspect();
    let mut lifetime = vec![];
    let mut statements = 0;
    for event in snapshot.events.iter().filter(|e| {
        e.recipient == Recipient::Directory(discovery.id) && e.operation == Operation::Poll
    }) {
        assert_eq!(event.public_event_schema(), Some("directory/topic-page/1"));
        match event.detail {
            Detail::Subscription { running } => lifetime.push((event.attempt, running)),
            Detail::Access {
                direction: Direction::In,
                category: Category::Statement,
            } => {
                statements += 1;
                let timing = &info[&event.attempt.unwrap()];
                assert!(
                    timing.sent_bytes.is_some()
                        && timing.received_bytes.is_some()
                        && timing.verified_after.is_some()
                );
            }
            _ => (),
        }
    }
    assert_eq!(statements, 1);
    assert_eq!(lifetime.len(), 2);
    assert!(lifetime[0].1 && !lifetime[1].1 && lifetime[0].0 == lifetime[1].0);
    assert!(!String::from_utf8(snapshot.encode()?)?.contains(&serde_json::to_string(&topic.name)?));
    assert!(!repeat.snapshot && repeat.added == 0 && repeat.unrelated.is_empty());
    let false_hint = jo.sign(topic.record(
        jo.id(),
        channel.address()?,
        Some(Address::of(b"not an event")),
        3,
        now,
        now + 3600,
    )?)?;
    network
        .directory(&jo, discovery)?
        .announce(topic, &false_hint)?;
    let ignored = watch.poll(&network, &lee, &mut known)?;
    assert!(ignored.unrelated.contains(&jo.id()) && ignored.added == 0);
    assert_eq!(source.refresh(&network, &lee)?, 0);
    let name = id.to_string();
    let author = jo.id().to_string();
    let hide = ["channel", "manage", &name, "1", "hide", &author, "1"];
    assert_eq!(tn(root, &hide)?["revision"], 2);
    let Reply::Opened { definition, .. } = call(Action::Open { key: None })? else {
        anyhow::bail!("missing decision")
    };
    assert_eq!(definition.body.hidden, vec![pin]);
    let rotate = ["channel", "manage", &name, "2", "rotate", "--content"];
    assert_eq!(tn(root, &rotate)?["revision"], 4);
    let Reply::Opened {
        definition: next, ..
    } = call(Action::Open { key: None })?
    else {
        anyhow::bail!("no access after rotation")
    };
    assert_ne!(next.body.key, definition.body.key);
    assert_eq!(next.body.topic, definition.body.topic);
    // Losing discovery leaves the operator in a recoverable frozen state.
    drop(node);
    let remove = ["channel", "manage", &name, "4", "remove", &author];
    crate::tn::denied(root, &remove)?;
    assert!(call(Action::Open { key: None }).is_err());
    let (_node, _) = service(root, "discovery", "directory", &[])?;
    let receipt = tn(root, &remove)?;
    assert_eq!(receipt["revision"], 6);
    assert_eq!(tn(root, &remove)?, receipt);
    assert!(call(Action::Open { key: None }).is_err());
    assert!(
        network
            .directory(&jo, discovery)?
            .lookup_topic(topic, channel.address()?, None)
            .is_err()
    );
    let Reply::Topic { topic: changed, .. } = network.channel_request(
        &lee,
        None,
        &Request {
            channel,
            action: Action::Observe,
        },
    )?
    else {
        anyhow::bail!("remaining member lost topic")
    };
    assert_ne!(topic.name, changed);
    assert_eq!(
        tn(
            root,
            &[
                "channel",
                "manage",
                &name,
                "6",
                "appoint",
                &lee.id().to_string()
            ]
        )?["revision"],
        7
    );
    assert_eq!(
        tn(root, &["channel", "manage", &name, "7", "retire"])?["revision"],
        8
    );
    Ok(())
}
