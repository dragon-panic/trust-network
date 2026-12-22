use crate::catalog::Session;
use anyhow::{Result, ensure};
use clap::Subcommand;
use serde_json::{Value, json};
use trust_network::{
    Id, Signer,
    community::{Client, Seat},
};

#[derive(Subcommand)]
pub enum Command {
    /// Check your seat. Only the club authority can inspect another seat.
    Status { desk: Id, person: Option<Id> },
    /// Replace both permissions for this person. Omit both to remove them.
    Set {
        desk: Id,
        person: Id,
        #[arg(long)]
        expected: u64,
        #[arg(long)]
        reader: bool,
        #[arg(long)]
        editor: bool,
        /// Last included Unix second. Required for an active seat.
        #[arg(long, default_value_t = 0)]
        through: u64,
    },
}

pub fn run(session: Session, command: Command) -> Result<Value> {
    let (desk, person) = match command {
        Command::Status { desk, person } => (desk, person),
        Command::Set { desk, person, .. } => (desk, Some(person)),
    };
    let client = Client::locate(&session.network, &session.signer, desk)?;
    let status = client.status(person)?;
    let club = status.club;
    let revision = status.seat.as_ref().map_or(0, |s| s.body.revision);
    match command {
        Command::Status { .. } => {
            let seat = status.seat.map(|s| Seat::verify(&s, club)).transpose()?;
            Ok(json!({"club":club,"revision":revision,"seat":seat}))
        }
        Command::Set {
            person,
            expected,
            reader,
            editor,
            through,
            ..
        } => {
            ensure!(
                club.authority == session.signer.credential(),
                "club authority required"
            );
            ensure!(
                (reader || editor) == (through != 0),
                "supply --through only for active permissions"
            );
            let seat = Seat {
                club,
                person: session.network.resolve(person)?.credential,
                reader,
                editor,
                through,
            };
            let next = expected
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("revision exhausted"))?;
            let record = seat.record(next)?;
            if revision == next && status.seat.as_ref().is_some_and(|s| s.body == record) {
                return Ok(json!({"revision":next,"recovered":true}));
            }
            ensure!(revision == expected, "seat changed at revision {revision}");
            client.set(session.signer.sign(record)?)?;
            Ok(json!({"revision":next,"recovered":false}))
        }
    }
}
