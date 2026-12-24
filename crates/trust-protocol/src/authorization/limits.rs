//! A restriction is a ceiling on an authenticated session. The service still
//! decides whether the caller has the required authority at each use.
use super::{Operation, Permission, Scope};
use crate::{
    profiles::{self, CHANNEL, COLLECTION, CONTRIBUTIONS, GROUP, IDS, IRS},
    resources::{Collection, Item, Target},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CircuitLimit {
    pub capabilities: Vec<(Permission, Scope)>,
}

impl CircuitLimit {
    pub fn lookup(collection: Collection) -> Result<Self> {
        Ok(Self {
            capabilities: vec![(
                Permission::Query("ResolveCollection".into()),
                collection.scope()?,
            )],
        })
    }

    pub fn item(item: Item) -> Result<Self> {
        Ok(Self {
            capabilities: vec![(Target::Item(item).read(), item.scope()?)],
        })
    }

    pub(crate) fn supports_profile(profile: &str) -> bool {
        matches!(
            profile,
            IRS | IDS | CONTRIBUTIONS | COLLECTION | GROUP | CHANNEL
        )
    }

    pub fn supported(&self, profile: &str) -> bool {
        Self::supports_profile(profile)
            && self.capabilities.len()
                <= if profile == IRS {
                    1
                } else {
                    LimitRequest::MAX_ENTRIES
                }
            && self.capabilities.iter().enumerate().all(|(index, pair)| {
                !self.capabilities[..index].contains(pair) && operation(profile, pair).is_some()
            })
    }
}

// Only advertise operations whose handlers enforce their circuit scope.
// The registry defines the exact interaction pattern, resource and event.
fn operation(
    profile: &str,
    (permission, scope): &(Permission, Scope),
) -> Option<&'static Operation> {
    match (profile, permission.name()) {
        (IRS, "ResolveCollection")
        | (IDS, "Read" | "List" | "Submit" | "SubmitAny" | "ItemChanged" | "CollectionChanged")
        | (COLLECTION | CONTRIBUTIONS | GROUP | CHANNEL, _) => {}
        _ => return None,
    }
    let resource = scope.resource();
    profiles::find(profile)?
        .operations
        .iter()
        .find(|op| op.permission == *permission && op.resource == resource)
}

/// The first encrypted command and the exact value echoed on acceptance.
/// Entries retain caller order. The third element is the profile's event
/// schema for a subscription and an explicit null otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitRequest {
    schema: String,
    service_profile: String,
    capabilities: Vec<(Permission, Scope, Option<String>)>,
}

impl LimitRequest {
    const SCHEMA: &str = "ncs/limit/1";
    pub const MAX_ENTRIES: usize = 16;
    /// Compact JSON for the command body, excluding the frame.
    pub const MAX_BYTES: usize = 8192;
    /// Bound the whole encrypted packet before decoding either direction.
    pub const MAX_FRAME: usize = Self::MAX_BYTES + 512;

    pub fn new(profile: &str, limit: &CircuitLimit) -> Result<Self> {
        ensure!(limit.supported(profile), "unsupported circuit limit");
        let mut capabilities = Vec::with_capacity(limit.capabilities.len());
        for pair in &limit.capabilities {
            let op = operation(profile, pair).context("unsupported circuit limit")?;
            capabilities.push((pair.0.clone(), pair.1.clone(), op.event_schema.clone()));
        }
        let request = Self {
            schema: Self::SCHEMA.into(),
            service_profile: profile.into(),
            capabilities,
        };
        ensure!(
            serde_json::to_vec(&request)?.len() <= Self::MAX_BYTES,
            "oversize circuit limit"
        );
        Ok(request)
    }

