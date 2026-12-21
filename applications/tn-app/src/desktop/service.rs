//! Disposable personal-network trial. Only this adapter holds the agent address,
//! exact IDS pins and recognition network. Guests receive instance-local tokens.
use super::{Context, library::Revision, policy::Principal};
use anyhow::{Context as _, Result, ensure};
use serde::Deserialize;
use serde_json::json;
use std::{fs, path::Path};
use trust_network::{
    Address, Authority, Credential, Id, Signer,
    agent::{Agent, AgentSigner},
    publications::{self, Document},
    resources::{Collection, Content, Exact, Link, Record, address::ResourceAddress},
};

pub const SIGNING: Context = Context {
    place: 0,
    persona: 1,
};
const NOTE: &str = "personal/note/1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    network: String,
    nightingale: String,
    dragon: String,
    note_key: String,
    recording: String,
    hall: String,
    private_photo: String,
    expected: u64,
    #[serde(default)]
    drop_edition_reply: bool,
}

pub struct Service {
    network: Authority,
    agent: Agent,
    author: Credential,
    note_key: Address,
    note: Option<Exact>,
    media: [Exact; 3],
    expected: u64,
    drop_edition_reply: bool,
    published: bool,
    pending: Option<Exact>,
}

impl Service {
    pub fn open(path: &Path) -> Result<Self> {
        let home = std::env::var_os("TN_HOME").context("missing trial home")?;
        let home = Path::new(&home);
        let config: Config = serde_json::from_slice(&crate::release::read(path)?)?;
        let network: Authority = serde_json::from_slice(&fs::read(home.join("networks/home"))?)?;
        ensure!(
            network.issuer.id == config.network.parse::<Id>()?,
            "network changed"
        );
        let agent = Agent::new(home.join("agent.sock"));
        let author = agent.select("nightingale", "initial")?.credential();
        ensure!(
            author.id == config.nightingale.parse::<Id>()?
                && network.resolve(author.id)?.credential == author,
            "unexpected credential"
        );
        let pin = |uri: &str, owner: Id, schema: &str| -> Result<Exact> {
            let address: ResourceAddress = uri.parse()?;
            ensure!(
                address.network == Some(network.issuer.id),
                "foreign network"
            );
            let Link::Revision(exact) = address.link else {
                anyhow::bail!("expected exact reference")
            };
            ensure!(
                exact.item.collection.subject == owner
                    && exact.schema == schema
                    && exact.revision > 0,
                "unexpected source"
            );
            Ok(exact)
        };
        let media = [
            pin(&config.recording, author.id, "personal/recording/1")?,
            pin(&config.hall, author.id, "personal/photo/1")?,
            pin(
                &config.private_photo,
                config.dragon.parse()?,
                "personal/photo/1",
            )?,
        ];
        ensure!(
            media[2].item.collection.subject != author.id,
            "expected separate picture owner"
        );
        Ok(Self {
            network,
            agent,
            author,
            note_key: config.note_key.parse()?,
            note: None,
            media,
            expected: config.expected,
            drop_edition_reply: config.drop_edition_reply,
            published: false,
            pending: None,
        })
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn key(&self) -> String {
        self.note_key.to_string()
    }
    pub fn principal(&self) -> Principal {
        Principal {
            network: *Address::of(&serde_json::to_vec(&self.network.issuer).unwrap()).as_bytes(),
            subject: serde_json::from_value(json!(self.author.id)).unwrap(),
        }
    }

    fn signer(&self) -> Result<AgentSigner> {
        let signer = self.agent.select("nightingale", "initial")?;
        ensure!(
            signer.credential() == self.author
                && self.network.resolve(self.author.id)?.credential == self.author,
            "credential changed"
        );
        Ok(signer)
    }

    fn uri(&self, exact: &Exact) -> String {
        ResourceAddress {
            network: Some(self.network.issuer.id),
            link: Link::Revision(exact.clone()),
        }
        .to_string()
    }

    fn submit(&mut self, record: Record, drop_reply: bool) -> Result<Exact> {
        ensure!(self.pending.is_none(), "reconcile pending operation first");
        let signer = self.signer()?;
        let mut route = self
            .network
            .open_collection(&signer, record.item.collection)?;
        let assignment = route.revision();
        let mut client = route.client();
        client
            .describe(record.item.collection)?
            .context("missing collection")?
            .check_record(&record)?;
        let signed = signer.sign(record)?;
        let pin = Record::verify(&signed, self.author, signed.body.item, &signed.body.schema)?;
        self.pending = Some(pin.clone());
        let reply = client.submit(assignment, signed);
        drop(client);
        drop(route);
        if !drop_reply && reply.as_ref().is_ok_and(|accepted| accepted == &pin) {
            self.pending = None;
            return Ok(pin);
        }
        // A successful read must match the original signature, even for a lost reply.
        self.recover()
    }

    pub fn recover(&mut self) -> Result<Exact> {
        let pin = self.pending.as_ref().context("no pending record")?;
        let signer = self.signer()?;
        let stored = self
            .network
            .open_collection(&signer, pin.item.collection)?
            .client()
            .read(pin.item, &pin.schema)?;
        pin.verify(&stored.record, self.author)?;
        let pin = self.pending.take().unwrap();
        if pin.schema == NOTE {
            self.note = Some(pin.clone());
        } else {
            self.published = true;
        }
        Ok(pin)
    }

    pub fn write(&mut self, previous: u64, value: &str) -> Result<()> {
        ensure!(
            self.note.as_ref().map_or(0, |p| p.revision) == previous,
            "revision changed"
        );
        let item = Collection::named(self.author.id, "notes").item(self.note_key);
        let record = Record {
            item,
            schema: NOTE.into(),
            revision: previous + 1,
            content: Content::Value(value.as_bytes().to_vec()),
        };
        self.note = Some(self.submit(record, false)?);
        Ok(())
    }

    pub fn read(&self, revision: &Revision) -> Result<String> {
        let pin = self.target(revision)?;
        ensure!(pin.schema == NOTE, "not a text note");
        let signer = self.signer()?;
        let stored = self
            .network
            .open_collection(&signer, pin.item.collection)?
            .client()
            .read(pin.item, NOTE)?;
        pin.verify(&stored.record, self.author)?;
        let Content::Value(value) = &stored.record.body.content else {
            anyhow::bail!("expected inline note")
        };
        Ok(String::from_utf8(value.clone())?)
    }

    pub fn media(&self, index: usize) -> Revision {
        let pin = &self.media[index];
        Revision {
            owner: if index == 2 {
                Context::default()
            } else {
                SIGNING
            },
            id: index as u64 + 101,
            version: pin.revision,
            schema: if index == 0 {
                "audio/ogg"
            } else {
                "image/jpeg"
            }
            .into(),
        }
    }

    fn target(&self, r: &Revision) -> Result<&Exact> {
        let pin = match r.id {
            3 if r.owner == SIGNING && r.schema == "text/plain" => {
                self.note.as_ref().context("no accepted note")?
            }
            101..=103 if self.media(r.id as usize - 101) == *r => &self.media[r.id as usize - 101],
            _ => anyhow::bail!("unbound reference"),
        };
        ensure!(r.version == pin.revision, "expired revision");
        Ok(pin)
    }

    pub fn describe(&self) -> Vec<String> {
        vec![
            format!("Network {}", self.network.issuer.id),
            format!("Nightingale {}", self.author.id),
        ]
    }

    pub fn preview(&self, title: &str, items: &[Revision; 3]) -> Result<(Record, Vec<String>)> {
        ensure!(
            !self.published && self.pending.is_none() && title == "Friday at the Village Hall",
            "unsupported publication"
        );
        let network = self.network.issuer.id;
        let address = publications::home(network, self.author.id);
        let mut references = vec![];
        let mut rows = self.describe();
        rows.extend([
            title.to_owned(),
            format!(
                "Home r{} -> r{}",
                self.expected,
                self.expected.checked_add(1).context("revision")?
            ),
            "Audience: IDS readers. Public release separate.".into(),
            "Club program needs separate curation.".into(),
            address.to_string(),
        ]);
        for (name, r) in ["invitation", "recording", "photograph"]
            .into_iter()
            .zip(items)
        {
            let uri = self.uri(self.target(r)?);
            rows.push(format!("{name} {uri}"));
            references.push(json!({"name":name,"address":uri}));
        }
        let doc: Document = serde_json::from_value(json!({"title":title,"form":"feed","entries":[
            {"id":"friday","title":title,"references":references}
        ]}))?;
        let draft = doc.prepare(network, address.link.item(), self.expected)?;
        ensure!(draft.stream.is_none(), "unexpected stream");
        Ok((draft.record, rows))
    }

    pub fn publish(&mut self, record: Record) -> Result<bool> {
        ensure!(
            !self.published
                && record.schema == publications::SCHEMA
                && record.item
                    == publications::home(self.network.issuer.id, self.author.id)
                        .link
                        .item(),
            "unsupported signing target"
        );
        let lost = self.drop_edition_reply;
        self.submit(record, lost)?;
        self.published = true;
        Ok(lost)
    }
}
