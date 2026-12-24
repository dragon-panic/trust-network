//! Interpret authority locally. A verified ceiling, an approval and a
//! completed operation are different observations even on the same action.
use super::*;
use protocol::authorization::{CircuitLimit, Scope as Resource};
use std::collections::BTreeMap;

impl Event {
    pub fn runtime_operation(&self) -> Option<&'static str> {
        if !matches!(
            self.recipient,
            Recipient::Local | Recipient::Output | Recipient::Guest(_)
        ) {
            return None;
        }
        Some(match self.operation {
            Operation::Output => "WriteStdout",
            Operation::Render => "Render",
            Operation::ReturnTask => "ReturnTask",
            Operation::OpenCircuit => "OpenCircuit",
            Operation::ListChannels => "ListChannels",
            Operation::ViewChannel => "ViewChannel",
            Operation::PostChannel => "PostChannel",
            Operation::SaveChannelFile => "SaveChannelFile",
            Operation::ReadSnapshot => "ReadSnapshot",
            Operation::ReadText => "ReadText",
            Operation::CreateText => "CreateText",
            Operation::ReviseText => "ReviseText",
            Operation::ListApplications => "ListApplications",
            Operation::ReviewApplication => "ReviewApplication",
            Operation::ListItems => "ListItems",
            Operation::ReturnReference => "ReturnReference",
            _ => return None,
        })
    }

    /// Work is attributed to the action's caller, including a guest when
    /// known. Never infer a guest from an agent peer or the time of a call.
    pub fn phase(&self) -> Phase {
        use Operation::*;
        match self.operation {
            _ if matches!(
                self.detail,
                Detail::Authority(Authority::Expired | Authority::Withdrawn)
            ) =>
            {
                Phase::Cleanup
            }
            Close | Cleanup => Phase::Cleanup,
            Launch | Open | OpenLimited | OpenCircuit | Resolve | ResolveCollection
            | SelectPersona | ListKeys | StartReadTask | StartEditTask | ActivateTask
            | SignIntroduction => Phase::Setup,
            _ if matches!(
                self.detail,
                Detail::Authority(Authority::Requested | Authority::Admitted | Authority::Refused)
            ) =>
            {
                Phase::Setup
            }
            _ => Phase::Work,
        }
    }

    pub fn authority(&self) -> Option<Authority> {
        Some(match self.detail {
            Detail::Authority(state) => state,
            Detail::Permission { allowed: true, .. } => Authority::Allowed,
            Detail::Permission { allowed: false, .. } => Authority::Refused,
            // Do not recount action outcomes or confuse cleanup with
            // withdrawal, or a lost reply with a refusal.
            Detail::Outcome(Outcome::Refused) if self.attempt.is_some() => Authority::Refused,
            Detail::Outcome(Outcome::Acknowledged)
                if self.attempt.is_some()
                    && self.profile().is_some()
                    && !matches!(self.operation, Operation::Open | Operation::OpenLimited) =>
            {
                Authority::Exercised
            }
            Detail::Accepted { .. } if self.operation == Operation::Submit => Authority::Exercised,
            _ => return None,
        })
    }
}

impl Review {
    /// Counts of observed decisions and uses. Missing states are unobserved.
    /// Filter by source, guest, profile or scope before comparing callers.
    pub fn authority(&self, filter: impl Fn(&Event) -> bool) -> BTreeMap<Authority, usize> {
        let mut counts = BTreeMap::new();
        for state in self
            .events()
            .filter(|e| filter(e))
            .filter_map(Event::authority)
        {
            *counts.entry(state).or_default() += 1;
        }
        counts
    }
}

impl Trace {
    pub fn authority(&self, operation: Operation, scope: Scope, state: Authority) {
        self.emit(
            Entry {
                scope,
                ..Entry::local(operation)
            },
            Detail::Authority(state),
        );
    }
}

impl Operation {
    pub(crate) fn channel(name: &str) -> Option<Self> {
        Some(match name {
            "ReviseChannel" => Self::ReviseChannel,
            "OpenChannel" => Self::OpenChannel,
            "ObserveChannel" => Self::ObserveChannel,
            "CheckChannel" => Self::CheckChannel,
            "StoreAttachment" => Self::StoreAttachment,
            "Contribute" => Self::Contribute,
            "ReadChannel" => Self::ReadChannel,
            "ReadAttachment" => Self::ReadAttachment,
            "SourceChanged" => Self::SourceChanged,
            _ => return None,
        })
    }

    pub(crate) fn contribution(name: &str) -> Option<Self> {
        Some(match name {
            "DefineLog" => Self::DefineLog,
            "GrantStream" => Self::GrantStream,
            "WithdrawStream" => Self::WithdrawStream,
            "ChangePolicy" => Self::ChangePolicy,
            "SetRetention" => Self::SetRetention,
            "PrepareSummary" => Self::PrepareSummary,
            "RetireBatches" => Self::RetireBatches,
            "CancelReplacement" => Self::CancelReplacement,
            "FreezeLog" => Self::FreezeLog,
            "Append" => Self::Append,
            "History" => Self::History,
            "ShareLog" => Self::ShareLog,
            "UnshareLog" => Self::UnshareLog,
            "ReadBatches" => Self::ReadBatches,
            "Appended" => Self::Appended,

            _ => return None,
        })
    }
}

