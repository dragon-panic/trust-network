use anyhow::{Result, ensure};
use clap::Subcommand;
use crypto::{Address, Id, Signed};
use protocol::authorization::{Grant, Revoke, Rights};
use protocol::resources::{Definition, MAX_PAGE, Query, Stored, Target};
use service_host::Network;
use std::path::PathBuf;
use trust_tests::media::{
    Edition,
    watchlist::{self, Entry},
};

#[derive(Subcommand)]
pub enum Action {
    /// Save a publisher-signed edition or edit its note at a known revision.
    Save {
        edition: PathBuf,
        #[arg(long, default_value = "mira")]
        publisher: String,
        #[arg(long)]
        note: Option<String>,
        #[arg(long, default_value_t = 0)]
        expected: u64,
    },
    /// Give a lab participant read access to one entry through this Unix second.
    Share {
        edition: Address,
        reader: String,
        through: u64,
    },
    /// End a grant using the reference printed by share.
    Withdraw { grant: Address },
    /// Open one verified entry by signed edition reference.
    Open { edition: Address },
    /// Print one bounded page in edition reference order.
    List {
        #[arg(long, default_value_t = MAX_PAGE)]
        limit: usize,
        #[arg(long)]
        after: Option<Address>,
    },
    /// Sign a removal at the next revision.
    Remove {
        edition: Address,
        #[arg(long)]
        expected: u64,
    },
}

fn display(stored: &Stored) -> Result<()> {
    let entry = Entry::decode(stored)?;
    println!(
        "{} {} {}",
        entry.edition,
        stored.record.body.revision,
        serde_json::to_string(&entry)?
    );
    Ok(())
}

impl Action {
    pub fn run(self, lab: &Network, actor: &str) -> Result<()> {
        let owner = lab.wallet(actor)?;
        let collection = watchlist::collection(owner.id());
        let placement = lab
            .directory()?
            .placement(owner.id(), collection.collection)?;
        let provider = lab.wallet("ids")?;
        ensure!(
            placement.locator.ids == provider.credential()
                && placement.locator.access_point == "local",
            "watchlist is not hosted by the local IDS"
        );
        lab.session(&owner, &provider, "ids/2", |circuit| {
            let mut client = service_host::resource_client(lab, &provider, circuit)?;
            match self {
                Self::Save {
                    edition,
                    publisher,
                    note,
                    expected,
                } => {
                    let edition: Signed<Edition> = store::load(&edition)?;
                    let pin = lab.attachment.role(&publisher)?;
                    let entry = Entry::new(&edition, lab.directory()?.credential(pin.id)?, note)?;
                    edition.body.validate()?;
                    let record = entry.sign(&owner, expected)?;
                    client.define(Definition {
                        metadata: protocol::resources::Metadata {
                            name: "watchlist".into(),
                            ..Default::default()
                        },
                        collection,
                        schemas: vec![Entry::SCHEMA.into()],
                    })?;
                    let exact = client.submit(placement.revision, record)?;
                    println!("{}", exact.item.key);
                }
                Self::Share {
                    edition,
                    reader,
                    through,
                } => {
                    let item = collection.item(edition);
                    Entry::decode(&client.read(item, Entry::SCHEMA)?)?;
                    let target = Target::Item(item);
                    let grant = owner.sign(Grant {
                        issuance: Id::new()?,
                        network: lab.attachment.role("network")?,
                        subject: lab.attachment.role(&reader)?.id.into(),
                        service: provider.id(),
                        profile: "ids/2".into(),
                        scope: target.scope()?,
                        rights: Rights::Direct(vec![target.read()]),
                        through,
                    })?;
                    println!("{}", client.grant(target, grant)?);
                }
                Self::Withdraw { grant } => {
                    let receipt = client.withdraw(collection, owner.sign(Revoke { grant })?)?;
                    println!("{}", serde_json::to_string(&receipt)?);
                }
                Self::Open { edition } => {
                    display(&client.read(collection.item(edition), Entry::SCHEMA)?)?
                }
                Self::List { limit, after } => {
                    let page = client.list(Query {
                        linked_to: None,
                        collection,
                        schema: Some(Entry::SCHEMA.into()),
                        after,
                        limit,
                    })?;
                    for stored in &page.records {
                        display(stored)?;
                    }
                    if let Some(next) = page.next {
                        eprintln!("Continue with --after {next}");
                    }
                }
                Self::Remove { edition, expected } => {
                    let exact = client.submit(
                        placement.revision,
                        watchlist::remove(&owner, edition, expected)?,
                    )?;
                    println!("{}", exact.digest);
                }
            }
            Ok(())
        })
    }
}
