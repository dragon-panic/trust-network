//! Only the local IDS operator exposes the channel profile.
use super::*;
use identity::{collections::Collections, group::Groups};
use protocol::{
    channel::{Action, Channel, Group, Reply, Request},
    group, profiles,
};

pub(crate) fn channel(
    lab: &Network,
    provider: &Wallet,
    caller: &Caller,
    request: Request,
    limit: usize,
) -> Result<Reply> {
    let authority = lab.authority()?;
    let network = authority.issuer;
    let local = provider.credential();
    ensure!(
        caller.network() == network && request.channel.network == network,
        "wrong channel network"
    );
    let actor = caller.for_capability(
        local,
        profiles::CHANNEL,
        &request.permission(),
        &request.scope()?,
    )?;
    let collections =
        Collections::new(&lab.providers, provider, network).with_revision_limit(limit);
    let resolve = |lookup: &Lookup| authority.private_lookup(provider, lookup);
    // Call a local operator directly. Opening a second session back to the
    // same listener could exhaust its workers while waiting for an answer.
    let member = |group: Group, member| {
        if group.nested {
            ensure!(group.provider == local, "expected a local reader group");
            return Groups::new(&lab.providers, network, local)
                .channel_reader(group.id, member, resolve);
        }
        let query = group::Request::Check {
            group: group.id,
            member,
        };
        let answer = if group.provider == local {
            Groups::new(&lab.providers, network, local).handle(local, query, resolve)?
        } else {
            authority.group(provider, group.provider, &query)?
        };
        let group::Reply::Eligible(answers) = answer else {
            anyhow::bail!("unexpected membership answer")
        };
        ensure!(answers.len() == 1, "wrong group count");
        Ok(answers[0])
    };
    let check = |channel: Channel, actor, author, purpose| {
        let controls = channel.controls();
        let lookup = Lookup::new(controls.subject, Some(controls.collection))?;
        let resolution = resolve(&lookup)?;
        ensure!(resolution.body.credential == network, "wrong workshop");
        let assignment = resolution
            .body
            .assignment
            .context("missing channel controls")?;
        ensure!(
            assignment.revision == 1,
            "channel control handoff unavailable"
        );
        let destination = assignment.locator.ids;
        let query = Request {
            channel,
            action: Action::Check {
                actor,
                author,
                purpose,
            },
        };
        let answer = if destination == local {
            collections.control(local, query, resolve, member)?
        } else {
            authority.channel_request(provider, Some(destination), &query)?
        };
        let Reply::Checked(definition) = answer else {
            anyhow::bail!("unexpected channel decision")
        };
        Ok(*definition)
    };
    collections.channel(actor, request, resolve, member, check)
}
