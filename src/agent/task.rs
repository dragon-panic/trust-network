//! A trusted launcher keeps this signer while it prepares one restricted route.
//! The service still enforces the private list of operations on that route.
use super::{Agent, AgentSigner, Persona, Reply, Request, exchange};
use crate::{Address, Credential, Signed, Signer, Statement, activity::Trace, resources::Record};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// The issuer is the trusted IRS. Without a provider pin, the host must verify
/// the fresh IRS assignment before asking the agent to introduce the IDS.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadTask {
    pub issuer: Credential,
    pub provider: Option<Credential>,
}

/// An edit additionally permits one signature on the exact canonical record.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Task {
    Read(ReadTask),
    Edit { route: ReadTask, record: Address },
}

/// One opaque handle on its own connection. Closing the parent persona,
/// changing selection or dropping this signer ends this authority.
pub struct TaskSigner(Persona);

impl TaskSigner {
    fn open(
        agent: &Agent,
        trace: &Trace,
        credential: Credential,
        request: Request,
    ) -> Result<Self> {
        let (stream, handle) = exchange(
            trace,
            || agent.connect(),
            request,
            |reply| {
                let Reply::Ready {
                    credential: actual,
                    handle,
                } = reply
                else {
                    anyhow::bail!("expected a task handle")
                };
                ensure!(actual == credential, "wrong task credential");
                Ok(handle)
            },
        )?;
        Ok(Self(Persona {
            agent: agent.clone(),
            stream: Mutex::new(stream),
            trace: trace.clone(),
            credential,
            handle,
        }))
    }

    /// Check the live handle before delivering the result.
    pub fn check(&self) -> Result<()> {
        self.0.check()
    }
}

impl Signer for TaskSigner {
    fn credential(&self) -> Credential {
        self.0.credential
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        self.0.sign(body)
    }
}

impl AgentSigner {
    /// A manager can request a read task for its selected named key.
    pub fn read_task(&self, route: ReadTask) -> Result<TaskSigner> {
        TaskSigner::open(
            &self.agent,
            &self.agent.trace,
            self.credential(),
            Request::ManagerReadTask {
                key: self.key.clone(),
                route,
            },
        )
    }
}

impl Persona {
    pub fn read_task(&self, route: ReadTask, trace: &Trace) -> Result<TaskSigner> {
        self.task(Task::Read(route), trace)
    }

    pub fn edit_task(&self, route: ReadTask, record: &Record, trace: &Trace) -> Result<TaskSigner> {
        record.validate(self.credential, record.item, &record.schema)?;
        self.task(
            Task::Edit {
                route,
                record: Address::of(&serde_json::to_vec(record)?),
            },
            trace,
        )
    }

    fn task(&self, task: Task, trace: &Trace) -> Result<TaskSigner> {
        // Only the original connection can request a ticket. Serialize the
        // exchange through redemption so two launches cannot replace it.
        let stream = self
            .stream
            .lock()
            .map_err(|_| anyhow::anyhow!("agent connection failed"))?;
        let (_, ticket) = exchange(
            trace,
            || Ok(&*stream),
            Request::PrepareTask {
                handle: self.handle,
                task: Box::new(task),
            },
            |reply| match reply {
                Reply::TaskTicket(ticket) => Ok(ticket),
                _ => anyhow::bail!("expected a task ticket"),
            },
        )?;
        TaskSigner::open(
            &self.agent,
            trace,
            self.credential,
            Request::ActivateTask { ticket },
        )
    }
}
