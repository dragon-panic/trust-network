//! Profile and claim semantics exercised through the public SDK.
#[path = "authorization/channel_vectors.rs"]
mod channel_vectors;
#[path = "authorization/federation.rs"]
mod federation;
#[path = "authorization/groups.rs"]
mod groups;
#[path = "authorization/inventory.rs"]
mod inventory;
#[path = "authorization/opening.rs"]
mod opening;
#[path = "authorization/permits.rs"]
mod permits;
use trust_network::{
    Address, Descriptor, Id, Result, Signed, Statement, Wallet,
    authorization::{
        Grant, KeyRule, Operation, Permission, Resource, ResourceDefinition, Revoke, Rights, Role,
        Scope, ServiceProfile,
    },
    profiles,
};

#[test]
fn local_read_limits_match_only_the_selected_profile_query() -> Result<()> {
    use trust_network::{authorization::CircuitLimit, resources::Collection};

    let notes = Collection::named(Id::new()?, "notes");
    let friday = notes.item(Address::of(b"Friday"));
    let lookup = CircuitLimit::lookup(notes)?;
    let read = CircuitLimit::item(friday)?;
    assert_eq!(
        lookup.capabilities,
        [(
            Permission::Query("ResolveCollection".into()),
            notes.scope()?
        )]
    );
    assert_eq!(
        read.capabilities,
        [(Permission::Query("Read".into()), friday.scope()?)]
    );
    for (profile, limit) in [(profiles::IRS, lookup), (profiles::IDS, read)] {
        let (permission, Scope::Reference(kind, _)) = &limit.capabilities[0] else {
            panic!("expected a reference scope")
        };
        assert!(
            profiles::find(profile)
                .unwrap()
                .operations
                .iter()
                .any(|op| &op.permission == permission
                    && op.resource == Resource::Reference(kind.clone()))
        );
        for service in profiles::PROFILES.iter() {
            assert_eq!(limit.supported(&service.name), profile == service.name);
        }
        let mut duplicate = limit.clone();
        duplicate.capabilities.extend(limit.capabilities);
        assert!(!duplicate.supported(profile));
    }
    for malformed in [
        r#"{}"#,
        r#"{"capabilities":null}"#,
        r#"{"capabilities":[],"owner":true}"#,
    ] {
        assert!(serde_json::from_str::<CircuitLimit>(malformed).is_err());
    }
    Ok(())
}

#[test]
fn profiles_declare_unambiguous_permissions_and_public_events() -> Result<()> {
    let mut names = std::collections::BTreeSet::new();
    for profile in profiles::PROFILES.iter() {
        assert!(names.insert(&profile.name));
        profile.validate()?;
        assert_eq!(profiles::find(&profile.name), Some(profile));
        let signed = Wallet::new()?.sign(profile.clone())?;
        let copy: Signed<ServiceProfile> = serde_json::from_slice(&serde_json::to_vec(&signed)?)?;
        copy.verify(signed.issuer)?;
        assert_eq!(copy.reference()?, signed.reference()?);
    }
    let descriptor = Descriptor {
        profile: "collection".into(),
        description: String::new(),
    };
    let mut profile = descriptor.permissions().unwrap().clone();
    let event = profile
        .operations
        .iter_mut()
        .find(|op| op.permission == Permission::Subscribe("EditionPublished".into()))
        .unwrap();
    assert_eq!(
        event.event_schema.as_deref(),
        Some(collection::Edition::SCHEMA)
    );
    event.event_schema = None;
    assert!(profile.validate().is_err());
    let mut duplicate = descriptor.permissions().unwrap().clone();
    duplicate.operations.push(duplicate.operations[0].clone());
    assert!(duplicate.validate().is_err());
    assert!(profiles::find("collection/2").is_none());
    Ok(())
}

