//! Reference vocabularies for the SDK. A profile describes intent even when
//! its provider uses a specialized agreement or a local operator command.
use crate::{
    Descriptor,
    authorization::{KeyRule, Operation, Permission, Resource, ResourceDefinition, ServiceProfile},
};
use std::sync::LazyLock;

fn profile(name: &str, operations: Vec<Operation>) -> ServiceProfile {
    let mut resources: Vec<ResourceDefinition> = vec![];
    for op in &operations {
        if resources.iter().any(|r| r.resource == op.resource) {
            continue;
        }
        let key = match &op.resource {
            Resource::Service => KeyRule::Service,
            Resource::Id(_) => KeyRule::Guid,
            Resource::Reference(kind) if kind == "IdsItem" => KeyRule::Item,
            Resource::Reference(kind) if kind == "IdsCollection" => KeyRule::Collection,
            Resource::Reference(_) => KeyRule::Address,
        };
        resources.push(ResourceDefinition {
            resource: op.resource.clone(),
            key,
        });
    }
    ServiceProfile {
        resources,
        name: name.into(),
        operations,
    }
}

fn command(name: &str, resource: Resource) -> Operation {
    Operation {
        permission: Permission::Command(name.into()),
        resource,
        event_schema: None,
        requires: vec![],
        optional: vec![],
        produces: vec![],
    }
}

fn acknowledged(name: &str, resource: Resource, schema: &str) -> Operation {
    Operation {
        produces: vec![schema.into()],
        ..command(name, resource)
    }
}

fn query(name: &str, resource: Resource) -> Operation {
    Operation {
        permission: Permission::Query(name.into()),
        resource,
        event_schema: None,
        requires: vec![],
        optional: vec![],
        produces: vec![],
    }
}

fn changes(name: &str, kind: &str) -> Operation {
    let schema = crate::resources::Notice::SCHEMA;
    Operation {
        permission: Permission::Subscribe(name.into()),
        resource: reference(kind),
        event_schema: Some(schema.into()),
        requires: vec![],
        optional: vec![],
        produces: vec![schema.into()],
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
    use crate::authorization::RevocationReceipt;
    use Resource::Service;
    use crypto::Statement;
    vec![
        profile(
            "recovery/1",
            vec![
                query("DescribeRecovery", Service),
                command("EnrollRecovery", Service),
                command("StoreSnapshot", id("RecoveryAgreement")),
                query("GetStatus", id("RecoveryAgreement")),
                command("BeginRecovery", id("RecoveryAgreement")),
                command("SubmitEvidence", id("RecoveryAgreement")),
                query("RetrieveSnapshot", id("RecoveryAgreement")),
                command("RevokeRecovery", id("RecoveryAgreement")),
                command("TerminateAgreement", id("RecoveryAgreement")),
            ],
        ),
        profile(
            "directory/1",
            vec![
                command("Register", id("Identity")),
                command("ChangeKey", id("Identity")),
                command("Assign", reference("IdsCollection")),
                command("Switch", reference("IdsCollection")),
                acknowledged(
                    "PermitLookup",
                    reference("IdsCollection"),
                    crate::resolution::LookupPermission::SCHEMA,
                ),
                query("ListAssignments", id("Identity")),
                query("ResolveCollection", reference("IdsCollection")),
                command("Recognize", id("Network")),
                command("Withdraw", id("Network")),
                query("Resolve", id("Identity")),
            ],
        ),
        profile(
            "ids/1",
            vec![
                command("PublishDescriptor", id("Identity")),
                command("Define", reference("IdsCollection")),
                command("Checkpoint", reference("IdsCollection")),
                query("History", reference("IdsCollection")),
                command("Import", reference("IdsCollection")),
                command("Submit", reference("IdsItem")),
                command("SubmitAny", reference("IdsCollection")),
                command("Grant", reference("IdsCollection")),
                acknowledged(
                    "Withdraw",
                    reference("IdsCollection"),
                    RevocationReceipt::SCHEMA,
                ),
                changes("ItemChanged", "IdsItem"),
                changes("CollectionChanged", "IdsCollection"),
                query("Read", reference("IdsItem")),
                query("List", reference("IdsCollection")),
                query("Descriptor", id("Identity")),
            ],
        ),
        profile(
            "ncs/1",
            vec![
                acknowledged("Permit", id("Endpoint"), crate::ConnectPermission::SCHEMA),
                command("Connect", id("Endpoint")),
                query("Check", id("Endpoint")),
            ],
        ),
        profile("addition/1", vec![query("Add", Service)]),
        profile(
            COLLECTION,
            vec![
                command("Grant", id("Collection")),
                acknowledged("Revoke", id("Collection"), RevocationReceipt::SCHEMA),
                command("SetReadAccess", id("Collection")),
                command(PUBLISH, id("Collection")),
                command(ATTACH, id("Collection")),
                query(CURRENT, id("Collection")),
                Operation {
                    permission: Permission::Subscribe(PUBLISHED.into()),
                    resource: id("Collection"),
                    event_schema: Some("collection/release/1".into()),
                    requires: vec![],
                    optional: vec![],
                    produces: vec!["collection/release/1".into()],
                },
            ],
        ),
        profile(
            "file-inspection/1",
            vec![
                command("Grant", id("Collection")),
                acknowledged(
                    "Revoke",
                    reference("PurchaseGrant"),
                    "function/revocation/1",
                ),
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
                acknowledged(
                    "RevokeDelivery",
                    reference("Root"),
                    RevocationReceipt::SCHEMA,
                ),
                command("ReadBlock", reference("Root")),
                command("AuditBlock", reference("Root")),
                command("ReadBlockMeasured", reference("Root")),
                command("DispatchBatch", reference("Root")),
                command("StreamGet", reference("Root")),
                Operation {
                    produces: vec!["cas/retention/1".into()],
                    ..query("Inventory", reference("Root"))
                },
                query("StreamBalance", reference("Root")),
            ],
        ),
        profile(
            "keydesk/1",
            vec![
                command("Deposit", reference("Root")),
                acknowledged("Withdraw", reference("Root"), RevocationReceipt::SCHEMA),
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
            "photography/1",
            vec![Operation {
                requires: vec!["media/photo/1".into()],
                optional: vec!["photography/development/1".into()],
                produces: vec!["photography/development/1".into()],
                ..command("Develop", reference("Photo"))
            }],
        ),
        profile(
            "audit/1",
            vec![Operation {
                requires: vec!["cas/retention/1".into()],
                produces: vec!["cas/audit-sample/1".into()],
                ..command("SampleInventory", reference("Inventory"))
            }],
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
                acknowledged(
                    "RevokeDelegation",
                    reference("Offer"),
                    RevocationReceipt::SCHEMA,
                ),
                command("Purchase", reference("Offer")),
                command("Activate", reference("Offer")),
                query("Confirm", reference("Offer")),
                query("Issue", reference("Offer")),
            ],
        ),
        profile(
            "kerux/directory/1",
            vec![
                query("Resolve", id("Identity")),
                query("Route", id("Identity")),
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

/// Match locally against the selected schemas. Only operations with explicit
/// inputs can appear in the menu. Each handler still checks its own authority.
pub fn actions<'a>(
    selected: &'a [&str],
) -> impl Iterator<Item = (&'static str, &'static Operation)> + 'a {
    PROFILES.iter().flat_map(move |profile| {
        profile
            .operations
            .iter()
            .filter(move |op| {
                !op.requires.is_empty()
                    && op.requires.iter().all(|s| selected.contains(&s.as_str()))
            })
            .map(|op| (profile.name.as_str(), op))
    })
}
