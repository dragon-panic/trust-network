//! A task can ask for two restricted introductions in order. The signing
//! agent checks what is signed. Only the host and service see the limit.
use crate::{
    personas::Approval,
    policy::{Operation, Target},
    sign::Session,
};
use anyhow::{Context, Result, ensure};
use std::{os::fd::AsRawFd, os::unix::net::UnixStream};
use trust_network::{
    Address, Connect, Id, Statement,
    agent::{
        Key, Reply, Request,
        task::{ReadTask, Task},
    },
    profiles,
    resources::Record,
};

#[derive(Clone, Copy)]
pub struct Bound {
    parent: Option<Id>,
    next: Step,
}

#[derive(Clone, Copy)]
enum Step {
    Lookup(Task),
    Provider(Task),
    Edit(Address),
    Done,
}

impl Step {
    fn advance(self, request: &Request) -> Result<Self> {
        match request {
            Request::Check { .. } => Ok(self),
            Request::SignAs { schema, body, .. } => match self {
                Self::Lookup(task) | Self::Provider(task) => {
                    ensure!(schema == Connect::SCHEMA, "expected an introduction");
                    let opening: Connect = serde_json::from_str(body)?;
                    let route = route(task);
                    ensure!(
                        opening.network == route.issuer
                            && opening.profile == protocol::RESTRICTED_PROFILE,
                        "expected restricted introduction on the selected network"
                    );
                    if matches!(self, Self::Lookup(_)) {
                        ensure!(
                            opening.service_profile == profiles::IRS
                                && opening.service == route.issuer,
                            "wrong lookup service"
                        );
                        Ok(Self::Provider(task))
                    } else {
                        ensure!(
                            opening.service_profile == profiles::IDS
                                && route.provider.is_none_or(|ids| opening.service == ids),
                            "wrong data service"
                        );
                        Ok(match task {
                            Task::Read(_) => Self::Done,
                            Task::Edit { record, .. } => Self::Edit(record),
                        })
                    }
                }
                Self::Edit(record) => {
                    ensure!(
                        schema == Record::SCHEMA && Address::of(body.as_bytes()) == record,
                        "wrong edit"
                    );
                    Ok(Self::Done)
                }
                Self::Done => anyhow::bail!("task complete"),
            },
            _ => anyhow::bail!("not available on a task connection"),
        }
    }
}

fn route(task: Task) -> ReadTask {
    match task {
        Task::Read(route) | Task::Edit { route, .. } => route,
    }
}

// The agent handles one request at a time. A persona may have disconnected
// since the event loop last polled it, including during a console prompt.
fn require_connected(parent: &UnixStream) -> Result<()> {
    let mut fd = libc::pollfd {
        fd: parent.as_raw_fd(),
        events: libc::POLLRDHUP,
        revents: 0,
    };
    // SAFETY: fd is initialized and the borrowed stream stays open. A queued
    // parent request is harmless. Any hangup or poll error ends task access.
    ensure!(unsafe { libc::poll(&mut fd, 1, 0) } == 0, "persona closed");
    Ok(())
}

