//! Explain what clearing this installation can affect. Host-supplied storage
//! evidence stays out of the encrypted summaries and other people's copies.
use super::*;
use crate::contributions::retention::Retention;

/// Evidence held separately by the host. Ending an agreement changes its
/// terms and cannot establish that an Archive discarded the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Location {
    Installation(Id),
    Backup(Id),
    PendingUpload(Id),
    Archive {
        supplier: Id,
        agreement: Address,
        through: u64,
        ended: bool,
    },
}

/// One observation about another copy of this collection. A missing entry
/// says nothing about whether a device or a supplier still has a copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Holding {
    pub route: Route,
    pub location: Location,
    pub checked_at: u64,
    pub available: Option<bool>,
}

/// The only object removed by clearing this cache is the local owner copy.
/// The provider's last report and independent holdings may have changed.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Inventory {
    pub owner: Credential,
    pub refreshed: u64,
    pub age: Option<u64>,
    pub provider: Credential,
    pub terms: Option<Retention>,
    pub head: u64,
    pub retired: bool,
    pub omitted: bool,
    pub summary_count: usize,
    pub reporters: BTreeSet<Id>,
    pub possible_recipients: BTreeSet<Recipient>,
    pub unresolved: u64,
    pub independent: Vec<Holding>,
}

impl Copy {
    /// Select disclosures and unresolved attempts for one resource or party.
    /// The storage facts apply to the history collection as a whole.
    pub fn inventory(
        &self,
        now: u64,
        scope: Option<Scope>,
        recipient: Option<Recipient>,
        holdings: &[Holding],
    ) -> Inventory {
        let mut reporters = BTreeSet::new();
        let mut possible_recipients = BTreeSet::new();
        let mut unresolved = 0;
        for row in self.matching(scope, recipient) {
            reporters.insert(row.device);
            if !row.disclosed.is_empty() {
                possible_recipients.insert(row.recipient);
            }
            unresolved += row.totals.unresolved;
        }
        Inventory {
            owner: self.owner,
            refreshed: self.refreshed,
            age: self.age(now),
            provider: self.route.provider,
            terms: self.terms,
            head: self.head,
            retired: self.epoch.is_some(),
            omitted: self.omitted,
            summary_count: self.summaries.len(),
            reporters,
            possible_recipients,
            unresolved,
            independent: holdings
                .iter()
                .filter(|h| h.route.retained_at(self.route))
                .cloned()
                .collect(),
        }
    }
}
