//! Reference vocabularies for the SDK. A profile describes intent even when
//! its provider uses a specialized agreement or a local operator command.
use crate::{
    Descriptor,
    authorization::{Operation, Permission, Resource, ServiceProfile},
};
use std::sync::LazyLock;

fn profile(name: &str, operations: Vec<Operation>) -> ServiceProfile {
    ServiceProfile {
        name: name.into(),
        operations,
    }
}

fn command(name: &str, resource: Resource) -> Operation {
    Operation {
        permission: Permission::Command(name.into()),
        resource,
        event_schema: None,
    }
}

fn query(name: &str, resource: Resource) -> Operation {
    Operation {
        permission: Permission::Query(name.into()),
        resource,
        event_schema: None,
    }
}

fn id(kind: &str) -> Resource {
    Resource::Id(kind.into())
}

fn reference(kind: &str) -> Resource {
    Resource::Reference(kind.into())
}

pub const COLLECTION: &str = "collection/1";
pub const PUBLISH: &str = "PublishEdition";
pub const ATTACH: &str = "AttachInspection";
pub const CURRENT: &str = "GetEdition";
pub const PUBLISHED: &str = "EditionPublished";

/// One identity may provide several profiles, each with its own vocabulary.
pub static PROFILES: LazyLock<Vec<ServiceProfile>> = LazyLock::new(|| {
    use Resource::Service;
    vec![
        profile(
            "directory/1",
            vec![
                command("Assign", id("Identity")),
                command("Recognize", id("Network")),
                command("Withdraw", id("Network")),
                query("Resolve", id("Identity")),
            ],
        ),
        profile(
            "ids/1",
            vec![
                command("Associate", id("Identity")),
                command("PublishDescriptor", id("Identity")),
                query("Credential", id("Identity")),
                query("Descriptor", id("Identity")),
            ],
        ),
        profile(
            "ncs/1",
            vec![
                command("Permit", id("Endpoint")),
                command("Connect", id("Endpoint")),
                query("Check", id("Endpoint")),
            ],
        ),
        profile("addition/1", vec![query("Add", Service)]),
        profile(
            COLLECTION,
            vec![
                command("Grant", id("Collection")),
                command("Revoke", id("Collection")),
                command("SetReadAccess", id("Collection")),
                command(PUBLISH, id("Collection")),
                command(ATTACH, id("Collection")),
                query(CURRENT, id("Collection")),
                Operation {
                    permission: Permission::Subscribe(PUBLISHED.into()),
                    resource: id("Collection"),
                    event_schema: Some("collection/release/1".into()),
                },
            ],
        ),
        profile(
            "file-inspection/1",
            vec![
                command("Grant", id("Collection")),
                command("Revoke", reference("PurchaseGrant")),
                command("AcceptOrder", id("Collection")),
                command("Execute", reference("Order")),
                query("Offer", id("Collection")),
                query("Collect", reference("Order")),
            ],
        ),
        profile(
            "content-archive/1",
            vec![
                command("Provision", id("Owner")),
                command("Retain", reference("Root")),
                command("GrantDelivery", reference("Root")),
                command("RevokeDelivery", reference("Root")),
                command("ReadBlock", reference("Root")),
                command("ReadBlockMeasured", reference("Root")),
                command("DispatchBatch", reference("Root")),
                command("StreamGet", reference("Root")),
                query("Inventory", reference("Root")),
                query("StreamBalance", reference("Root")),
            ],
        ),
        profile(
            "keydesk/1",
            vec![
                command("Deposit", reference("Root")),
                command("Withdraw", reference("Root")),
                query("MemberShare", reference("Root")),
                query("StreamShare", reference("Root")),
            ],
        ),
        profile(
            "clearing/1",
            vec![
                command("Settle", reference("Order")),
                command("ClearDelivery", reference("Order")),
                command("FileDispatch", reference("Terms")),
                command("StreamAccount", reference("Terms")),
                query("StreamAccount", reference("Terms")),
            ],
        ),
        profile(
            "payment/1",
            vec![
                command("Admit", id("Clearer")),
                command("Issue", id("Account")),
                command("Reserve", id("Account")),
                command("Prepay", id("Account")),
                command("Limit", id("Account")),
                command("Allocate", reference("Limit")),
                command("Hold", reference("Order")),
                command("Resolve", reference("Order")),
                command("Release", reference("Order")),
                command("Post", reference("Order")),
                query("Statement", reference("Limit")),
                query("Account", id("Account")),
                query("Funding", id("Account")),
            ],
        ),
        profile(
            "relay/1",
            vec![
                command("Enqueue", id("Route")),
                query("Pull", id("Route")),
                command("Acknowledge", id("Route")),
            ],
        ),
        profile(
            "discovery/1",
            vec![command("Publish", id("Identity")), query("Find", Service)],
        ),
        profile("arbitration/1", vec![command("Decide", id("Dispute"))]),
        profile(
            "audit/1",
            vec![command("SampleInventory", reference("Inventory"))],
        ),
        profile(
            "insurance/1",
            vec![command("AssessLoss", reference("Policy"))],
        ),
        profile(
            "reputation/1",
            vec![query("ReputationReference", reference("Pickup"))],
        ),
        profile("standing/1", vec![command("OnRelease", id("Collection"))]),
        profile(
            "metering/1",
            vec![
                command("Request", reference("Terms")),
                command("Report", reference("Terms")),
                command("FileLookup", reference("Terms")),
                query("Statement", reference("Terms")),
            ],
        ),
        profile(
            "tracking/1",
            vec![
                command("Introduce", id("Provider")),
                command("Record", id("Provider")),
                command("RecordBatch", id("Provider")),
                query("Find", Service),
                query("HavePublished", reference("Block")),
            ],
        ),
        profile(
            "custody/1",
            vec![
                command("Accept", reference("Agreement")),
                command("AcceptFunded", reference("Agreement")),
                command("Put", reference("Agreement")),
                command("Finish", reference("Agreement")),
                command("End", reference("Agreement")),
                command("Renew", reference("Agreement")),
                command("Fetch", reference("Root")),
                command("Acknowledge", reference("Root")),
                command("Audit", reference("Agreement")),
                query("Status", reference("Agreement")),
                query("Have", reference("Root")),
                query("Quotes", reference("Root")),
            ],
        ),
        profile(
            "kerux/catalog/1",
            vec![
                command("List", reference("Edition")),
                command("Withdraw", reference("Edition")),
                query("Browse", Service),
                query("Get", reference("Edition")),
                query("IndexedEditionV1", reference("Edition")),
            ],
        ),
        profile(
            "kerux/membership/1",
            vec![
                command("Deposit", reference("Offer")),
                command("Purchase", reference("Offer")),
                command("Activate", reference("Offer")),
                query("Confirm", reference("Offer")),
                query("Issue", reference("Offer")),
            ],
        ),
        profile(
            "kerux/directory/1",
            vec![
                query("Locate", id("Identity")),
                command("Admit", id("Endpoint")),
                command("Rotate", id("Identity")),
                command("Advertise", id("Identity")),
            ],
        ),
    ]
});

/// Only canonical profile names are valid in grants.
pub fn find(name: &str) -> Option<&'static ServiceProfile> {
    PROFILES.iter().find(|profile| profile.name == name)
}

impl Descriptor {
    /// Resolve the built-in vocabulary, including names in existing lab descriptors.
    /// Verify the signed descriptor against a recognized credential separately.
    pub fn permissions(&self) -> Option<&'static ServiceProfile> {
        find(match self.profile.as_str() {
            "network" => "directory/1",
            "ids" => "ids/1",
            "ncs" => "ncs/1",
            "collection" => COLLECTION,
            "clearer" => "clearing/1",
            "payment" => "payment/1",
            "relay" => "relay/1",
            "discovery" => "discovery/1",
            "arbiter" => "arbitration/1",
            "insurer" => "insurance/1",
            name => name,
        })
    }
}
