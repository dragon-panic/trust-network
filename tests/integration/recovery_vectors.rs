use anyhow::Result;
use trust_network::{
    Signed,
    recovery::{Outcome, Reply, Request},
};
#[test]
fn independent_recovery_statements() -> Result<()> {
    type Pair = (Signed<Request>, Signed<Reply>);
    let pairs: Vec<Pair> =
        serde_json::from_str(include_str!("../../interop/recovery_vectors.json"))?;
    assert_eq!(pairs.len(), 12);
    let service = pairs[0].1.issuer;
    for (request, reply) in pairs {
        request.verify(request.issuer)?;
        reply.verify(service)?;
        reply.body.check(&request)?;
        let mut damaged = request.clone();
        damaged.body.id = trust_network::Id::new()?;
        assert!(damaged.verify(request.issuer).is_err());
        assert!(reply.body.check(&damaged).is_err());
        assert!(reply.verify(request.issuer).is_err());
        let mut altered = reply.clone();
        altered.signature[0] ^= 1;
        assert!(altered.verify(service).is_err());
        match &mut altered.body.outcome {
            Outcome::Stored(receipt) => receipt.body.length += 1,
            Outcome::Snapshot { data, .. } => data[0] ^= 1,
            Outcome::ChallengeIssued(challenge) => challenge.body.through += 1,
            _ => continue,
        }
        assert!(altered.body.check(&request).is_err());
    }
    Ok(())
}
