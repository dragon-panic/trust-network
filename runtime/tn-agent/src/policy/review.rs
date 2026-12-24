//! Evaluate the keys available to this program against the loaded policy.
//! Never sign, prompt, test an external adapter or ask a directory here.
use super::{Application, External, Id, Key, Operation, Rule, Target};
use trust_network::{
    Address,
    agent::review::{Availability, Reason, RequestKind, Review, Status},
    publications,
};

fn operation(request: RequestKind, manager: bool) -> Operation {
    use RequestKind::*;
    match request {
        Introduction => Operation::Connect,
        Note | Order | Publication => Operation::Record,
        InitializePrivate | PrivateValue if manager => Operation::Private,
        InitializePrivate => Operation::PrivateInit,
        PrivateValue => Operation::PrivateValue,
        ItemReader if !manager => Operation::ItemReader,
        ItemReader | CollectionReader => Operation::Reader,
    }
}

fn collection(name: &str) -> Id {
    Id::for_obligation(Address::of(name.as_bytes()))
}

impl Rule {
    // Check whether at least one target of this kind fits the rule. Use the
    // policy's own constraints for fields that vary between requests.
    fn covers(&self, request: RequestKind, manager: bool) -> bool {
        let op = operation(request, manager);
        if self.operation != op || !self.possible() {
            return false;
        }
        let scope = &self.scope;
        let matches = |list: Option<Id>, schema: Option<&str>| {
            self.matches(
                op,
                scope.identity.as_deref().unwrap_or_default(),
                scope.key.as_deref().unwrap_or_default(),
                &Target {
                    network: scope.network.as_ref().and_then(|id| id.parse().ok()),
                    issuer: scope.issuer,
                    service: scope.service,
                    collection: list
                        .or_else(|| scope.collection.as_ref().and_then(|id| id.parse().ok())),
                    schema,
                    ..Default::default()
                },
            )
        };
        match request {
            RequestKind::Note => matches(Some(collection("notes")), Some("personal/note/1")),
            RequestKind::Order => {
                matches(Some(collection("orders")), Some("trial/parts-operation/1"))
            }
            RequestKind::Publication => {
                matches(None, Some(publications::SCHEMA))
                    || matches(Some(collection("tn-reviews")), Some(publications::REVIEW))
                    || publications::work::SCHEMAS.iter().any(|schema| {
                        matches(
                            Some(collection(publications::work::COLLECTION)),
                            Some(schema),
                        )
                    })
            }
            _ => matches(None, scope.schema.as_deref()),
        }
    }
}

impl Application {
    /// Per-rule eligibility can reveal a key even without returning its name.
    pub(crate) fn can_review(&self) -> bool {
        self.manager
            && self.allow.iter().any(|rule| {
                rule.scope.identity.is_none()
                    && rule.scope.key.is_none()
                    && rule.matches(Operation::List, "", "", &Target::default())
            })
    }

    pub(crate) fn review(
        &self,
        activated: &[&Key],
        local: &[Key],
        external: &[External],
    ) -> Review {
        use Availability::*;
        use Reason::*;
        use RequestKind::*;
        let requests = [
            Introduction,
            Note,
            Order,
            Publication,
            PrivateValue,
            InitializePrivate,
            ItemReader,
            CollectionReader,
        ]
        .into_iter()
        .map(|request| {
            let supported = request != CollectionReader || self.manager;
            let op = operation(request, self.manager);
            let rules: Vec<_> = self
                .allow
                .iter()
                .enumerate()
                .filter(|(_, rule)| rule.covers(request, self.manager))
                .map(|(index, _)| index + 1)
                .collect();
            let permits = |identity: &str, name: &str| {
                rules
                    .iter()
                    .any(|index| self.allow[index - 1].names(identity, name))
            };
            let eligible = |key: &Key| {
                (self.manager || activated.contains(&key)) && permits(&key.identity, &key.name)
            };
            let (availability, reason) = if !supported {
                (Denied, ManagerOnly)
            } else if rules.is_empty() {
                (Denied, NoRule)
            } else if op == Operation::Private {
                if permits("", "") {
                    (Available, RuleMatches)
                } else {
                    (Denied, NoMatchingKey)
                }
            } else if !self.manager && activated.is_empty() {
                (Unknown, NoSession)
            } else if local.iter().any(eligible) {
                if self.controls.iter().any(|c| c.rule.operation == op) {
                    (Unknown, TargetControls)
                } else {
                    (Available, RuleMatches)
                }
            } else if external.iter().any(|e| eligible(&e.key)) {
                (Unknown, ExternalSigner)
            } else {
                (Denied, NoMatchingKey)
            };
            Status {
                request,
                supported,
                rules,
                confirmation: request != Introduction || self.confirm_connect,
                availability,
                reason,
            }
        })
        .collect();
        Review {
            activated: activated.len(),
            controls: self.controls.iter().map(|c| serde_json::json!(c)).collect(),
            requests,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::Wallet;

    fn status(view: &Review, request: RequestKind) -> &Status {
        view.requests.iter().find(|s| s.request == request).unwrap()
    }

    #[test]
    fn reviewing_keys_needs_full_inventory_access() -> anyhow::Result<()> {
        let mut app = Application::desktop()?;
        app.allow.push(Rule {
            operation: Operation::List,
            scope: Default::default(),
        });
        assert!(!app.can_review());
        app.manager = true;
        assert!(app.can_review());
        app.allow.last_mut().unwrap().scope.identity = Some("limited".into());
        assert!(!app.can_review());
        Ok(())
    }

    #[test]
    fn configured_rules_are_distinct_from_current_access() -> anyhow::Result<()> {
        use Availability::*;
        use Reason::*;
        use RequestKind::*;
        let mut app = Application::desktop()?;
        let local = [Key {
            identity: "mira".into(),
            name: "initial".into(),
            credential: Wallet::new()?.credential(),
        }];
        let idle = app.review(&[], &local, &[]);
        assert_eq!(status(&idle, Note).availability, Unknown);
        assert_eq!(status(&idle, Note).reason, NoSession);
        assert_eq!(status(&idle, Note).rules, [2]);
        assert_eq!(status(&idle, ItemReader).reason, NoRule);
        assert_eq!(status(&idle, CollectionReader).reason, ManagerOnly);
        assert!(!status(&idle, CollectionReader).supported);
        assert!(!status(&idle, Introduction).confirmation);
        app.confirm_connect = true;
        app.enable_files();
        app.enable_orders();
        app.enable_publications();
        let active = [&local[0]];
        let view = app.review(&active, &local, &[]);
        assert_eq!(view.activated, 1);
        for kind in [
            Introduction,
            Note,
            Order,
            Publication,
            ItemReader,
            PrivateValue,
            InitializePrivate,
        ] {
            assert_eq!(status(&view, kind).availability, Available, "{kind:?}");
            assert!(status(&view, kind).confirmation);
        }
        let external = [External {
            key: local[0].clone(),
            program: "/nonexistent".into(),
            args: vec![],
        }];
        let view = app.review(&active, &[], &external);
        assert_eq!(status(&view, Note).reason, ExternalSigner);
        app.allow[1].scope.identity = Some("someone".into());
        let view = app.review(&active, &local, &[]);
        assert_eq!(status(&view, Note).reason, NoMatchingKey);
        assert_eq!(status(&view, Note).availability, Denied);
        app.allow[1].scope.collection = Some(collection("wrong").to_string());
        assert_eq!(
            status(&app.review(&active, &local, &[]), Note).reason,
            NoRule
        );
        Ok(())
    }
}