#[test]
fn each_bundled_service_has_a_permission_vocabulary() -> Result<()> {
    for entry in std::fs::read_dir("../services")? {
        let path = entry?.path();
        if !path.join("Cargo.toml").exists() {
            continue;
        }
        let service = path.file_name().unwrap().to_str().unwrap();
        let context = match service {
            "archive" => {
                assert!(profiles::find(profiles::ARCHIVE).is_some());
                continue;
            }
            "calculator" => {
                assert_eq!(profiles::for_role(service).unwrap().name, "addition/1");
                "addition"
            }
            "circuit" => "ncs",
            "directory" => "identity-directory",
            "record-directory" => "directory",
            "identity" => {
                assert!(profiles::find(profiles::IDS).is_some());
                continue;
            }
            "file-inspection" => {
                assert_eq!(
                    profiles::for_role("runner").unwrap().name,
                    "file-inspection/1"
                );
                service
            }
            // The host serves the ordinary IRS and IDS vocabularies.
            "service-host" => {
                assert_eq!(service_host::role_profile("network")?, profiles::IRS);
                assert_eq!(service_host::role_profile("ids")?, profiles::IDS);
                continue;
            }
            // Live transit authorizes a path under a signed budget. It adds
            // no hosted endpoint or permission on the queued relay service.
            "transit" => {
                assert_eq!(transit::budget::Delegation::SCHEMA, "tn/transit-budget/1");
                assert!(profiles::for_role(service).is_none());
                continue;
            }
            other => other,
        };
        assert!(
            profiles::find(&format!("{context}/1")).is_some(),
            "{service} needs a profile"
        );
    }
    Ok(())
}

