//! The workshop approves a new channel. Each participant independently
//! chooses which source references to retain in their current persona.
use crate::{
    Session,
    local::{Home, Pin, label, load, save},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use trust_network::{
    Id, Signer,
    channel::{Action, Channel, Reply, Request},
    local_operator::{self, Workshop},
};

#[derive(clap::Subcommand)]
pub enum Command {
    /// Ask the workshop operator to create a private group and channel.
    Create {
        name: String,
        #[arg(long)]
        directory: Id,
        /// Other local subject IDs. The current persona is also included.
        #[arg(long = "member")]
        members: Vec<Id>,
        #[arg(long, default_value_t = 30)]
        retention_days: u32,
    },
    /// Verify access and save the supplied source list in this persona.
    Follow {
        id: Id,
        #[arg(long = "author", required = true)]
        authors: Vec<Id>,
    },
    /// Ask the local workshop operator for an exact revisioned decision.
    Manage {
        id: Id,
        expected: u64,
        #[command(subcommand)]
        decision: Decision,
    },
    /// Remove a local shortcut without withdrawing group membership.
    Unfollow { id: Id },
}

#[derive(clap::Subcommand)]
pub enum Decision {
    /// Remove a direct seat, changing both secrets before resuming.
    Remove {
        member: Id,
    },
    /// Replace either secret or both while keeping the same channel ID.
    Rotate {
        #[arg(long)]
        content: bool,
        #[arg(long)]
        topic: bool,
    },
    Appoint {
        instructor: Id,
    },
    /// Select an exact signed post by its author and source sequence.
    Hide {
        author: Id,
        sequence: u64,
        #[arg(long)]
        reveal: bool,
    },
    Retire,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Follow {
    channel: Channel,
    authors: Vec<Id>,
}

pub fn run(home: &Home, ctx: Option<&Pin>, command: Command) -> Result<Value> {
    let session = Session::open(home, ctx)?;
    let network = session.network.issuer;
    let me = session.signer.id();
    let path = home
        .path("channels")
        .join(network.storage_key().to_string())
        .join(format!("{me}.json"));
    let mut follows: Vec<Follow> = if path.try_exists()? {
        load(&path)?
    } else {
        Vec::new()
    };
    ensure!(
        follows.iter().all(|f| f.channel.network == network),
        "channel list belongs to a different network"
    );
    let (channel, mut authors) = match command {
        Command::Create {
            name,
            directory,
            mut members,
            retention_days,
        } => {
            let intent = session.dir.join("channel-creation").join(label(&name)?);
            members.push(me);
            members.sort();
            members.dedup();
            if !intent.try_exists()? {
                save(&intent, &Id::new()?, false)?;
            }
            let proposal = Workshop {
                operation: load(&intent)?,
                title: format!("#{name}"),
                administrator: me,
                members: members.clone(),
                directory,
                retention_days,
            };
            let signed = local_operator::create_channel(&session.network, proposal)?;
            (signed.body.channel, members)
        }
        Command::Follow { id, authors } => (Channel { network, id }, authors),
        Command::Manage {
            id,
            expected,
            decision,
        } => {
            use local_operator::Stewardship as Change;
            let channel = Channel { network, id };
            let action = match decision {
                Decision::Remove { member } => Change::Remove(member),
                Decision::Rotate { content, topic } => Change::Rotate { content, topic },
                Decision::Appoint { instructor } => Change::Appoint(instructor),
                Decision::Retire => Change::Retire,
                Decision::Hide {
                    author,
                    sequence,
                    reveal,
                } => {
                    let mut source = trust_network::channels::Source::new(channel, me, author);
                    source.refresh(&session.network, &session.signer)?;
                    let position = usize::try_from(sequence)?
                        .checked_sub(1)
                        .ok_or_else(|| anyhow::anyhow!("sequence starts at one"))?;
                    let stored = source
                        .entries()
                        .get(position)
                        .ok_or_else(|| anyhow::anyhow!("unknown message"))?;
                    let pin = trust_network::channel::Event::pin(&stored.record)?;
                    if reveal {
                        Change::Reveal(pin)
                    } else {
                        Change::Hide(pin)
                    }
                }
            };
            let signed = local_operator::manage_channel(
                &session.network,
                local_operator::Manage {
                    channel,
                    expected,
                    action,
                },
            )?;
            return Ok(
                json!({"channel":id.to_string(),"revision":signed.body.revision,"status":signed.body.status,"receipt":signed.reference()?.to_string()}),
            );
        }
        Command::Unfollow { id } => {
            follows.retain(|f| f.channel.id != id);
            save(&path, &follows, true)?;
            return Ok(json!({"unfollowed":id.to_string()}));
        }
    };
    authors.sort();
    authors.dedup();
    ensure!(
        !authors.is_empty() && authors.len() <= 128,
        "expected one to 128 sources"
    );
    let Reply::Opened { definition, .. } = session.network.channel_request(
        &session.signer,
        None,
        &Request {
            channel,
            action: Action::Open { key: None },
        },
    )?
    else {
        anyhow::bail!("no channel definition")
    };
    follows.retain(|f| f.channel != channel);
    follows.push(Follow {
        channel,
        authors: authors.clone(),
    });
    save(&path, &follows, true)?;
    Ok(
        json!({"channel":channel.id.to_string(),"network":network.id.to_string(),"title":definition.body.title,"revision":definition.body.revision,
        "authors":authors.iter().map(ToString::to_string).collect::<Vec<_>>(),"groups":definition.body.readers.groups.iter().map(|g|g.id.to_string()).collect::<Vec<_>>() }),
    )
}
