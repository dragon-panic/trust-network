use super::{
    World, binary,
    personal_network::{Node, launch},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Authority, Credential, Id, Signed, Wallet,
    directory::{
        Record,
        topic::{Access, Topic},
    },
    local_operator::{self, Request},
    resolution::Registration,
};

pub struct Trial {
    first: Option<Node>,
    second: Option<Node>,
    local: Credential,
    peered: Credential,
    network: Authority,
    reader: Wallet,
    author: Wallet,
    topic: Option<(Topic, Address, Address)>,
    publication: Signed<Record>,
}

fn start(root: &Path, name: &str, peers: &[Id]) -> Result<(Node, Credential)> {
    service(root, name, "directory", peers)
}

pub(super) fn service(
    root: &Path,
    name: &str,
    role: &str,
    peers: &[Id],
) -> Result<(Node, Credential)> {
    configured_service(root, name, role, peers, None)
}

pub(super) fn configured_service(
    root: &Path,
    name: &str,
    role: &str,
    peers: &[Id],
    policy: Option<&Path>,
) -> Result<(Node, Credential)> {
    let mut command = Command::new(binary("tn-node"));
    command
        .current_dir(root)
        .args(["--home", name, role, "--network", "client/networks/home"])
        .env("TN_COUNTERS", root.join(format!("{name}.traffic")));
    for peer in peers {
        command.arg("--peer").arg(peer.to_string());
    }
    if let Some(path) = policy {
        command.arg("--distribution").arg(path);
    }
    let mut node = Node(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut line = String::new();
    BufReader::new(node.0.stdout.take().unwrap()).read_line(&mut line)?;
    let ready: serde_json::Value = serde_json::from_str(&line)?;
    assert_eq!(ready["status"], "ready");
    Ok((node, serde_json::from_value(ready["service"].clone())?))
}

pub(super) fn consumer() -> Result<std::path::PathBuf> {
    let path = std::path::PathBuf::from(binary("outside-client"));
    ensure!(
        path.is_file(),
        "missing outside client at {}",
        path.display()
    );
    Ok(path)
}

fn outside(root: &Path, service: Credential) -> Result<()> {
    let binary = consumer()?;
    let counters = || {
        let mut total = [0u64; 3];
        for (index, name) in ["first.traffic", "second.traffic"].iter().enumerate() {
            for line in fs::read_to_string(root.join(name))
                .unwrap_or_default()
                .lines()
            {
                if let Some(value) = line.strip_prefix("operator_bytes records ") {
                    total[index] += value.parse::<u64>().unwrap();
                }
                if line.starts_with("directory_hops find ") {
                    total[2] += 1;
                }
            }
        }
        total
    };
    let prior = counters();
    let start = std::time::Instant::now();
    let output = Command::new(binary)
        .current_dir(root)
        .args([
            "client/operator/network/attachment.json",
            "--directory",
            "reader.json",
            &service.id.to_string(),
        ])
        .output()?;
    ensure!(
        output.status.success(),
        "outside reader failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let elapsed = start.elapsed();
    assert_eq!(output.stdout, b"two independent publishers\n");
    if let Some(path) = std::env::var_os("TN_LOOKUP_REPORT") {
        use std::io::Write;
        let after = counters();
        let row = serde_json::json!({"elapsed_us":elapsed.as_micros(),"first_bytes":after[0]-prior[0],"second_bytes":after[1]-prior[1],"internal_hops":after[2]-prior[2]});
        writeln!(
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?,
            "{row}"
        )?;
    }
    Ok(())
}

#[when("two publishers record opaque values in an independent directory")]
fn publish(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(20))?);
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (first, local) = start(root, "first", &[])?;
    let (second, peered) = start(root, "second", &[local.id])?;
    for provider in [local, peered] {
        assert!(network.public_provider(provider.id).is_err());
    }
    let reader = Wallet::new()?;
    let other = Wallet::new()?;
    fs::write(root.join("reader.json"), serde_json::to_vec(&reader)?)?;
    let id = Id::new()?;
    let mut values = vec![];
    for (actor, bytes) in [(&reader, vec![0, 255, 0]), (&other, vec![])] {
        local_operator::apply(
            &network,
            Request::EnrollService(actor.sign(Registration {
                network: network.issuer.id,
                recovery: network.issuer,
            })?),
        )?;
        local_operator::permit(
            &network,
            trust_network::Id::new()?,
            actor.id(),
            local.id,
            true,
        )?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let signed = actor.sign(Record {
            network: network.issuer.id,
            key: Address::of(b"orchard"),
            id,
            publisher: actor.id(),
            revision: 1,
            issued: now,
            expires: now + 3600,
            value: Some(bytes),
        })?;
        let mut client = network.directory(actor, local)?;
        assert_eq!(client.publish(&signed)?, client.publish(&signed)?);
        values.push(signed);
    }
    outside(root, local)?;
    drop(first);
    let (first, again) = start(root, "first", &[peered.id])?;
    assert_eq!(again, local);
    w.record_directory = Some(Box::new(Trial {
        first: Some(first),
        second: Some(second),
        local,
        peered,
        network,
        reader,
        author: other,
        topic: None,
        publication: values.remove(0),
    }));
    Ok(())
}

