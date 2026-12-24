//! One private assignment and one restricted circuit for each operation.
use super::{
    Authority, Category, ConnectionMethod, Direction, Operation, Recipient, Scope, assignment,
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Signer};
use protocol::{
    channel::{Action, Channel, Definition, EVENT, Event, MAX_ATTACHMENT, Reply, Request, Status},
    profiles,
    resolution::Assignment,
    resources::{MAX_PAGE, Stored},
};

impl Authority {
    /// Check the private assignment afresh, including on a retry after handoff.
    /// Part replies are slices. Verify the entire attachment against the signed
    /// event with Event::attachment before releasing the plaintext.
    pub fn channel_request(
        &self,
        actor: &impl Signer,
        expected: Option<Credential>,
        request: &Request,
    ) -> Result<Reply> {
        ensure!(
            request.channel.network == self.issuer,
            "wrong channel network"
        );
        let policy = self.policy()?;
        ensure!(
            matches!(policy, crate::Policy::Local(_)),
            "local IDS required"
        );
        let limit = request.limit()?;
        let permission = request.permission();
        let operation =
            Operation::channel(permission.name()).context("unknown channel operation")?;
        let collection = request.collection()?;
        let (_, resolution) = self.limited_lookup(actor, collection, |_, _, _| Ok(()))?;
        let current = assignment(&resolution.body, expected)?;
        let provider = current.locator.ids;
        if request.source().is_none() {
            ensure!(
                resolution.body.credential == self.issuer && current.revision == 1,
                "wrong control assignment"
            );
        }
        let (outgoing, incoming) = check_request(request, actor.credential(), provider)?;
        let method = ConnectionMethod::decode(&current.locator.access_point)?;
        let profile = profiles::CHANNEL;
        let scope = Scope::Collection(collection.collection);
        let mut circuit =
            self.introduce(actor, provider, profile, Some((&limit, scope)), || {
                policy.open(provider, profile, &method, self.delivery)
            })?;
        let attempt = self
            .trace
            .attempt(operation, Recipient::Channel(provider.id), scope);
        crate::checked(&attempt, || {
            let reply = circuit.call_with_dispatch(permission.pattern(), request, || {
                attempt.sent(Direction::Out, outgoing);
            })?;
            check_reply(request, current, &reply)?;
            attempt.access(Direction::In, incoming);
            Ok(reply)
        })
    }
}

fn check_definition(
    channel: Channel,
    provider: Credential,
    signed: &Signed<Definition>,
) -> Result<()> {
    signed.verify(channel.network)?;
    let d = &signed.body;
    ensure!(
        d.channel == channel && d.provider == provider && d.revision > 0,
        "unrelated channel definition"
    );
    Ok(())
}

fn check_request(
    request: &Request,
    actor: Credential,
    provider: Credential,
) -> Result<(Category, Category)> {
    use Category::*;
    Ok(match &request.action {
        Action::Revise {
            definition,
            secrets,
        } => {
            check_definition(request.channel, provider, definition)?;
            ensure!(definition.body.actor == actor.id, "wrong channel editor");
            if let Some(s) = secrets {
                s.check(&definition.body)?;
            }
            (Statement, Receipt)
        }
        Action::Store { record, .. } | Action::Append(record) => {
            record.verify(actor)?;
            let event = Event::decode(record)?;
            ensure!(
                event.header.channel == request.channel,
                "wrong channel event"
            );
            if let Action::Store { offset, bytes, .. } = &request.action {
                let payload = event.header.attachment.context("missing attachment")?;
                ensure!(
                    payload.part(*offset)? == bytes.len(),
                    "wrong attachment slice"
                );
                (Block, Receipt)
            } else {
                (Record, Receipt)
            }
        }
        Action::Page { author, after } | Action::Follow { author, after } => {
            ensure!(
                after.is_none_or(|pin| pin.author == *author),
                "unrelated channel cursor"
            );
            (
                Identifier,
                if matches!(request.action, Action::Page { .. }) {
                    Record
                } else {
                    Metadata
                },
            )
        }
        Action::Part { .. } => (Identifier, Block),
        Action::Check { .. } | Action::Open { .. } | Action::Observe => (Identifier, Statement),
    })
}

fn verified_sequence(
    channel: Channel,
    author: Id,
    current: &Assignment,
    stored: &Stored,
) -> Result<u64> {
    let header = Event::decode(&stored.record)?.header;
    ensure!(
        header.channel == channel && header.author == author,
        "wrong channel source"
    );
    stored.verify_at(channel.network, current, header.item()?, EVENT)?;
    Ok(header.sequence)
}

fn check_reply(request: &Request, current: &Assignment, reply: &Reply) -> Result<()> {
    let channel = request.channel;
    let provider = current.locator.ids;
    let matches = match (&request.action, reply) {
        (Action::Revise { definition, .. }, Reply::Revised(reference)) => {
            definition.reference()? == *reference
        }
        (Action::Open { key: selected }, Reply::Opened { definition, key }) => {
            check_definition(channel, provider, definition)?;
            let d = &definition.body;
            d.key == Address::of(key)
                && selected.map_or(d.status == Status::Active, |hash| hash == d.key)
        }
        (Action::Observe, Reply::Topic { definition, topic }) => {
            check_definition(channel, provider, definition)?;
            definition.body.status == Status::Active
                && definition.body.topic == Address::of(topic.as_bytes())
        }
        (Action::Check { .. }, Reply::Checked(definition)) => {
            check_definition(channel, provider, definition)?;
            definition.body.status == Status::Active
        }
        (Action::Store { .. }, Reply::Staged) => true,
        (Action::Append(record), Reply::Accepted(stored)) => {
            verified_sequence(channel, record.issuer.id, current, stored)?;
            stored.record == **record
        }
        (Action::Page { author, after }, Reply::Page(page)) => {
            ensure!(page.len() <= MAX_PAGE, "oversized channel page");
            let mut last = after.is_none().then_some(0u64);
            for stored in page {
                let sequence = verified_sequence(channel, *author, current, stored)?;
                ensure!(
                    last.is_none_or(|n| n.checked_add(1) == Some(sequence)),
                    "channel sequence gap"
                );
                if let Some(cursor) = after {
                    ensure!(
                        Event::pin(&stored.record)? != *cursor,
                        "repeated channel cursor"
                    );
                }
                last = Some(sequence);
            }
            true
        }
        (
            Action::Part { offset, .. },
            Reply::Part {
                payload,
                offset: start,
                bytes,
            },
        ) => {
            start == offset
                && (40..=MAX_ATTACHMENT).contains(&payload.length)
                && payload.part(*start)? == bytes.len()
        }
        (Action::Follow { author, after }, Reply::Changed(pin)) => {
            pin.is_none_or(|value| value.author == *author && Some(value) != *after)
        }
        _ => false,
    };
    ensure!(matches, "unrelated channel reply");
    Ok(())
}

#[cfg(test)]
mod tests;
