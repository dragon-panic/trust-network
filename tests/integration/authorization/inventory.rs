//! Keep the permission inventory in step with the SDK and the restricted opening.
use circuit::{Opening, Pattern};
use lab::Lab;
use std::{collections::BTreeSet, path::Path};
use trust_network::{
    Address, Id, Result,
    authorization::{CircuitLimit, LimitRequest, Resource, Scope},
    profiles,
};

const INVENTORY: &str = include_str!("../../../docs/protocols/permission-inventory.md");

fn example(resource: &Resource) -> Result<Scope> {
    Ok(match resource {
        Resource::Service => Scope::Service,
        Resource::Id(kind) => Scope::Id(kind.clone(), Id::new()?),
        Resource::Reference(kind) => Scope::Reference(kind.clone(), Address::of(b"selected")),
    })
}

#[test]
fn inventory_maps_every_operation_and_marks_only_supported_limits() -> Result<()> {
    let mut remaining: BTreeSet<_> = profiles::PROFILES.iter().map(|p| p.name.as_str()).collect();
    for row in INVENTORY.lines().filter(|line| line.starts_with("| `")) {
        let cells: Vec<_> = row.trim_matches('|').split('|').map(str::trim).collect();
        let [
            name,
            owner,
            commands,
            queries,
            events,
            checks,
            observations,
            tests,
        ] = cells[..]
        else {
            panic!("missing inventory column in {row}")
        };
        let name = name.trim_matches('`');
        assert!(remaining.remove(name), "unknown or repeated profile {name}");
        for link in [owner, tests] {
            let (_, target) = link.split_once("](").expect("link to enforcement or tests");
            let path = target.strip_suffix(')').expect("link target");
            assert!(
                Path::new("../docs/protocols").join(path).is_file(),
                "{name} has a broken link {link}"
            );
        }
        assert!(
            !checks.is_empty() && !observations.is_empty(),
            "incomplete inventory for {name}"
        );
        let profile = profiles::find(name).unwrap();
        for (pattern, column) in [
            (Pattern::Command, commands),
            (Pattern::Query, queries),
            (Pattern::Subscribe, events),
        ] {
            let mut expected = Vec::new();
            for op in profile
                .operations
                .iter()
                .filter(|op| op.permission.pattern() == pattern)
            {
                let limit = CircuitLimit {
                    capabilities: vec![(op.permission.clone(), example(&op.resource)?)],
                };
                let label = op.permission.name();
                expected.push(if limit.supported(name) {
                    format!("**{label}**")
                } else {
                    label.to_owned()
                });
            }
            let mut listed: Vec<_> = column.split_whitespace().filter(|s| *s != "—").collect();
            listed.sort_unstable();
            expected.sort_unstable();
            assert_eq!(listed, expected, "{name} {pattern:?}");
        }
    }
    assert!(
        remaining.is_empty(),
        "missing authorities for {remaining:?}"
    );
    Ok(())
}