#[then("the same outside client reads both values through one provider with no access to its peer")]
fn forward(w: &mut World) -> Result<()> {
    let trial = w.record_directory.as_ref().unwrap();
    let network = &trial.network;
    for (a, b, allow) in [
        (trial.reader.id(), trial.local.id, false),
        (trial.reader.id(), trial.peered.id, true),
        (trial.peered.id, trial.local.id, true),
        (trial.local.id, trial.peered.id, true),
    ] {
        local_operator::permit(network, trust_network::Id::new()?, a, b, allow)?;
    }
    assert!(network.directory(&trial.reader, trial.local).is_err());
    outside(&w.temp.0, trial.peered)?;
    let trace = fs::read_to_string(w.temp.0.join("second.traffic"))?;
    assert_eq!(trace.matches("directory_calls lookup").count(), 1);
    assert_eq!(trace.matches("directory_hops find").count(), 1);
    Ok(())
}

#[then("a withdrawal survives replay and an interrupted lookup is incomplete")]
fn withdraw(w: &mut World) -> Result<()> {
    let trial = w.record_directory.as_mut().unwrap();
    let key = trial.publication.body.key;
    let mut client = trial.network.directory(&trial.reader, trial.peered)?;
    let withdrawal = trial.reader.sign(Record {
        value: None,
        revision: 2,
        ..trial.publication.body.clone()
    })?;
    client.withdraw(&withdrawal)?;
    client.withdraw(&withdrawal)?;
    assert!(client.publish(&trial.publication).is_err());
    assert!(client.publish(&withdrawal).is_err());
    let page = client.lookup(key, None)?;
    assert!(page.complete && page.records.len() == 1);
    assert_eq!(page.records[0].body.value, Some(vec![]));
    let missing = Address::of(b"missing");
    let empty = client.lookup(missing, None)?;
    assert!(empty.complete && empty.records.is_empty());
    drop(trial.first.take());
    assert!(!client.lookup(missing, None)?.complete);
    drop(client);
    drop(trial.second.take());
    assert!(
        trial
            .network
            .directory(&trial.reader, trial.peered)
            .is_err()
    );
    let (_peer, local) = start(&w.temp.0, "first", &[])?;
    local_operator::permit(
        &trial.network,
        trust_network::Id::new()?,
        trial.reader.id(),
        local.id,
        true,
    )?;
    let mut client = trial.network.directory(&trial.reader, local)?;
    assert!(client.publish(&trial.publication).is_err());
    assert_eq!(client.lookup(key, None)?.records, page.records);
    Ok(())
}

fn access(
    t: &Trial,
    topic: Topic,
    provider: Credential,
    actor: &Wallet,
    revision: u64,
    allow: bool,
) -> Result<Signed<Access>> {
    t.author.sign(Access {
        topic,
        provider,
        actor: actor.id(),
        revision,
        announce: allow && actor.id() == t.author.id(),
        observe: allow && actor.id() == t.reader.id(),
        through: if allow { u64::MAX } else { 0 },
    })
}

fn hint(t: &Trial, topic: Topic, channel: Address, revision: u64) -> Result<Signed<Record>> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    t.author.sign(topic.record(
        t.author.id(),
        channel,
        Some(Address::of(&revision.to_be_bytes())),
        revision,
        now,
        now + 3600,
    )?)
}

