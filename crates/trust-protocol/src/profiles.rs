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
        subjects: {
            use crate::authorization::SubjectForm::*;
            if name == COLLECTION {
                vec![Identity, DirectMembers]
            } else {
                vec![Identity]
            }
        },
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

/// Local profiles use authenticated installation and process context.
/// Their presence in the vocabulary never enables network admission.
pub const RUNTIME: &str = "application-runtime/1";
pub const AGENT: &str = "signing-agent/1";
pub const MEMBERSHIP: &str = "membership/1";
pub const COMMUNITY: &str = "community/1";
pub const IRS: &str = "identity-directory/1";
pub const ARCHIVE: &str = "content-archive/3";
pub const TRACKER: &str = "tracker/1";
pub const DIRECTORY: &str = "directory/1";
pub const IDS: &str = "ids/2";
pub const CONTRIBUTIONS: &str = "ids-contributions/1";
pub const CHANNEL: &str = "channel/1";
pub const GROUP: &str = "group/1";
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
    let log_change = |name| {
        acknowledged(
            name,
            reference("IdsCollection"),
            crate::contributions::Decision::SCHEMA,
        )
    };
    vec![
        profile(
            CHANNEL,
            vec![
                command("ReviseChannel", reference("Channel")),
                query("OpenChannel", reference("Channel")),
                query("ObserveChannel", reference("Channel")),
                query("CheckChannel", reference("Channel")),
                command("StoreAttachment", reference("IdsCollection")),
                command("Contribute", reference("IdsCollection")),
                query("ReadChannel", reference("IdsCollection")),
                query("ReadAttachment", reference("IdsCollection")),
                Operation {
                    permission: Permission::Subscribe("SourceChanged".into()),
                    resource: reference("IdsCollection"),
                    event_schema: Some("tn/channel-pin/1".into()),
                    produces: vec!["tn/channel-pin/1".into()],
                    requires: vec![],
                    optional: vec![],
                },
            ],
        ),
        profile(
            GROUP,
            vec![
                command("Admit", id("Group")),
                command("Remove", id("Group")),
                command("SetAccess", id("Group")),
                query("CheckMember", id("Group")),
                query("CheckGroups", id("Group")),
                query("ListRoster", id("Group")),
                Operation {
                    permission: Permission::Subscribe("GroupChanged".into()),
                    resource: id("Group"),
                    event_schema: Some(crate::group::Change::SCHEMA.into()),
                    produces: vec![crate::group::Change::SCHEMA.into()],
                    requires: vec![],
                    optional: vec![],
                },
            ],
        ),
        profile(
            RUNTIME,
            vec![
                command("WriteStdout", id("Invocation")),
                command("Render", id("View")),
                command("ReturnTask", id("Task")),
                command("OpenCircuit", reference("DownstreamRequest")),
                command("CreateText", id("Collection")),
                command("ReviseText", id("Selection")),
                query("ListApplications", id("Profile")),
                command("ReviewApplication", id("Selection")),
                query("ListChannels", id("Profile")),
                query("ViewChannel", id("Selection")),
                command("PostChannel", id("Selection")),
                command("SaveChannelFile", id("Selection")),
                command("ReturnReference", id("Result")),
                query("ReadSnapshot", id("Snapshot")),
                query("ReadText", id("Selection")),
                query("ListItems", id("Collection")),
                Operation {
                    permission: Permission::Subscribe("InputReceived".into()),
                    resource: id("View"),
                    event_schema: Some("application-runtime/input/1".into()),
                    produces: vec!["application-runtime/input/1".into()],
                    requires: vec![],
                    optional: vec![],
                },
            ],
        ),
        profile(
            AGENT,
            vec![
                command("SelectPersona", Service),
                command("ActivatePersona", id("Persona")),
                query("CheckPersona", id("Persona")),
                command("StartReadTask", id("Persona")),
                command("ActivateTask", id("Persona")),
                command("StartEditTask", id("Persona")),
                command("SignIntroduction", id("Service")),
                command("SignRecord", reference("IdsItem")),
                command("SignSchema", id("Persona")),
                command("SignRegistration", id("Persona")),
                command("SignRotation", id("Persona")),
                command("SignAudit", id("Persona")),
                command("GrantReader", id("Persona")),
                command("WithdrawReader", id("Persona")),
                command("PrivateValue", id("Persona")),
                command("Retain", id("Persona")),
                command("Delivery", id("Persona")),
                command("Backup", id("Persona")),
                command("Transfer", id("Persona")),
                command("Secrets", id("Persona")),
                query("ListKeys", Service),
                command("Create", Service),
                command("Import", Service),
                command("Lock", Service),
                command("Applications", Service),
                command("Manage", Service),
            ],
        ),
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
            TRACKER,
            vec![
                command("Publish", reference("DirectoryKey")),
                query("Lookup", reference("DirectoryKey")),
                command("Withdraw", reference("DirectoryKey")),
                query("Health", Service),
            ],
        ),
        profile(
            DIRECTORY,
            vec![
                query("Discover", reference("DirectoryKey")),
                query("Replica", reference("DirectoryKey")),
                query("Bundle", reference("DirectoryBundle")),
                command("Seed", reference("DirectoryKey")),
                command("Publish", reference("DirectoryKey")),
                query("Lookup", reference("DirectoryKey")),
                command("Withdraw", reference("DirectoryKey")),
                command("SetTopicAccess", reference("Topic")),
                command("Announce", reference("Topic")),
                query("LookupTopic", reference("Topic")),
                Operation {
                    permission: Permission::Subscribe("TopicChanged".into()),
                    resource: reference("Topic"),
                    event_schema: Some("directory/topic-page/1".into()),
                    produces: vec!["directory/topic-page/1".into()],
                    requires: vec![],
                    optional: vec![],
                },
            ],
        ),
        profile(
            IRS,
            vec![
                command("Register", id("Identity")),
                command("RegisterService", id("Identity")),
                command("WithdrawService", id("Identity")),
                command("ChangeKey", id("Identity")),
                acknowledged(
                    "SetStatus",
                    id("Identity"),
                    crate::resolution::SubjectStatus::SCHEMA,
                ),
                command("Assign", reference("IdsCollection")),
                command("Disclose", reference("IdsCollection")),
                query("ObserveCredential", id("Identity")),
                query("ObservePlacement", reference("IdsCollection")),
                command("Switch", reference("IdsCollection")),
                acknowledged(
                    "PermitLookup",
                    reference("IdsCollection"),
                    crate::resolution::LookupPermission::SCHEMA,
                ),
                query("ListAssignments", id("Identity")),
                query("KeyHistory", id("Identity")),
                query("ResolveCollection", reference("IdsCollection")),
                command("Recognize", id("Network")),
                command("Withdraw", id("Network")),
                query("Resolve", id("Identity")),
            ],
        ),
        profile(
            IDS,
            vec![
                command("PublishDescriptor", id("Identity")),
                command("Release", reference("IdsItem")),
                query("Public", reference("IdsItem")),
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
            CONTRIBUTIONS,
            vec![
                log_change("DefineLog"),
                log_change("GrantStream"),
                log_change("WithdrawStream"),
                log_change("ChangePolicy"),
                log_change("SetRetention"),
                log_change("PrepareSummary"),
                log_change("RetireBatches"),
                log_change("CancelReplacement"),
                log_change("FreezeLog"),
                log_change("ShareLog"),
                log_change("UnshareLog"),
                Operation {
                    produces: vec![crate::contributions::Records::SCHEMA.into()],
                    ..query("ReadBatches", reference("IdsCollection"))
                },
                Operation {
                    permission: Permission::Subscribe("Appended".into()),
                    event_schema: Some(crate::contributions::Notices::SCHEMA.into()),
                    produces: vec![crate::contributions::Notices::SCHEMA.into()],
                    ..query("Appended", reference("IdsCollection"))
                },
                acknowledged(
                    "Append",
                    reference("IdsCollection"),
                    crate::contributions::Receipt::SCHEMA,
                ),
                Operation {
                    produces: vec![crate::contributions::Page::SCHEMA.into()],
                    ..query("History", reference("IdsCollection"))
                },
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
            ARCHIVE,
            vec![
                Operation {
                    produces: vec!["archive/graph-quote/1".into()],
                    ..query("GraphQuoteV1", reference("Root"))
                },
                Operation {
                    requires: vec![
                        "archive/graph-order/1".into(),
                        "payment/reservation/1".into(),
                    ],
                    ..acknowledged("GraphAcceptV1", id("Operation"), "archive/graph-accepted/1")
                },
                command("GraphPartV1", id("Operation")),
                Operation {
                    requires: vec!["archive/graph-verified/1".into()],
                    ..acknowledged("GraphSettleV1", id("Operation"), "payment/posting/1")
                },
                query("StorageQuote", reference("Inventory")),
                command("Accept", id("Agreement")),
                command("Put", id("Agreement")),
                acknowledged("Finish", id("Agreement"), "archive/inventory/1"),
                query("Status", id("Agreement")),
                query("Have", reference("Block")),
                Operation {
                    produces: vec!["archive/delivery-quote/2".into()],
                    ..query("ManifestV1", reference("Block"))
                },
                query("CoverageV1", reference("Root")),
                query("RangeV1", reference("Root")),
                command("Describe", reference("Group")),
                command("TrackV1", id("Tracker")),
                command("TrackRootV1", reference("Root")),
                command("DescribeResourceV1", reference("ResourceSegment")),
                Operation {
                    produces: vec!["archive/delivery-quote/2".into()],
                    ..query("StockQuote", reference("Block"))
                },
                Operation {
                    produces: vec!["archive/delivery-quote/2".into()],
                    ..query("DeliveryQuote", reference("Block"))
                },
                Operation {
                    requires: vec!["archive/delivery-quote/2".into()],
                    ..acknowledged("Fetch", reference("Block"), "archive/dispatched/1")
                },
                Operation {
                    requires: vec!["swarm/block-order/2".into(), "payment/reservation/1".into()],
                    ..acknowledged("FundedFetch", reference("Block"), "archive/dispatched/1")
                },
                Operation {
                    requires: vec![
                        "archive/dispatched/1".into(),
                        "swarm/block-verified/1".into(),
                    ],
                    ..acknowledged("Settle", reference("Order"), "payment/posting/1")
                },
            ],
        ),
        profile(
            COMMUNITY,
            vec![
                query("Status", Service),
                command("SetSeat", id("Person")),
                command("Publish", reference("IdsItem")),
                query("Inspect", reference("IdsItem")),
                query("Open", reference("IdsItem")),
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
                command("ClearArchive", reference("Order")),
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
                requires: vec!["archive/inventory/1".into()],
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
                command("StreamGet", reference("Terms")),
                query("StreamBalance", reference("Terms")),
                command("Request", reference("Terms")),
                command("Report", reference("Terms")),
                command("FileLookup", reference("Terms")),
                query("Statement", reference("Terms")),
            ],
        ),
        profile(
            "custody/2",
            vec![
                command("Accept", reference("Agreement")),
                command("AcceptFunded", reference("Agreement")),
                command("Put", reference("Agreement")),
                command("Finish", reference("Agreement")),
                command("End", reference("Agreement")),
                command("Fetch", reference("Block")),
                command("Acknowledge", reference("Block")),
                command("Audit", reference("Agreement")),
                query("Status", reference("Agreement")),
                query("Have", reference("Root")),
                query("Quotes", reference("Block")),
            ],
        ),
        profile(
            MEMBERSHIP,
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
        for_role(&self.profile)
    }
}

pub fn for_role(role: &str) -> Option<&'static ServiceProfile> {
    find(match role {
        "calculator" => "addition/1",
        "community" => COMMUNITY,
        "runner" => "file-inspection/1",
        "archive" | "archive-b" => ARCHIVE,
        "delegate" => MEMBERSHIP,
        "network" => IRS,
        "ids" => IDS,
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
