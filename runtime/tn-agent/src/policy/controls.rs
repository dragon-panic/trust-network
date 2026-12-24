//! A second check on typed signing requests. The operator owns the file.
//! Terminal answers can narrow a question to one request or the unlocked agent.
use super::{Application, Key, Operation, Rule, Target};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{Address, Id};

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Allow,
    Ask,
    Block,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Control {
    pub(super) rule: Rule,
    decision: Decision,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires: Option<u64>,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

pub(crate) struct Permission {
    pub ask: Option<usize>,
    expires: Option<u64>,
}

impl Permission {
    pub fn check(&self) -> Result<()> {
        if let Some(end) = self.expires {
            ensure!(now()? < end, "signing permission expired");
        }
        Ok(())
    }

    pub fn describe(&self, op: Operation) -> String {
        let scope = match op {
            Operation::Connect => "this service, network, opening mode and profile",
            Operation::Record => "this item and schema, including later revisions and removal",
            _ => "this exact statement",
        };
        let expiry = self
            .expires
            .map(|t| format!(" or Unix time {t}"))
            .unwrap_or_default();
        format!(
            "Session covers {scope} for this program and key until lock or change of persona{expiry}. Required confirmations still apply."
        )
    }
}

impl Application {
    pub(super) fn validate_controls(&self) -> Result<()> {
        use Operation::*;
        for c in &self.controls {
            ensure!(
                matches!(
                    c.rule.operation,
                    Connect
                        | Register
                        | Rotate
                        | Record
                        | Schema
                        | Audit
                        | Reader
                        | ItemReader
                        | Retain
                        | Delivery
                ),
                "controls require a typed signing operation"
            );
            // A block on a field the agent never sees would silently fail.
            ensure!(
                c.decision != Decision::Block || c.rule.possible(),
                "unsupported block scope"
            );
        }
        Ok(())
    }

    pub(crate) fn control(&self, op: Operation, key: &Key, target: &Target) -> Result<Permission> {
        self.control_at(op, key, target, now()?)
    }

    fn control_at(
        &self,
        op: Operation,
        key: &Key,
        target: &Target,
        time: u64,
    ) -> Result<Permission> {
        ensure!(
            self.allows(op, &key.identity, &key.name, target),
            "forbidden"
        );
        if !self.controls.iter().any(|c| c.rule.operation == op) {
            return Ok(Permission {
                ask: None,
                expires: None,
            });
        }
        // Opting in for an operation requires a live matching rule, even
        // when the last one has expired or its scope needs an absent field.
        let (index, winner) = self
            .controls
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.expires.is_none_or(|end| time < end)
                    && c.rule.matches(op, &key.identity, &key.name, target)
            })
            .max_by_key(|(_, c)| c.decision)
            .ok_or_else(|| anyhow::anyhow!("no matching control"))?;
        ensure!(winner.decision != Decision::Block, "blocked");
        Ok(Permission {
            ask: (winner.decision == Decision::Ask).then_some(index + 1),
            expires: winner.expires,
        })
    }
}

// No connection handle, guest name or client-provided session id is a key.
// The agent drops all answers on lock or idle expiry.
#[derive(Default)]
pub(crate) struct Choices(HashSet<Choice>);

#[derive(PartialEq, Eq, Hash, Clone)]
pub(crate) struct Choice {
    app: String,
    subject: Id,
    digest: Address,
}

impl Choices {
    pub fn scope(
        binding: &str,
        index: usize,
        key: &Key,
        op: Operation,
        target: &Target,
        schema: &str,
        body: &str,
    ) -> Result<Choice> {
        let exact = (!matches!(op, Operation::Connect | Operation::Record))
            .then(|| Address::of(body.as_bytes()));
        let bytes = serde_json::to_vec(&(index, key, op, target, schema, exact))?;
        Ok(Choice {
            app: binding.to_owned(),
            subject: key.credential.id,
            digest: Address::of(&bytes),
        })
    }

    pub fn contains(&self, scope: &Choice) -> bool {
        self.0.contains(scope)
    }

    pub fn insert(&mut self, scope: Choice) {
        self.0.insert(scope);
    }

    pub fn clear(&mut self, name: &str) {
        self.0.retain(|choice| choice.app != name);
    }

