//! Offline interpretation. Import never runs work or contacts a recipient.
use super::*;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

impl Snapshot {
    pub fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }

    /// Drop uninterpretable observations at the boundary and report the gap.
    /// In particular, never display an unrecognized string from a newer client.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            started: Option<u64>,
            gaps: u64,
            truncated: u64,
            events: Vec<serde_json::Value>,
        }
        let raw: Wire = serde_json::from_slice(bytes)?;
        let mut snapshot = Self {
            started: raw.started,
            gaps: raw.gaps,
            truncated: raw.truncated,
            events: Vec::new(),
        };
        for value in raw.events {
            match serde_json::from_value::<Event>(value) {
                Ok(e)
                    if e.action > 0
                        && e.action <= e.sequence
                        && e.parent.is_none_or(|p| p > 0 && p < e.sequence)
                        && e.attempt.is_none_or(|n| n > e.action && n <= e.sequence) =>
                {
                    snapshot.events.push(e)
                }
                _ => snapshot.gaps = snapshot.gaps.saturating_add(1),
            }
        }
        Ok(snapshot)
    }
}

#[derive(Default)]
pub struct Review {
    events: BTreeMap<(Source, Id, u64), Event>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub actions: usize,
    pub attempts: usize,
    pub sent: usize,
    pub recipients: usize,
    pub accepted: usize,
    pub simulated_credits: u128,
    pub simulated_orders: usize,
}

impl Review {
    /// Refuse conflicting copies atomically, including within one import.
    pub fn import(&mut self, snapshot: &Snapshot) -> Result<()> {
        let mut additions = BTreeMap::new();
        for e in &snapshot.events {
            let key = (e.source, e.session, e.sequence);
            let prior = self.events.get(&key).or_else(|| additions.get(&key));
            ensure!(prior.is_none_or(|p| p == e), "conflicting observation");
            additions.insert(key, e.clone());
        }
        self.events.append(&mut additions);
        Ok(())
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.values()
    }

    pub fn action(&self, event: &Event) -> impl Iterator<Item = &Event> {
        let key = (event.source, event.session, event.action);
        self.events()
            .filter(move |e| (e.source, e.session, e.action) == key)
    }

    /// Include every observed step of each matching action. A service
    /// filter can therefore explain the caller without attributing every
    /// step in that action to the selected service.
    pub fn related(&self, filter: impl Fn(&Event) -> bool) -> Self {
        let actions: BTreeSet<_> = self
            .events()
            .filter(|e| filter(e))
            .map(|e| (e.source, e.session, e.action))
            .collect();
        let events = self
            .events
            .iter()
            .filter(|(_, e)| actions.contains(&(e.source, e.session, e.action)))
            .map(|(id, e)| (*id, e.clone()))
            .collect();
        Self { events }
    }

    pub fn totals(&self, filter: impl Fn(&Event) -> bool) -> Totals {
        let mut totals = Totals::default();
        let mut recipients = BTreeSet::new();
        let mut accepted = BTreeSet::new();
        let mut simulated = BTreeSet::new();
        for e in self.events().filter(|e| filter(e)) {
            match e.detail {
                Detail::Action => totals.actions += 1,
                Detail::Attempted => totals.attempts += 1,
                Detail::Sent { .. } => {
                    totals.sent += 1;
                    recipients.insert(e.recipient);
                }
                Detail::Charge { credits }
                    if matches!(e.recipient, Recipient::SimulatedDesk(_))
                        && matches!(e.scope, Scope::Order(_))
                        && simulated.insert((e.network, e.subject, e.recipient, e.scope)) =>
                {
                    totals.simulated_orders += 1;
                    totals.simulated_credits += u128::from(credits);
                }
                Detail::Accepted { revision, digest }
                    if e.operation == Operation::Submit
                        && matches!(e.recipient, Recipient::Ids(_)) =>
                {
                    accepted.insert((e.network, revision, digest));
                }
                _ => {}
            }
        }
        totals.recipients = recipients.len();
        totals.accepted = accepted.len();
        totals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::resources::Collection;

    #[test]
    fn two_sources_one_revision_and_no_action_inferred_from_a_signature() -> Result<()> {
        let network = Id::new()?;
        let owner = Id::new()?;
        let recipient = Recipient::Ids(Id::new()?);
        let item = Collection::named(owner, "letters").item(Address::of(b"Friday"));
        let exact = Exact {
            item,
            schema: "must not appear in the capture".into(),
            revision: 2,
            digest: Address::of(b"signed proposal"),
        };
        let mut review = Review::default();
        for (source, guest) in [(Source::Cli, None), (Source::Desktop, Some(Guest::Notes))] {
            let capture = Capture::new(source, 16);
            let trace = capture.action(guest, Operation::Save, Some(network), Some(owner));
            let a = trace.attempt(Operation::Submit, recipient, Scope::item(item));
            a.sent(Direction::Out, Category::Record);
            a.clone().sent(Direction::Out, Category::Record);
            a.accepted(&exact);
            trace.finish(Outcome::Acknowledged);
            let bytes = capture.snapshot().encode()?;
            let snapshot = Snapshot::decode(&bytes)?;
            assert_eq!(snapshot, capture.snapshot());
            assert!(!String::from_utf8(bytes)?.contains(&exact.schema));
            review.import(&snapshot)?;
            review.import(&snapshot)?;
        }
        let capture = Capture::new(Source::Agent, 8);
        capture.audit(
            1,
            Some(Peer::Desktop),
            Operation::SignRecord,
            Rule::Confirmation,
            true,
        );
        review.import(&capture.snapshot())?;
        let totals = review.totals(|_| true);
        assert_eq!(
            (
                totals.actions,
                totals.attempts,
                totals.sent,
                totals.accepted
            ),
            (2, 2, 2, 1)
        );
        let related = review.related(|e| e.scope == Scope::item(item));
        assert_eq!(related.totals(|_| true).actions, 2);
        let notes = related
            .events()
            .find(|e| e.guest == Some(Guest::Notes))
            .unwrap();
        assert_eq!(related.action(notes).count(), 5);
        assert!(related.events().all(|e| e.source != Source::Agent));
        let mut conflicting = capture.snapshot();
        conflicting.events[0].time = 3;
        assert!(review.import(&conflicting).is_err());
        assert_eq!(review.events().count(), 11);
        Ok(())
    }

    #[test]
    fn never_display_unknown_details_or_hide_missing_history() -> Result<()> {
        let capture = Capture::new(Source::Cli, 2);
        let trace = capture.action(None, Operation::Get, None, None);
        trace.permission(Operation::Read, Scope::Unknown, Rule::HostPolicy, false);
        trace.finish(Outcome::Refused);
        let mut wire = serde_json::to_value(capture.snapshot())?;
        wire["events"][0]["detail"] = serde_json::json!({"Future": "private application text"});
        let snapshot = Snapshot::decode(&serde_json::to_vec(&wire)?)?;
        assert_eq!(
            (snapshot.truncated, snapshot.gaps, snapshot.events.len()),
            (1, 1, 1)
        );
        assert!(!String::from_utf8(snapshot.encode()?)?.contains("private"));
        assert!(Snapshot::decode(b"{").is_err());
        let unavailable = Capture::new(Source::Desktop, 0);
        assert!(
            !unavailable
                .action(None, Operation::Get, None, None)
                .enabled()
        );
        assert_eq!(unavailable.snapshot().gaps, 1);
        Ok(())
    }
}