#[when("the workshop separates announcing from observing a private topic")]
fn private_topic(w: &mut World) -> Result<()> {
    let t = w.record_directory.as_mut().unwrap();
    let topic = Topic {
        network: t.network.issuer,
        owner: t.author.id(),
        name: Address::from_bytes(crypto::random()?),
    };
    let channel = Address::of(b"water");
    let mut owner = t.network.directory(&t.author, t.local)?;
    let mut reader = t.network.directory(&t.reader, t.local)?;
    let first = hint(t, topic, channel, 1)?;
    assert!(owner.announce(topic, &first).is_err());
    for actor in [&t.author, &t.reader] {
        let permission = access(t, topic, t.local, actor, 1, true)?;
        assert_eq!(
            owner.set_topic_access(&permission)?,
            permission.reference()?
        );
    }
    assert!(owner.lookup_topic(topic, channel, None).is_err());
    let unauthorized = t.reader.sign(Record {
        publisher: t.reader.id(),
        id: t.reader.id(),
        ..first.body.clone()
    })?;
    assert!(reader.announce(topic, &unauthorized).is_err());
    let snapshot = reader.lookup_topic(topic, channel, None)?;
    assert!(snapshot.body.records.is_empty());
    let mut watch = reader.watch_topic(topic, channel, snapshot.body.cursor.unwrap())?;
    assert_eq!(
        owner.announce(topic, &first)?,
        owner.announce(topic, &first)?
    );
    assert_eq!(watch.poll()?.body.records, std::slice::from_ref(&first));
    assert_eq!(watch.poll()?.body.records, [first]);
    let cursor = watch.acknowledge()?;
    assert!(watch.poll()?.body.records.is_empty());
    watch.cancel();
    assert!(reader.lookup(topic.key()?, None)?.records.is_empty());
    t.topic = Some((topic, channel, cursor));
    Ok(())
}

#[then("the reader catches a missed change after cancelling and loses the next poll on withdrawal")]
fn topic_restart(w: &mut World) -> Result<()> {
    let t = w.record_directory.as_mut().unwrap();
    let (topic, channel, cursor) = t.topic.unwrap();
    drop(t.first.take());
    let (first, provider) = start(&w.temp.0, "first", &[])?;
    assert_eq!(provider, t.local);
    t.first = Some(first);
    let mut owner = t.network.directory(&t.author, t.local)?;
    let second = hint(t, topic, channel, 2)?;
    owner.announce(topic, &second)?;
    let mut reader = t.network.directory(&t.reader, t.local)?;
    let mut watch = reader.watch_topic(topic, channel, cursor)?;
    assert_eq!(watch.poll()?.body.records, [second]);
    watch.acknowledge()?;
    owner.set_topic_access(&access(t, topic, t.local, &t.reader, 2, false)?)?;
    assert!(
        owner
            .set_topic_access(&access(t, topic, t.local, &t.reader, 1, true)?)
            .is_err()
    );
    assert!(watch.poll().is_err());
    assert!(watch.acknowledge().is_err());
    Ok(())
}

#[then("a replacement Directory reports a gap until the reader refreshes renewed announcements")]
fn replace_topic(w: &mut World) -> Result<()> {
    let t = w.record_directory.as_mut().unwrap();
    drop(t.first.take());
    let (topic, channel, cursor) = t.topic.unwrap();
    for actor in [&t.author, &t.reader] {
        local_operator::permit(&t.network, Id::new()?, actor.id(), t.peered.id, true)?;
    }
    let mut owner = t.network.directory(&t.author, t.peered)?;
    let mut reader = t.network.directory(&t.reader, t.peered)?;
    assert!(reader.lookup_topic(topic, channel, None).is_err());
    for actor in [&t.author, &t.reader] {
        owner.set_topic_access(&access(t, topic, t.peered, actor, 1, true)?)?;
    }
    let mut watch = reader.watch_topic(topic, channel, cursor)?;
    assert!(watch.poll()?.body.cursor.is_none());
    assert!(watch.acknowledge().is_err());
    watch.cancel();
    assert!(
        reader
            .lookup_topic(topic, channel, None)?
            .body
            .records
            .is_empty()
    );
    let renewal = hint(t, topic, channel, 3)?;
    owner.announce(topic, &renewal)?;
    assert_eq!(
        reader.lookup_topic(topic, channel, None)?.body.records,
        [renewal]
    );
    Ok(())
}
