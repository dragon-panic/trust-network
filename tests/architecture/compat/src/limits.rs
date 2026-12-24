//! Independent validation for the synthetic host's text operations.
use super::{Declaration, Effect, Feature, Refusal, matches_item};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Deserialize, Hash, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Operation {
    ListChannels,
    ViewChannel,
    PostChannel,
    SaveChannelFile,
    ReadSnapshot,
    ReadText,
    CreateText,
    ReviseText,
    ReturnReference,
    ListItems,
    ListApplications,
    ReviewApplication,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    profile: String,
    required: Vec<(Operation, String)>,
    optional: Vec<(Operation, String)>,
}

#[derive(Default)]
pub struct Limits {
    declared: HashSet<Operation>,
    supported: HashSet<Operation>,
}

impl Limits {
    pub fn inspect(d: &Declaration, features: &[Feature]) -> Result<Self, &'static str> {
        let Some(permissions) = &d.permissions else {
            if d.features
                .iter()
                .chain(&d.optional)
                .any(|feature| matches!(feature.as_str(), "text" | "library" | "applications"))
            {
                return Err("profile");
            }
            return Ok(Self::default());
        };
        if permissions.profile != "application-runtime/1" {
            return Err("profile");
        }
        let mut declared = HashSet::new();
        let mut supported = HashSet::new();
        for (op, scope) in permissions.required.iter().chain(&permissions.optional) {
            let (feature, expected) = match op {
                Operation::ListChannels => ("intents", "profile"),
                Operation::ViewChannel | Operation::PostChannel | Operation::SaveChannelFile => {
                    ("intents", "selected")
                }
                Operation::ReadSnapshot => ("text", "snapshot"),
                Operation::ReadText | Operation::ReviseText => ("text", "selected"),
                Operation::CreateText => ("text", "collection"),
                Operation::ListItems => ("library", "collection"),
                Operation::ListApplications => ("applications", "profile"),
                Operation::ReviewApplication => ("applications", "selected"),
                Operation::ReturnReference => ("text", "result"),
            };
            if scope != expected
                || !d.features.iter().chain(&d.optional).any(|f| f == feature)
                || !declared.insert(*op)
            {
                return Err("permission");
            }
            // This small host implements creation, return and content reads.
            if features.contains(&Feature::Text)
                && matches!(
                    op,
                    Operation::ReadText | Operation::CreateText | Operation::ReturnReference
                )
            {
                supported.insert(*op);
            }
        }
        if declared.contains(&Operation::ReadSnapshot) && declared.contains(&Operation::ReadText) {
            return Err("ambiguous read");
        }
        if permissions
            .required
            .iter()
            .any(|(op, _)| !supported.contains(op))
        {
            return Err("incompatible");
        }
        Ok(Self {
            declared,
            supported,
        })
    }

    pub fn check(&self, proposal: &Effect, current: Option<u64>) -> Result<(), Refusal> {
        let (op, reference) = match proposal {
            Effect::ReadText(item) if self.declared.contains(&Operation::ReadSnapshot) => {
                (Operation::ReadSnapshot, Some(item))
            }
            Effect::ReadText(item) => (Operation::ReadText, Some(item)),
            Effect::SaveText(write) => match &write.previous {
                Some(item) => (Operation::ReviseText, Some(item)),
                None => (Operation::CreateText, None),
            },
            Effect::Finish(Some(item)) => (Operation::ReturnReference, Some(item)),
            Effect::ListItems => (Operation::ListItems, None),
            _ => return Err(Refusal::Unavailable),
        };
        if !self.declared.contains(&op) {
            return Err(Refusal::Denied);
        }
        if !self.supported.contains(&op) {
            return Err(Refusal::Unavailable);
        }
        if reference.is_some_and(|item| !current.is_some_and(|token| matches_item(item, token))) {
            return Err(Refusal::Denied);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item;

    #[test]
    fn management_requests_need_a_host_with_inventory_support() {
        let mut manager: Declaration = serde_json::from_str(include_str!(
            "../../../../applications/fixtures/applications.json"
        ))
        .unwrap();
        assert!(matches!(
            Limits::inspect(&manager, &[]),
            Err("incompatible")
        ));
        let policy = manager.permissions.as_mut().unwrap();
        policy.optional.append(&mut policy.required);
        manager.optional.append(&mut manager.features);
        assert!(Limits::inspect(&manager, &[]).is_ok());
        manager.permissions.as_mut().unwrap().optional[0].1 = "selected".into();
        assert!(matches!(Limits::inspect(&manager, &[]), Err("permission")));
    }

    #[test]
    fn missing_text_policy_cannot_grant_a_read() {
        let mut declaration: Declaration = serde_json::from_str(include_str!(
            "../../../../applications/fixtures/reader.json"
        ))
        .unwrap();
        declaration.permissions = None;
        let limits = Limits::inspect(&declaration, &[Feature::Reading]).unwrap();
        assert_eq!(
            limits.check(&Effect::ReadText(item(3)), Some(3)),
            Err(Refusal::Denied)
        );
        declaration.optional.push("text".into());
        assert!(matches!(
            Limits::inspect(&declaration, &[Feature::Reading]),
            Err("profile")
        ));
    }

    #[test]
    fn unknown_optional_is_invalid_but_known_optional_can_be_unavailable() {
        let json = include_str!("../../../../applications/fixtures/notes.json");
        let declaration = serde_json::from_str(json).unwrap();
        let limits = Limits::inspect(&declaration, &[]).unwrap();
        assert_eq!(
            limits.check(&Effect::ReadText(item(3)), Some(3)),
            Err(Refusal::Unavailable)
        );
        assert!(
            serde_json::from_str::<Declaration>(&json.replace("read-text", "send-text")).is_err()
        );
        let snapshot = serde_json::from_str(include_str!(
            "../../../../applications/fixtures/observe.json"
        ))
        .unwrap();
        assert!(matches!(
            Limits::inspect(&snapshot, &[Feature::Text]),
            Err("incompatible")
        ));
        let wrong = serde_json::from_str(&json.replace("selected", "collection")).unwrap();
        assert!(Limits::inspect(&wrong, &[Feature::Text]).is_err());
    }

    #[test]
    fn stale_or_foreign_references_are_denied_even_with_read_support() {
        let declaration = serde_json::from_str(include_str!(
            "../../../../applications/fixtures/caller.json"
        ))
        .unwrap();
        let limits = Limits::inspect(&declaration, &[Feature::Text, Feature::Intents]).unwrap();
        let proposal = Effect::ReadText(item(114));
        assert_eq!(limits.check(&proposal, Some(114)), Ok(()));
        assert_eq!(limits.check(&proposal, Some(91)), Err(Refusal::Denied));
        assert_eq!(limits.check(&proposal, None), Err(Refusal::Denied));
    }
}
