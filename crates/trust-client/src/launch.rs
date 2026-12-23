//! Trusted parent for one item read. Only the opaque reference crosses the
//! worker boundary. No signer, route or capability to open another channel
//! is stored in the reference.
pub mod delegation;
pub mod subscription;

use crate::{
    Authority,
    activity::{Operation, Rule, Scope, Trace},
    routing::RoutedCollection,
};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signer};
use protocol::{
    authorization::{CircuitLimit, Permission, Scope as Resource},
    resources::{Item, Stored, Target},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Stdout,
    View,
    Task,
}

impl Destination {
    fn operation(self) -> Operation {
        match self {
            Self::Stdout => Operation::Output,
            Self::View => Operation::Render,
            Self::Task => Operation::ReturnTask,
        }
    }

    fn permission(self, instance: Id) -> (Permission, Resource) {
        let (name, kind) = match self {
            Self::Stdout => ("WriteStdout", "Invocation"),
            Self::View => ("Render", "View"),
            Self::Task => ("ReturnTask", "Task"),
        };
        (
            Permission::Command(name.into()),
            Resource::Id(kind.into(), instance),
        )
    }
}

/// The host derives these pins from the admitted release, active identity
/// and local selection. The worker never supplies or edits them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub release: Address,
    pub network: Credential,
    pub actor: Credential,
    pub provider: Option<Credential>,
    pub item: Item,
    pub destination: Destination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reference(Id);

/// Each approval is local to this invocation. Opening requires an exact
/// downstream service and concrete child list, including for the lookup.
#[derive(Clone)]
pub enum Request<'a> {
    Output(Permission, Resource),
    Open {
        service: Credential,
        profile: &'static str,
        limit: &'a CircuitLimit,
    },
    Read(Item),
    Deliver(Destination),
}

impl Request<'_> {
    /// A local policy may pin the whole downstream request. The digest
    /// includes the destination key, the profile and every child scope.
    /// It is neither a bearer credential nor a value sent to the provider.
    pub fn opening(&self) -> Result<Option<(Permission, Resource)>> {
        let Self::Open {
            service,
            profile,
            limit,
        } = self
        else {
            return Ok(None);
        };
        let bytes = serde_json::to_vec(&(
            protocol::profiles::RUNTIME,
            "OpenCircuit",
            service,
            profile,
            limit,
        ))?;
        Ok(Some((
            Permission::Command("OpenCircuit".into()),
            Resource::Reference("DownstreamRequest".into(), Address::of(&bytes)),
        )))
    }
}

impl Selection {
    /// The reviewed recipe for a single read. A host can deny any step.
    /// Only the selected network may resolve the address. The provider
    /// comes from that verified assignment and any additional provider pin.
    pub fn permits(&self, request: Request<'_>) -> bool {
        match request {
            Request::Read(item) => item == self.item,
            Request::Deliver(output) => output == self.destination,
            Request::Output(ref permission, ref scope @ Resource::Id(_, instance)) => {
                self.destination.permission(instance) == (permission.clone(), scope.clone())
            }
            Request::Open {
                profile: protocol::profiles::IRS,
                service,
                limit,
            } => {
                service == self.network
                    && CircuitLimit::lookup(self.item.collection).is_ok_and(|l| &l == limit)
            }
            Request::Open {
                profile: protocol::profiles::IDS,
                service,
                limit,
            } => {
                self.provider.is_none_or(|pin| pin == service)
                    && CircuitLimit::item(self.item).is_ok_and(|l| &l == limit)
            }
            _ => false,
        }
    }
}

pub struct ReadSession {
    selection: Selection,
    reference: Reference,
    route: Option<RoutedCollection>,
    trace: Trace,
}

impl ReadSession {
    /// Ask policy before disclosure. An error at either introduction
    /// drops the intermediate channel and prevents the next step.
    pub fn prepare(
        network: &Authority,
        actor: &impl Signer,
        selection: Selection,
        mut approve: impl FnMut(Request<'_>) -> bool,
    ) -> Result<Self> {
        ensure!(
            selection.network == network.issuer && selection.actor == actor.credential(),
            "read context changed"
        );
        let reference = Reference(Id::new()?);
        let (permission, scope) = selection.destination.permission(reference.0);
        let trace = network.trace.clone();
        let output = selection.destination.operation();
        // The CLI has already recorded its three required operations
        // together, before even an explicit persona lookup.
        if selection.destination != Destination::Stdout {
            trace.authority(
                output,
                Scope::Session,
                crate::activity::Authority::Requested,
            );
        }
        let allowed =
            approve(Request::Output(permission, scope)) && approve(Request::Read(selection.item));
        trace.permission(
            Operation::Launch,
            Scope::item(selection.item),
            Rule::HostPolicy,
            allowed,
        );
        ensure!(allowed, "local read denied");
        let route = network.open_checked(
            actor,
            Target::Item(selection.item),
            selection.provider,
            &CircuitLimit::item(selection.item)?,
            |service, profile, limit| {
                let request = Request::Open {
                    service,
                    profile,
                    limit,
                };
                let allowed = selection.permits(request.clone()) && approve(request);
                trace.permission(
                    Operation::OpenCircuit,
                    Scope::item(selection.item),
                    Rule::HostPolicy,
                    allowed,
                );
                ensure!(allowed, "downstream opening denied");
                Ok(())
            },
        )?;
        trace.authority(output, Scope::Session, crate::activity::Authority::Admitted);
        Ok(Self {
            selection,
            reference,
            route: Some(route),
            trace,
        })
    }

    pub fn reference(&self) -> Reference {
        self.reference
    }

    pub fn stop(&mut self) {
        if self.route.take().is_some() {
            // Only this invocation's local reference ends here. The owner
            // can still use other circuits independently.
            self.trace.authority(
                Operation::Read,
                Scope::item(self.selection.item),
                crate::activity::Authority::Withdrawn,
            );
        }
    }

    /// One request consumes the prepared channel. Check the live binding
    /// again after reading and before handing the result to its destination.
    pub fn read(
        &mut self,
        reference: Reference,
        current: Selection,
        schema: Option<&str>,
        mut approve: impl FnMut(Request<'_>) -> bool,
    ) -> Result<Stored> {
        let mut route = self
            .route
            .take()
            .ok_or_else(|| anyhow::anyhow!("read session ended"))?;
        let allowed = self.reference == reference
            && self.selection == current
            && approve(Request::Read(current.item));
        self.trace.permission(
            Operation::Read,
            Scope::item(self.selection.item),
            Rule::HostPolicy,
            allowed,
        );
        ensure!(allowed, "read reference refused");
        let stored = route.client().inspect(current.item, schema)?;
        drop(route);
        ensure!(
            stored.record.body.item == current.item,
            "unexpected item from IDS"
        );
        let allowed = approve(Request::Deliver(current.destination));
        self.trace.permission(
            current.destination.operation(),
            Scope::item(current.item),
            Rule::HostPolicy,
            allowed,
        );
        ensure!(allowed, "read delivery refused");
        Ok(stored)
    }
}