    /// Use the profile from the signed opening, even for an empty ceiling.
    pub fn validate(&self, profile: &str) -> Result<CircuitLimit> {
        ensure!(
            self.schema == Self::SCHEMA
                && self.service_profile == profile
                && self.capabilities.len() <= Self::MAX_ENTRIES,
            "unsupported circuit limit"
        );
        let limit = CircuitLimit {
            capabilities: self
                .capabilities
                .iter()
                .map(|(permission, scope, _)| (permission.clone(), scope.clone()))
                .collect(),
        };
        ensure!(
            *self == Self::new(profile, &limit)?,
            "unsupported circuit limit"
        );
        Ok(limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Id;

    #[test]
    fn only_an_explicit_empty_array_can_deny_all() -> Result<()> {
        let empty = CircuitLimit {
            capabilities: vec![],
        };
        for profile in [IRS, IDS, CONTRIBUTIONS, COLLECTION] {
            let request = LimitRequest::new(profile, &empty)?;
            assert_eq!(request.validate(profile)?, empty);
            let mut body = serde_json::to_value(&request)?;
            for key in ["schema", "service_profile", "capabilities"] {
                let mut missing = body.clone();
                missing.as_object_mut().unwrap().remove(key);
                assert!(serde_json::from_value::<LimitRequest>(missing).is_err());
            }
            body["capabilities"] = serde_json::Value::Null;
            assert!(serde_json::from_value::<LimitRequest>(body).is_err());
        }
        let mut request = LimitRequest::new(IDS, &empty)?;
        assert!(request.validate(IRS).is_err());
        request.schema = "ncs/limit/2".into();
        assert!(request.validate(IDS).is_err());
        assert!(LimitRequest::new(profiles::ARCHIVE, &empty).is_err());
        Ok(())
    }

    #[test]
    fn contribution_openings_require_their_own_limit() -> Result<()> {
        let signer = crypto::Wallet::new()?;
        let service = crypto::Wallet::new()?.credential();
        let network = crypto::Wallet::new()?.credential();
        assert!(crate::Opening::begin(network, &signer, service, CONTRIBUTIONS).is_err());
        crate::Opening::restricted(network, &signer, service, CONTRIBUTIONS)?;
        let collection = Collection::named(signer.id(), "activity");
        let limit = CircuitLimit {
            capabilities: vec![
                (Permission::Command("Append".into()), collection.scope()?),
                (Permission::Query("History".into()), collection.scope()?),
            ],
        };
        let request = LimitRequest::new(CONTRIBUTIONS, &limit)?;
        assert_eq!(request.validate(CONTRIBUTIONS)?, limit);
        assert!(request.validate(IDS).is_err());
        assert!(!limit.supported(IDS));
        for pair in [
            (Permission::Query("Append".into()), collection.scope()?),
            (Permission::Command("SubmitAny".into()), collection.scope()?),
            (Permission::Command("Append".into()), Scope::Service),
        ] {
            assert!(
                !CircuitLimit {
                    capabilities: vec![pair]
                }
                .supported(CONTRIBUTIONS)
            );
        }
        Ok(())
    }

    #[test]
    fn service_checks_each_event_and_scope_against_its_own_profile() -> Result<()> {
        let scope = Scope::Id("Collection".into(), Id::new()?);
        let selections = CircuitLimit {
            capabilities: vec![
                (
                    Permission::Subscribe(profiles::PUBLISHED.into()),
                    scope.clone(),
                ),
                (Permission::Query(profiles::CURRENT.into()), scope),
            ],
        };
        let request = LimitRequest::new(COLLECTION, &selections)?;
        assert_eq!(request.validate(COLLECTION)?, selections);
        let mut changed = request.clone();
        changed.capabilities[0].2 = None;
        assert!(changed.validate(COLLECTION).is_err());
        changed.capabilities[0].2 = Some(crate::resources::Notice::SCHEMA.into());
        assert!(changed.validate(COLLECTION).is_err());
        let mut changed = request.clone();
        changed.capabilities[1].2 = changed.capabilities[0].2.clone();
        assert!(changed.validate(COLLECTION).is_err());
        let mut changed = request.clone();
        changed.capabilities[1].1 = Scope::Service;
        assert!(changed.validate(COLLECTION).is_err());
        let mut changed = request.clone();
        changed.capabilities[1].0 = Permission::Command(profiles::CURRENT.into());
        assert!(changed.validate(COLLECTION).is_err());
        let mut changed = request.clone();
        changed.capabilities.push(request.capabilities[1].clone());
        assert!(changed.validate(COLLECTION).is_err());
        Ok(())
    }

    #[test]
    fn limit_counts_are_bounded_on_both_sides() -> Result<()> {
        let collection = Collection::named(Id::new()?, "letters");
        let mut lookup = CircuitLimit::lookup(collection)?;
        lookup.capabilities.extend(
            CircuitLimit::lookup(Collection::named(collection.subject, "other"))?.capabilities,
        );
        assert!(LimitRequest::new(IRS, &lookup).is_err());
        let entry = || -> Result<_> {
            let target = Target::Collection(Collection::named(Id::new()?, "notes"));
            Ok((target.subscribe(), target.scope()?))
        };
        let mut limit = CircuitLimit {
            capabilities: (0..LimitRequest::MAX_ENTRIES)
                .map(|_| entry())
                .collect::<Result<_>>()?,
        };
        let mut message = LimitRequest::new(IDS, &limit)?;
        assert_eq!(message.validate(IDS)?, limit);
        assert!(serde_json::to_vec(&message)?.len() <= LimitRequest::MAX_BYTES);
        let extra = entry()?;
        message.capabilities.push((
            extra.0.clone(),
            extra.1.clone(),
            message.capabilities[0].2.clone(),
        ));
        assert!(message.validate(IDS).is_err());
        limit.capabilities.push(extra);
        assert!(LimitRequest::new(IDS, &limit).is_err());
        Ok(())
    }
}