impl Attempt {
    /// Project the validated limit onto the opening attempt. Copy neither
    /// free-form profile strings nor a raw key or bearer reference.
    pub(crate) fn limit(&self, limit: &CircuitLimit, state: Authority) {
        if self.entry.attempt.is_none() {
            return;
        }
        for (permission, resource) in &limit.capabilities {
            let operation = match permission.name() {
                "ResolveCollection" => Operation::ResolveCollection,
                "Read" => Operation::Read,
                "Submit" => Operation::Submit,
                "List" => Operation::List,
                "SubmitAny" => Operation::SubmitAny,
                "ItemChanged" => Operation::ItemChanged,
                "CollectionChanged" => Operation::CollectionChanged,
                "Admit" => Operation::Admit,
                "Remove" => Operation::Remove,
                "SetAccess" => Operation::SetAccess,
                "CheckMember" => Operation::CheckMember,
                "CheckGroups" => Operation::CheckGroups,
                "ListRoster" => Operation::ListRoster,
                "GroupChanged" => Operation::GroupChanged,
                "Grant" => Operation::Grant,
                "Revoke" => Operation::Revoke,
                "SetReadAccess" => Operation::SetReadAccess,
                protocol::profiles::PUBLISH => Operation::PublishEdition,
                protocol::profiles::ATTACH => Operation::AttachInspection,
                protocol::profiles::CURRENT => Operation::GetEdition,
                protocol::profiles::PUBLISHED => Operation::EditionPublished,
                name => match Operation::contribution(name).or_else(|| Operation::channel(name)) {
                    Some(operation) => operation,
                    None => continue,
                },
            };
            let scope = match resource {
                Resource::Reference(kind, digest) if kind == "IdsItem" => Scope::Item(*digest),
                Resource::Id(kind, id) if kind == "Collection" => Scope::Collection(*id),
                _ => self.entry.scope,
            };
            self.trace.emit(
                Entry {
                    operation,
                    scope,
                    ..self.entry
                },
                Detail::Authority(state),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::{profiles, resources::Collection};

    #[test]
    fn a_ceiling_is_neither_use_nor_withdrawal() -> anyhow::Result<()> {
        let capture = Capture::new(Source::Desktop, 32);
        let item = Collection::named(Id::new()?, "notes").item(Address::of(b"Friday"));
        let scope = Scope::item(item);
        let service = Recipient::Ids(Id::new()?);
        let limit = CircuitLimit::item(item)?;
        let trace = capture.action(Some(Guest::Notes), Operation::Read, None, None);
        trace.authority(Operation::ReadText, Scope::Session, Authority::Requested);
        trace.authority(Operation::ReadText, Scope::Session, Authority::Admitted);
        let opening = trace.attempt(Operation::OpenLimited, service, scope);
        opening.limit(&limit, Authority::Requested);
        opening.limit(&limit, Authority::Admitted);
        opening.finish(Outcome::Acknowledged);
        let read = trace.attempt(Operation::Read, service, scope);
        read.sent(Direction::Out, Category::Identifier);
        read.finish(Outcome::Unknown);
        trace
            .attempt(Operation::Close, service, scope)
            .finish(Outcome::Stopped);
        trace.finish(Outcome::Unknown);

        let bytes = capture.snapshot().encode()?;
        assert!(!String::from_utf8(bytes.clone())?.contains(&serde_json::to_string(&item.key)?));
        let mut review = Review::default();
        review.import(&Snapshot::decode(&bytes)?)?;
        let observed = BTreeMap::from([(Authority::Requested, 1), (Authority::Admitted, 1)]);
        for profile in [profiles::IDS, profiles::RUNTIME] {
            assert_eq!(review.authority(|e| e.profile() == Some(profile)), observed);
        }
        assert!(review.events().any(|e| e.phase() == Phase::Cleanup));
        assert!(
            review
                .events()
                .any(|e| e.phase() == Phase::Work && e.detail == Detail::Outcome(Outcome::Unknown))
        );
        assert!(
            review
                .events()
                .filter(|e| e.authority().is_some())
                .all(|e| e.phase() == Phase::Setup)
        );
        Ok(())
    }

    #[test]
    fn a_refusal_is_counted_at_its_source_once() -> anyhow::Result<()> {
        let mut review = Review::default();
        let capture = Capture::new(Source::Desktop, 32);
        let trace = capture.action(Some(Guest::Notes), Operation::CreateText, None, None);
        trace.permission(Operation::CreateText, Scope::Session, Rule::Manifest, false);
        trace.finish(Outcome::Refused);
        review.import(&capture.snapshot())?;

        let agent = Capture::new(Source::Agent, 32);
        agent.audit(
            1,
            Some(Peer::Desktop),
            Operation::StartReadTask,
            Rule::AgentPolicy,
            true,
        );
        review.import(&agent.snapshot())?;
        assert_eq!(
            review.authority(|e| e.guest == Some(Guest::Notes)),
            BTreeMap::from([(Authority::Refused, 1)])
        );
        assert_eq!(
            review.authority(|e| e.profile() == Some(profiles::AGENT)),
            BTreeMap::from([(Authority::Allowed, 1)])
        );
        assert_eq!(review.totals(|_| true).sent, 0);
        Ok(())
    }
}