#[test]
fn no_restricted_profile_can_fall_back_to_a_bare_caller() -> Result<()> {
    let root = std::env::temp_dir().join(format!("inventory-{}", Id::new()?));
    let lab = Lab::initialize(&root, true)?;
    let owner = lab.wallet("mira")?;
    let empty = CircuitLimit {
        capabilities: vec![],
    };
    for profile in profiles::PROFILES
        .iter()
        .filter(|p| empty.supported(&p.name))
    {
        let name = profile.name.as_str();
        let role = match name {
            profiles::IRS => "network",
            profiles::IDS | profiles::CONTRIBUTIONS | profiles::GROUP | profiles::CHANNEL => "ids",
            profiles::COLLECTION => "collection",
            _ => panic!("exercise the restricted handler for {name}"),
        };
        let provider = lab.wallet(role)?;
        let target = provider.credential();
        let opening =
            Opening::restricted(lab.wallet("network")?.credential(), &owner, target, name)?;
        let (mut server, welcome) =
            lab.ncs()?
                .accept(&lab.directory()?, &provider, &opening.request)?;
        let mut client = opening.finish(&welcome)?;
        let request = LimitRequest::new(name, &empty)?;
        let reply = server.bind_limit(&client.request(Pattern::Command, &request)?)?;
        let confirmation: Result<LimitRequest, String> =
            client.response(Pattern::Command, &reply)?;
        assert_eq!(confirmation, Ok(request));

        for op in &profile.operations {
            let permission = &op.permission;
            let pattern = permission.pattern();
            let scope = example(&op.resource)?;
            let frame = client.request(pattern, &())?;
            let reply = server.dispatch(&frame, |caller, (): ()| {
                assert!(caller.for_service(target, pattern).is_err());
                assert!(
                    caller
                        .for_capability(target, name, permission, &scope)
                        .is_err()
                );
                if name == profiles::IDS {
                    assert_eq!(
                        caller.for_ids(target, pattern)?,
                        (owner.credential(), Some(&empty))
                    );
                } else {
                    assert!(caller.for_ids(target, pattern).is_err());
                }
                if name == profiles::CONTRIBUTIONS {
                    assert_eq!(
                        caller.for_contributions(target, pattern)?,
                        (owner.credential(), &empty)
                    );
                } else {
                    assert!(caller.for_contributions(target, pattern).is_err());
                }
                // The IDS adapter must carry the limit into the owner check.
                // Collection must consult it even with admitted reads enabled.
                let denied = match (name, permission.name()) {
                    (profiles::CONTRIBUTIONS, "History") => {
                        let (actor, ceiling) = caller.for_contributions(target, pattern)?;
                        let network = lab.attachment.role("network")?;
                        let route = protocol::contributions::Route {
                            network: network.id,
                            collection: protocol::resources::Collection::named(
                                actor.id, "activity",
                            ),
                            provider: target,
                            assignment: 1,
                        };
                        let query = protocol::contributions::Request::History {
                            route,
                            after: 0,
                            limit: 1,
                        };
                        identity::collections::Collections::new(&lab.providers, &provider, network)
                            .with_limit(ceiling)
                            .handle_contribution(actor, query, |_| panic!("unexpected lookup"))
                            .unwrap_err()
                    }
                    (profiles::IDS, "List") => {
                        let notes =
                            protocol::resources::Collection::named(owner.id(), "media/watchlist/1");
                        service_host::endpoint::resources(
                            &lab,
                            &provider,
                            caller,
                            protocol::resources::Request::Describe(notes),
                        )
                        .unwrap_err()
                    }
                    (profiles::COLLECTION, profiles::CURRENT) => collection::Collection::at(
                        &lab.providers,
                        lab.attachment.role("network")?,
                        target,
                        owner.credential(),
                        lab.attachment.collection,
                    )
                    .current(caller)
                    .unwrap_err(),
                    _ => return Ok(()),
                };
                assert_eq!(denied.to_string(), "outside circuit limit");
                Ok(())
            })?;
            client.response::<()>(pattern, &reply)?;
        }
        server.close();
    }
    std::fs::remove_dir_all(root)?;
    Ok(())
}

// The wire vocabulary differs from the profile vocabulary. Require an
// explicit review when a handler gains a new way into a protected operation.
#[test]
fn operator_bootstrap_and_resource_requests_have_an_entry_point() {
    macro_rules! entries {
        ($request:path => $heading:literal, $($variant:ident),+ $(,)?) => {{
            use $request as Request;
            let _: fn(&Request) = |q| match q {
                $(Request::$variant { .. })|+ => (),
            };
            let section = INVENTORY.split_once(concat!("## ", $heading, "\n")).unwrap().1
                .split("\n## ").next().unwrap();
            $(
                let name = concat!("`", stringify!($variant), "`");
                assert!(section.contains(name), "missing {name} in {}", $heading);
            )+
        }};
    }
    entries!(client::local_operator::Request => "Local operator decisions",
        OfferFederation, ConsiderFederation, PeerAuthority, ReplacePeer, Permit, Offer, WithdrawOffer, Redeem,
        Enroll, EnrollService, Host, Admit, Lookup, Switch, Assign, SetStatus, CreateChannel, ManageChannel);
    entries!(client::Decision => "Bootstrap and public access",
        Observe, Resolve, Admit, Change, RegisterService, WithdrawService, Descriptor);
    entries!(client::direct::Request => "Bootstrap and public access", Challenge, Redeem);
    entries!(protocol::resolution::PrivateQuery => "What reaches a handler",
        Disclose, KeyHistory, One, List);
    entries!(protocol::resources::Request => "What reaches a handler",
        Release, Public, Checkpoint, History, Define, Describe, Stage, Submit, Part,
        ExportData, Read, Schema, List, Grant, Withdraw, Snapshot, Continue, Poll);
    entries!(protocol::contributions::Request => "What reaches a handler",
        Change, Append, History, Read, Notices);
    entries!(protocol::contributions::Action => "What reaches a handler",
        Define, Grant, Withdraw, Policy, Freeze, Share, Unshare, Retention, Prepare, Retire, CancelReplacement);
    entries!(client::launch::Request => "Local boundaries", Output, Open, Read, Deliver);
    entries!(trust_network::agent::Request => "Local boundaries",
        Secrets, Retention, Backup, Transfer, Reader, Private, Applications, ApplicationsAt, Manage,
        Choose, Activate, Check, ManagerReadTask, PrepareTask, ActivateTask, ReaderAs,
        PrivateAs, SignAs, List, Lock, Create, Import, Sign);
}
