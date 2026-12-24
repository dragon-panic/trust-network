use super::*;
use serde::{Deserialize, Serialize};
use trust_network::{
    Credential,
    authorization::{Membership, Subject},
    group::{Action, Change, Request},
};

#[derive(Serialize, Deserialize)]
struct Vectors {
    network: Credential,
    provider: Credential,
    group: Credential,
    owner: Credential,
    changes: [Signed<Change>; 3],
    grant: Signed<Grant>,
    withdrawal: Signed<Revoke>,
}

#[test]
fn independent_group_signatures_bind_the_network_and_the_actual_editor() -> Result<()> {
    let bytes = include_bytes!("../../../interop/groups.json");
    let v: Vectors = serde_json::from_slice(bytes)?;
    assert_eq!(serde_json::to_vec(&v)?, bytes[..bytes.len() - 1]);
    let collection = profiles::find(profiles::COLLECTION).unwrap();
    let service = Id::from_bytes([2; 16]);
    let scope = Scope::Id("Collection".into(), Id::from_bytes([8; 16]));
    collection.verify_grant(&v.grant, v.owner, v.network, service, &scope)?;
    let home = Wallet::for_id(v.network.id)?.credential();
    assert!(
        collection
            .verify_grant(&v.grant, v.owner, home, service, &scope)
            .is_err()
    );
    assert_eq!(
        v.grant.body.subject,
        Subject::MembersOf(v.group.id, Membership::Direct)
    );
    let publish = Permission::Command(profiles::PUBLISH.into());
    assert!(v.grant.body.permits(&publish, 100));
    assert!(!v.grant.body.permits(&publish, 101));
    assert!(!v.grant.body.covers(v.group.id, &publish, 100));
    assert!(v.grant.body.subject.identity().is_err());
    v.withdrawal.verify(v.owner)?;
    assert_eq!(v.withdrawal.body.grant, v.grant.reference()?);
    for (n, change) in v.changes.iter().enumerate() {
        change.verify(v.group)?;
        assert_eq!(change.body.network, v.network);
        assert_eq!(change.body.provider, v.provider);
        assert_eq!(change.body.revision, n as u64 + 1);
        assert_eq!(change.body.group, v.group.id);
        let mut other = change.clone();
        other.body.network = home;
        assert!(other.verify(v.group).is_err());
    }
    assert_eq!(v.changes[1].body.actor, v.owner.id);
    assert_eq!(
        v.changes[1].body.action,
        Action::Admit(Id::from_bytes([6; 16]))
    );
    Ok(())
}

#[test]
fn members_cannot_use_a_right_issued_to_the_group_itself() -> Result<()> {
    let group = Id::new()?;
    let jo = Id::new()?;
    let owner = Wallet::new()?;
    let network = Wallet::new()?.credential();
    let item = trust_network::resources::Collection::named(owner.id(), "letters")
        .item(Address::of(b"water"));
    let right = Permission::Query("Read".into());
    let grant = Grant {
        network,
        issuance: Id::new()?,
        subject: Subject::Identity(group),
        service: Id::new()?,
        profile: profiles::IDS.into(),
        scope: item.scope()?,
        rights: Rights::Direct(vec![right.clone()]),
        through: 100,
    };
    let issue = |body| {
        profiles::find(profiles::IDS).unwrap().verify_grant(
            &owner.sign(body)?,
            owner.credential(),
            network,
            grant.service,
            &grant.scope,
        )
    };
    issue(grant.clone())?;
    assert!(grant.covers(group, &right, 100));
    assert!(!grant.covers(jo, &right, 100));
    assert!(
        issue(Grant {
            subject: Subject::MembersOf(group, Membership::Direct),
            ..grant.clone()
        })
        .is_err()
    );
    for groups in [
        vec![],
        vec![group, group],
        (0..17).map(|i| Id::from_bytes([i; 16])).collect(),
    ] {
        assert!(Request::CheckGroups { groups, member: jo }.limit().is_err());
    }
    Ok(())
}