    pub fn forget_subject(&mut self, subject: Id) {
        self.0.retain(|choice| choice.subject != subject);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use trust_network::{Id, Wallet, resources::Collection};

    fn key() -> Result<Key> {
        Ok(Key {
            identity: "mira".into(),
            name: "initial".into(),
            credential: Wallet::new()?.credential(),
        })
    }

    #[test]
    fn block_before_ask_before_allow_with_provider_and_expiry() -> Result<()> {
        let mut app = Application::desktop()?;
        let key = key()?;
        let service = Wallet::new()?.credential();
        let other = Wallet::new()?.credential();
        app.controls = serde_json::from_value(json!([
            {"rule":{"operation":"connect","scope":{"service":service}}, "decision":"block"},
            {"rule":{"operation":"connect"}, "decision":"ask", "expires":15},
            {"rule":{"operation":"connect"}, "decision":"allow", "expires":20}
        ]))?;
        app.validate_controls()?;
        let request = |provider, time| {
            app.control_at(
                Operation::Connect,
                &key,
                &Target {
                    issuer: Some(other),
                    service: Some(provider),
                    ..Default::default()
                },
                time,
            )
        };
        assert!(request(service, 14).is_err());
        assert_eq!(request(other, 14)?.ask, Some(2));
        assert!(request(other, 14)?.check().is_err());
        assert_eq!(request(other, 15)?.ask, None);
        assert!(request(other, 20).is_err());
        Ok(())
    }

    #[test]
    fn missing_record_network_and_original_allowlist_are_both_enforced() -> Result<()> {
        let mut app = Application::desktop()?;
        let key = key()?;
        let note = Target {
            collection: Some(Collection::named(key.credential.id, "notes").collection),
            schema: Some("personal/note/1"),
            ..Default::default()
        };
        assert!(app.control(Operation::Record, &key, &note).is_ok());
        app.controls = serde_json::from_value(json!([
            {"rule":{"operation":"record","scope":{"network":Id::new()?.to_string()}}, "decision":"allow"}
        ]))?;
        assert!(app.control(Operation::Record, &key, &note).is_err());
        app.controls[0].decision = Decision::Block;
        assert!(app.validate_controls().is_err());
        app.controls = serde_json::from_value(json!([
            {"rule":{"operation":"record"}, "decision":"allow"}
        ]))?;
        assert!(app.control(Operation::Record, &key, &note).is_ok());
        let unknown = Target {
            schema: Some("other/1"),
            ..note
        };
        assert!(app.control(Operation::Record, &key, &unknown).is_err());
        Ok(())
    }

    #[test]
    fn introductions_require_an_exact_issuer_when_scoped() -> Result<()> {
        let mut app = Application::desktop()?;
        let key = key()?;
        let issuer = Wallet::new()?.credential();
        let other = Wallet::for_id(issuer.id)?.credential();
        app.allow = serde_json::from_value(json!([
            {"operation":"connect","scope":{"issuer":issuer}},
            {"operation":"connect","scope":{"network":issuer.id.to_string()}}
        ]))?;
        let request = |pin| {
            app.control(
                Operation::Connect,
                &key,
                &Target {
                    issuer: Some(pin),
                    ..Default::default()
                },
            )
        };
        assert!(request(issuer).is_ok());
        assert!(request(other).is_err());
        Ok(())
    }

    #[test]
    fn channel_record_rules_can_require_a_pinned_issuer() -> Result<()> {
        let mut app = Application::desktop()?;
        let key = key()?;
        let issuer = Wallet::new()?.credential();
        let other = Wallet::for_id(issuer.id)?.credential();
        let schema = trust_network::channel::EVENT;
        app.allow = serde_json::from_value(json!([
            {"operation":"record","scope":{"issuer":issuer, "schema":schema}}
        ]))?;
        let request = |pin| {
            app.control(
                Operation::Record,
                &key,
                &Target {
                    issuer: pin,
                    schema: Some(schema),
                    ..Default::default()
                },
            )
        };
        assert!(request(Some(issuer)).is_ok());
        assert!(request(Some(other)).is_err());
        assert!(request(None).is_err());
        Ok(())
    }

    #[test]
    fn session_answers_bind_the_actual_key_and_route() -> Result<()> {
        let app = Application::desktop()?;
        let key = key()?;
        let mut rotated = key.clone();
        rotated.credential.key = Wallet::new()?.credential().key;
        let issuer = Wallet::new()?.credential();
        let target = Target {
            issuer: Some(issuer),
            service: Some(Wallet::new()?.credential()),
            mode: Some(protocol::PROFILE),
            profile: Some(protocol::profiles::IDS),
            ..Default::default()
        };
        let route = |k, t: &Target| {
            Choices::scope(
                &app.name,
                1,
                k,
                Operation::Connect,
                t,
                "connect",
                "fresh recipient",
            )
        };
        let mut choices = Choices::default();
        let scope = route(&key, &target)?;
        choices.insert(scope.clone());
        assert!(choices.contains(&scope));
        assert!(!choices.contains(&route(&rotated, &target)?));
        let collision = Wallet::for_id(issuer.id)?.credential();
        assert!(!choices.contains(&route(
            &key,
            &Target {
                issuer: Some(collision),
                ..target
            }
        )?));
        assert!(!choices.contains(&route(
            &key,
            &Target {
                mode: Some(protocol::RESTRICTED_PROFILE),
                ..target
            }
        )?));
        assert!(!choices.contains(&route(
            &key,
            &Target {
                profile: Some(protocol::profiles::IRS),
                ..target
            }
        )?));
        choices.forget_subject(key.credential.id);
        assert!(!choices.contains(&scope));
        choices.insert(scope.clone());
        choices.clear(&app.name);
        assert!(!choices.contains(&scope));
        Ok(())
    }
}
