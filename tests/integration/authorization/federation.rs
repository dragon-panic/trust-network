use super::*;
use serde::{Deserialize, Serialize};
use trust_network::{
    federation::{IdentityLink, Mandate, Sponsorship, Synchronize},
    group::{Action, Change},
    resolution::Registration,
};

#[derive(Serialize, Deserialize)]
struct Vectors {
    mandate: Signed<Mandate>,
    application: Signed<Registration>,
    evidence: [Signed<Sponsorship>; 3],
    requests: [Signed<Synchronize>; 3],
    visits: [Signed<Change>; 3],
    links: [Signed<IdentityLink>; 2],
}

#[test]
fn private_sponsorship_has_no_foreign_key_or_placement_in_group_changes() -> Result<()> {
    let bytes = include_bytes!("../../../interop/federation.json");
    let v: Vectors = serde_json::from_slice(bytes)?;
    assert_eq!(serde_json::to_vec(&v)?, bytes[..bytes.len() - 1]);
    let local = v.mandate.issuer;
    let policy = &v.mandate.body;
    let lee = v.application.issuer;
    v.application.verify(lee)?;
    assert_eq!(v.application.body.recovery, local);
    let counterfeit = Wallet::for_id(local.id)?.credential();
    for (i, evidence) in v.evidence.iter().enumerate() {
        let request = &v.requests[i];
        let visit = &v.visits[i];
        let terms = &evidence.body;
        assert_eq!(terms.application, v.application.reference()?);
        assert_eq!(terms.purpose, Address::of(b"Visiting Students"));
        Synchronize::verify(local, &v.mandate, evidence, request, terms.through)?;
        assert!(Synchronize::verify(counterfeit, &v.mandate, evidence, request, 1).is_err());
        assert!(
            Synchronize::verify(local, &v.mandate, evidence, &v.requests[(i + 1) % 3], 1).is_err()
        );
        assert_eq!(
            Synchronize::verify(local, &v.mandate, evidence, request, terms.through + 1).is_ok(),
            terms.withdraw
        );
        assert!(
            Synchronize::verify(local, &v.mandate, evidence, request, policy.through + 1).is_err()
        );
        visit.verify(policy.group)?;
        assert_eq!(visit.body.network, local);
        assert_eq!(visit.body.provider, policy.provider);
        assert_eq!(
            visit.body.action,
            Action::Visit {
                member: lee.id,
                slot: Id::from_bytes([8; 16]),
                serial: terms.revision,
                through: (!terms.withdraw).then_some(terms.through)
            }
        );
        assert_eq!(
            visit.body.permission(),
            Permission::Command(if terms.withdraw { "Remove" } else { "Admit" }.into())
        );
        let mut changed = visit.clone();
        changed.body.action = Action::Admit(lee.id);
        assert!(changed.verify(policy.group).is_err());
    }
    let [forward, reverse] = v.links;
    forward.verify(reverse.body.counterpart)?;
    reverse.verify(forward.body.counterpart)?;
    assert_eq!(forward.body.network, policy.sponsor);
    assert_eq!(reverse.body.network, local);
    assert_eq!(forward.body.peer, reverse.body.network);
    assert_eq!(reverse.body.peer, forward.body.network);
    assert_eq!(forward.body.purpose, reverse.body.purpose);
    assert_eq!(reverse.issuer, lee);
    Ok(())
}
