//! Snapshot for a verified manager. A request can still fail at confirmation,
//! key use, credential recognition, or service authorization.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequestKind {
    Introduction,
    Note,
    Order,
    Publication,
    PrivateValue,
    InitializePrivate,
    ItemReader,
    CollectionReader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Availability {
    Available,
    Denied,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    RuleMatches,
    ManagerOnly,
    NoRule,
    NoSession,
    NoMatchingKey,
    ExternalSigner,
    TargetControls,
}

#[derive(Serialize, Deserialize)]
pub struct Status {
    pub request: RequestKind,
    pub supported: bool,
    /// One-based positions in the configured allow list that cover this
    /// kind of target, before selecting a credential.
    pub rules: Vec<usize>,
    pub confirmation: bool,
    pub availability: Availability,
    pub reason: Reason,
}

#[derive(Serialize, Deserialize)]
pub struct Review {
    /// Connection approvals still held by the agent, without handles or names.
    pub activated: usize,
    /// Additional rules checked on the typed target. Session answers stay private.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<serde_json::Value>,
    pub requests: Vec<Status>,
}