#[test]
fn independent_profile_can_define_an_exact_reference_scope() -> Result<()> {
    let network = Wallet::new()?.credential();
    let provider = Wallet::new()?;
    let owner = Wallet::new()?;
    let permission = Permission::Query("ViewProof".into());
    let profile = provider.sign(ServiceProfile {
        name: "printer/proofs/1".into(),
        subjects: vec![trust_network::authorization::SubjectForm::Identity],
        resources: vec![ResourceDefinition {
            resource: Resource::Reference("Proof".into()),
            key: KeyRule::Sha256Raw {
                input_schema: "printer/proof-bytes/1".into(),
            },
        }],
        operations: vec![Operation {
            permission: permission.clone(),
            resource: Resource::Reference("Proof".into()),
            event_schema: None,
            requires: vec![],
            optional: vec![],
            produces: vec!["printer/proof-bytes/1".into()],
        }],
    })?;
    profile.verify(provider.credential())?;
    profile.body.validate()?;
    let scope = profile.body.resources[0].raw_scope(b"first proof")?;
    assert_eq!(
        scope,
        Scope::Reference("Proof".into(), Address::of(b"first proof"))
    );
    let mut altered = profile.clone();
    altered.body.resources[0].key = KeyRule::Address;
    assert!(altered.verify(provider.credential()).is_err());
    altered.body.resources.clear();
    assert!(altered.body.validate().is_err());
    let mut invalid = profile.body.clone();
    invalid.operations[0]
        .optional
        .push("printer/unversioned".into());
    assert!(invalid.validate().is_err());
    let grant = owner.sign(Grant {
        issuance: Id::new()?,
        network,
        subject: Id::new()?.into(),
        service: provider.id(),
        profile: profile.body.name.clone(),
        scope: scope.clone(),
        rights: Rights::Direct(vec![permission]),
        through: 42,
    })?;
    let check = |target: &Scope| {
        profile
            .body
            .verify_grant(&grant, owner.credential(), network, provider.id(), target)
    };
    check(&scope)?;
    assert!(check(&profile.body.resources[0].raw_scope(br#""first proof""#)?).is_err());
    assert!(check(&Scope::Reference("Proof".into(), Address::of(b"revision"))).is_err());
    assert!(check(&Scope::Service).is_err());
    Ok(())
}

#[test]
fn role_is_pinned_and_the_target_comes_from_the_relying_service() -> Result<()> {
    let owner = Wallet::new()?;
    let jo = Wallet::new()?;
    let profile = profiles::find("collection/1").unwrap();
    let network = Wallet::new()?.credential();
    let service = Id::new()?;
    let scope = Scope::Id("Collection".into(), Id::new()?);
    let query = Permission::Query("GetEdition".into());
    let role = Role {
        profile: profile.name.clone(),
        name: "Reader".into(),
        version: 1,
        permissions: vec![query.clone()],
    };
    let grant = Grant {
        issuance: Id::new()?,
        network,
        subject: jo.id().into(),
        service,
        profile: profile.name.clone(),
        scope: scope.clone(),
        rights: Rights::Role(owner.sign(role.clone())?),
        through: 20,
    };
    let signed = owner.sign(grant.clone())?;
    let copy: Signed<Grant> = serde_json::from_slice(&serde_json::to_vec(&signed)?)?;
    profile.verify_grant(&copy, owner.credential(), network, service, &scope)?;
    // Expand the verified role before opening. Only concrete requests
    // and the approved resource appear on this circuit.
    let requested = trust_network::authorization::CircuitLimit {
        capabilities: copy
            .body
            .rights
            .permissions()
            .iter()
            .map(|permission| (permission.clone(), scope.clone()))
            .collect(),
    };
    let request = trust_network::authorization::LimitRequest::new(&profile.name, &requested)?;
    assert_eq!(
        request.validate(&profile.name)?.capabilities,
        [(query.clone(), scope.clone())]
    );
    assert!(!serde_json::to_string(&request)?.contains("Reader"));
    assert_eq!(signed.reference()?, copy.reference()?);
    assert!(copy.body.covers(jo.id(), &query, 20));
    assert!(!copy.body.covers(jo.id(), &query, 21));
    assert!(!copy.body.covers(owner.id(), &query, 20));
    assert!(
        !copy
            .body
            .covers(jo.id(), &Permission::Command("GetEdition".into()), 20)
    );
    assert!(
        profile
            .verify_grant(&copy, jo.credential(), network, service, &scope)
            .is_err()
    );
    assert!(
        profile
            .verify_grant(&copy, owner.credential(), network, Id::new()?, &scope)
            .is_err()
    );
    assert!(
        profile
            .verify_grant(&copy, owner.credential(), network, service, &Scope::Service)
            .is_err()
    );

    let mut altered = copy.clone();
    let Rights::Role(inner) = &mut altered.body.rights else {
        unreachable!()
    };
    inner
        .body
        .permissions
        .push(Permission::Command("PublishEdition".into()));
    assert!(altered.verify(owner.credential()).is_err());
    let check = |value: Grant| -> Result<()> {
        profile.verify_grant(
            &owner.sign(value)?,
            owner.credential(),
            network,
            service,
            &scope,
        )
    };
    assert!(check(altered.body).is_err());
    assert!(
        check(Grant {
            rights: Rights::Role(jo.sign(role.clone())?),
            ..grant.clone()
        })
        .is_err()
    );
    assert!(
        check(Grant {
            rights: Rights::Role(owner.sign(Role {
                profile: "other/1".into(),
                ..role
            })?),
            ..grant.clone()
        })
        .is_err()
    );
    assert!(
        check(Grant {
            profile: "other/1".into(),
            ..grant.clone()
        })
        .is_err()
    );
    for rights in [
        vec![],
        vec![query.clone(), query.clone()],
        vec![Permission::Query("Unknown".into())],
    ] {
        assert!(
            check(Grant {
                rights: Rights::Direct(rights),
                ..grant.clone()
            })
            .is_err()
        );
    }
    let wrong_kind = Scope::Reference("Collection".into(), Address::of(b"cut"));
    let wrong = owner.sign(Grant {
        scope: wrong_kind.clone(),
        ..grant
    })?;
    assert!(
        profile
            .verify_grant(&wrong, owner.credential(), network, service, &wrong_kind)
            .is_err()
    );
    let mut withdrawal = owner.sign(Revoke {
        grant: signed.reference()?,
    })?;
    withdrawal.body.grant = wrong.reference()?;
    assert!(withdrawal.verify(owner.credential()).is_err());
    Ok(())
}

#[test]
fn withdrawal_commands_advertise_the_signed_receipt() {
    let receipt = trust_network::authorization::RevocationReceipt::SCHEMA;
    for (profile, command, schema) in [
        ("collection/1", "Revoke", receipt),
        ("ids/2", "Withdraw", receipt),
        ("keydesk/1", "Withdraw", receipt),
        ("membership/1", "RevokeDelegation", receipt),
        ("file-inspection/1", "Revoke", "function/revocation/1"),
        (
            "identity-directory/1",
            "PermitLookup",
            trust_network::resolution::LookupPermission::SCHEMA,
        ),
        ("ncs/1", "Permit", trust_network::ConnectPermission::SCHEMA),
    ] {
        let permission = Permission::Command(command.into());
        let op = profiles::find(profile)
            .unwrap()
            .operations
            .iter()
            .find(|op| op.permission == permission)
            .unwrap();
        assert_eq!(op.produces, [schema]);
    }
}

#[test]
fn directory_and_irs_withdrawals_have_distinct_authority() -> Result<()> {
    let network = Descriptor {
        profile: "network".into(),
        description: String::new(),
    };
    let irs = network.permissions().unwrap();
    assert_eq!(irs.name, "identity-directory/1");
    assert!(profiles::find("tracking/1").is_none());
    let directory = profiles::find("directory/1").unwrap();
    for right in [
        Permission::Query("ResolveCollection".into()),
        Permission::Command("PermitLookup".into()),
    ] {
        for profile in profiles::PROFILES.iter() {
            assert_eq!(
                profile.operations.iter().any(|o| o.permission == right),
                profile == irs
            );
        }
    }
    let owner = Wallet::new()?;
    let network = Wallet::new()?.credential();
    let service = Id::new()?;
    let peer = Scope::Id("Network".into(), Id::new()?);
    let key = Scope::Reference("DirectoryKey".into(), Address::of(b"opaque"));
    for (from, to, scope) in [(irs, directory, peer), (directory, irs, key)] {
        let grant = owner.sign(Grant {
            issuance: Id::new()?,
            network,
            service,
            profile: from.name.clone(),
            subject: Id::new()?.into(),
            scope: scope.clone(),
            rights: Rights::Direct(vec![Permission::Command("Withdraw".into())]),
            through: 2_100_000_000,
        })?;
        from.verify_grant(&grant, owner.credential(), network, service, &scope)?;
        assert!(
            to.verify_grant(&grant, owner.credential(), network, service, &scope)
                .is_err()
        );
        assert!(
            from.verify_grant(&grant, owner.credential(), network, Id::new()?, &scope)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn ids_limits_accept_only_implemented_permission_and_scope_pairs() -> Result<()> {
    use trust_network::{
        authorization::CircuitLimit,
        resources::{Collection, Target},
    };
    let notes = Collection::named(Id::new()?, "notes");
    let item = notes.item(Address::of(b"Friday"));
    let mut limit = CircuitLimit {
        capabilities: Vec::new(),
    };
    assert!(limit.supported(profiles::IDS));
    for target in [Target::Item(item), Target::Collection(notes)] {
        for permission in [target.read(), target.submit(), target.subscribe()] {
            limit.capabilities.push((permission, target.scope()?));
        }
    }
    assert!(limit.supported(profiles::IDS));
    assert!(!limit.supported(profiles::IRS));
    for invalid in [
        (Permission::Query("Submit".into()), item.scope()?),
        (Permission::Command("Submit".into()), notes.scope()?),
        (Permission::Query("Public".into()), item.scope()?),
        (Permission::Subscribe("ItemChanged".into()), notes.scope()?),
        limit.capabilities[0].clone(),
    ] {
        limit.capabilities.push(invalid);
        assert!(!limit.supported(profiles::IDS));
        limit.capabilities.pop();
    }
    for key in 0..11 {
        limit
            .capabilities
            .extend(CircuitLimit::item(notes.item(Address::of(&[key])))?.capabilities);
        assert_eq!(limit.supported(profiles::IDS), key < 10);
    }
    Ok(())
}