impl Session<'_> {
    pub(crate) fn check_task_parent(&self) -> Result<()> {
        let Some(parent) = self.approval.as_ref().and_then(|a| a.task?.parent) else {
            return Ok(());
        };
        let (stream, _) = self
            .clients
            .iter()
            .find(|(_, a)| {
                a.application == self.app.name
                    && a.task.is_none()
                    && a.signer.as_ref().is_some_and(|(id, _)| *id == parent)
            })
            .context("persona closed")?;
        require_connected(stream)
    }

    pub fn dispatch(&mut self, request: Request) -> Result<Reply> {
        let Some(bound) = self.approval.as_ref().and_then(|a| a.task) else {
            return self.typed(request);
        };
        self.check_task_parent()?;
        let next = bound.next.advance(&request)?;
        // Verify the connection's own handle, canonical bytes, operator policy,
        // key and any required confirmation before consuming a step.
        let reply = self.typed(request)?;
        // An external signer can also take time. Withhold a late reply.
        self.check_task_parent()?;
        self.approval.as_mut().context("missing task")?.task = Some(Bound { next, ..bound });
        Ok(reply)
    }

    fn allow_route(&self, key: &Key, route: ReadTask) -> Result<()> {
        for service in [Some(route.issuer), route.provider].into_iter().flatten() {
            ensure!(
                self.app.allows(
                    Operation::Connect,
                    &key.identity,
                    &key.name,
                    &Target {
                        issuer: Some(route.issuer),
                        service: Some(service),
                        ..Default::default()
                    }
                ),
                "forbidden destination"
            );
        }
        Ok(())
    }

    pub fn prepare_task(&mut self, handle: Id, task: Task) -> Result<Reply> {
        let key = self.selected(handle)?;
        self.check_issuer(route(task).issuer)?;
        self.allow_route(&key, route(task))?;
        let ticket = Id::new()?;
        self.approval.as_mut().context("missing persona")?.pending = Some((ticket, task));
        Ok(Reply::TaskTicket(ticket))
    }

    pub fn activate_task(&mut self, ticket: Id) -> Result<Reply> {
        ensure!(
            !self.app.manager && self.approval.is_none(),
            "fresh task connection required"
        );
        let (stream, persona) = self
            .clients
            .iter_mut()
            .find(|(_, a)| {
                a.application == self.app.name
                    && a.task.is_none()
                    && a.pending.is_some_and(|(id, _)| id == ticket)
            })
            .context("unknown task ticket")?;
        require_connected(stream)?;
        let (_, task) = persona.pending.take().context("no task")?;
        let (parent, key) = persona.signer.clone().context("missing persona")?;
        let network = persona.network;
        self.bind_task(Some(parent), network, key, task)
    }

    pub fn manager_read_task(&mut self, key: Key, route: ReadTask) -> Result<Reply> {
        ensure!(
            self.app.manager && self.approval.is_none() && self.keys().contains(&key),
            "manager key required"
        );
        self.allow_route(&key, route)?;
        self.bind_task(None, Some(route.issuer), key, Task::Read(route))
    }

    fn bind_task(
        &mut self,
        parent: Option<Id>,
        network: Option<trust_network::Credential>,
        key: Key,
        task: Task,
    ) -> Result<Reply> {
        let handle = Id::new()?;
        let credential = key.credential;
        *self.approval = Some(Approval {
            application: self.app.name.clone(),
            network,
            subject: credential.id,
            signer: Some((handle, key)),
            pending: None,
            task: Some(Bound {
                parent,
                next: Step::Lookup(task),
            }),
        });
        Ok(Reply::Ready { credential, handle })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{
        Wallet,
        resources::{Collection, Content},
    };

    #[test]
    fn task_requires_restricted_introductions_and_only_the_original_edit() -> Result<()> {
        let issuer = Wallet::new()?.credential();
        let provider = Wallet::new()?.credential();
        let route = ReadTask {
            issuer,
            provider: Some(provider),
        };
        let handle = Id::new()?;
        let request = |schema: &str, body: String| Request::SignAs {
            handle,
            schema: schema.into(),
            body,
        };
        let introduction =
            |connect: &Connect| request(Connect::SCHEMA, serde_json::to_string(connect).unwrap());
        let lookup = Connect {
            profile: protocol::RESTRICTED_PROFILE.into(),
            service_profile: profiles::IRS.into(),
            network: issuer,
            service: issuer,
            recipient: [2; 32],
        };
        let data = Connect {
            service_profile: profiles::IDS.into(),
            service: provider,
            ..lookup.clone()
        };
        let record = Record {
            item: Collection::named(Id::new()?, "notes").item(Address::of(b"Friday")),
            schema: "personal/note/1".into(),
            revision: 2,
            content: Content::Value(b"garden".to_vec()),
        };
        let edit = Task::Edit {
            route,
            record: Address::of(&serde_json::to_vec(&record)?),
        };
        let signature = request(Record::SCHEMA, serde_json::to_string(&record)?);
        for task in [Task::Read(route), edit] {
            let first = Step::Lookup(task);
            for attempt in [
                Request::Applications,
                Request::List,
                Request::Lock,
                Request::PrepareTask {
                    handle,
                    task: Box::new(edit),
                },
                introduction(&data),
                introduction(&Connect {
                    profile: protocol::PROFILE.into(),
                    ..lookup.clone()
                }),
                introduction(&Connect {
                    network: provider,
                    ..lookup.clone()
                }),
                introduction(&Connect {
                    service: provider,
                    ..lookup.clone()
                }),
            ] {
                assert!(first.advance(&attempt).is_err());
            }
            let second = first.advance(&introduction(&lookup))?;
            assert!(second.advance(&introduction(&lookup)).is_err());
            assert!(second.advance(&signature).is_err());
            assert!(
                second
                    .advance(&introduction(&Connect {
                        service: issuer,
                        ..data.clone()
                    }))
                    .is_err()
            );
            let last = second.advance(&introduction(&data))?;
            assert!(last.advance(&introduction(&data)).is_err());
            let completed = match task {
                Task::Read(_) => {
                    assert!(last.advance(&signature).is_err());
                    last
                }
                Task::Edit { .. } => {
                    let changed = Record {
                        content: Content::Value(b"altered".to_vec()),
                        ..record.clone()
                    };
                    assert!(
                        last.advance(&request(Record::SCHEMA, serde_json::to_string(&changed)?))
                            .is_err()
                    );
                    last.advance(&signature)?
                }
            };
            assert!(completed.advance(&signature).is_err());
            assert!(completed.advance(&Request::Check { handle }).is_ok());
        }
        Ok(())
    }
}
