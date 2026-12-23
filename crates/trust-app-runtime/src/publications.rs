//! Portable publication proposals. Only the host resolves selections,
//! holds credentials, checks proofs and chooses local storage paths.
use super::Item;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum PublicationForm {
    Single,
    Set,
    OrderedList,
    Feed,
}

#[derive(Deserialize)]
pub enum CitationTarget {
    Selected(Item),
    Address(String),
}

#[derive(Deserialize)]
pub struct Citation {
    pub name: String,
    pub target: CitationTarget,
    pub following: bool,
    pub include_review: bool,
}

#[derive(Deserialize)]
pub struct Announcement {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub references: Vec<Citation>,
}

#[derive(Deserialize)]
pub struct Selection {
    pub destination: String,
    pub expected: u64,
    pub form: PublicationForm,
    pub title: String,
    pub description: String,
    pub entries: Vec<Announcement>,
}

#[derive(Deserialize)]
pub struct Decision {
    pub address: String,
    pub expected: u64,
}

#[derive(Deserialize)]
pub struct Endorsement {
    pub address: String,
    pub text: String,
    pub public: bool,
}

#[derive(Deserialize)]
pub enum WorkSource {
    Text(String),
    Selected(Item),
    Rendition(Item),
}

#[derive(Deserialize)]
pub struct WriteWork {
    pub destination: String,
    pub entry_id: String,
    pub name: String,
    pub expected: u64,
    pub source: WorkSource,
    pub publish: Option<u64>,
}

#[derive(serde::Serialize)]
pub struct AcceptedWork {
    pub entry_id: String,
    pub name: String,
    pub address: String,
    pub revision: u64,
    pub status: String,
}

#[derive(Deserialize)]
pub enum EditionRequest {
    Work(WriteWork),
    Submit(Selection),
    Reconcile,
    Review(Endorsement),
    Disclose(String),
    Release(Decision),
    Suspend(Decision),
    Seed((String, String)),
    SetupFeed(String),
}

#[derive(Deserialize)]
pub struct Lookup {
    pub address: String,
    pub directory: String,
    pub max_age: u64,
}

#[derive(Deserialize)]
pub struct Subscription {
    pub collection: String,
    pub address: String,
    pub label: String,
    pub notify: bool,
    pub max_age: u64,
}

#[derive(Deserialize)]
pub struct RefreshRequest {
    pub collection: String,
    pub key: String,
    pub public: bool,
    pub directory: String,
}

#[derive(Deserialize)]
pub struct ReadingMark {
    pub collection: String,
    pub key: String,
    pub address: String,
    pub entry_id: String,
}

#[derive(Deserialize)]
pub enum ReadingRequest {
    OpenReference(u32),
    ReturnToList,
    Direct(String),
    Public(Lookup),
    Save((String, String)),
    Historical(String),
    Extract(String),
    Follow(Subscription),
    Refresh(RefreshRequest),
    Mark(ReadingMark),
    ReadingState((String, String)),
    Group,
    Page(u32),
}
