//! Operator-supplied starter packages are separate from profile installations.
//! Keep exact pins in the host. Reopen the approved package for inspection and
//! use the normal desktop admission path again at launch.
use super::{Desktop, Operation, Value, json, permissions};
use crate::desktop::{Kind, Pin, sandbox};
use trust_network::Address;

pub(super) type Rows = Vec<(String, Value)>;

fn append(rows: &mut Rows, view: &str, supported: &[&str], app: sandbox::Inspected) {
    let digest = app.pin.release_digest().to_string();
    // A participant selection, including one deliberately offloaded, takes
    // precedence. Two signed bundles with the same title remain distinct.
    if rows.iter().any(|(_, row)| row["digest"] == digest) {
        return;
    }
    let d = &app.declaration;
    let suffix = match view {
        "Storage" => format!("{} component bytes", d.length),
        "Permissions" => format!("{} requested operations", permissions::review(d).len()),
        _ if app.kind == Kind::Home => "Home".into(),
        _ if d.compatible(supported, &Operation::DESKTOP) => "offline".into(),
        _ => "requirements unavailable".into(),
    };
    let label = format!(
        "{} {} · {} · starter · {suffix}",
        d.app,
        d.release,
        &digest[..12]
    );
    rows.push((label, json!({"starter": app.pin, "digest": digest})));
}

impl Desktop {
    pub(super) fn append_starters(&self, rows: &mut Rows, view: &str) {
        if let Some(dir) = &self.packages {
            let supported = self.features();
            let apps = sandbox::discover(dir);
            self.remember_starters(&apps);
            for app in apps {
                append(rows, view, &supported, app);
            }
        }
    }

    pub(super) fn starter(&self, pin: &Pin) -> Option<sandbox::Inspected> {
        let dir = self.packages.as_deref()?;
        sandbox::selected(dir, pin).ok()
    }
}

pub(super) fn facts(app: &sandbox::Inspected, compatible: bool) -> Vec<String> {
    let d = &app.declaration;
    let mut rows = vec![
        format!("{} {} · starter · {:?}", d.app, d.release, app.kind),
        format!(
            "Network {} · application {}",
            app.pin.network, app.pin.subject
        ),
        format!("Signer {}", Address::from_bytes(d.publisher)),
        format!("SHA-256 {}", app.pin.release_digest()),
        format!("Release {} · {} component bytes", d.sequence, d.length),
        "Stored locally. The installation operator supplies updates.".into(),
        format!(
            "{} · {} · compatible here {compatible}",
            d.interface, d.state
        ),
        format!("Required {:?} · optional {:?}", d.features, d.optional),
    ];
    for request in permissions::review(d) {
        rows.push(format!(
            "Request {} on {} · {}",
            request["operation"].as_str().unwrap_or_default(),
            request["scope"].as_str().unwrap_or_default(),
            request["decision"].as_str().unwrap_or_default()
        ));
    }
    if app.kind == Kind::Home {
        rows.push("Choose Home in host settings.".into());
    } else if !compatible {
        rows.push("Required features or operations unavailable in this context.".into());
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_runtime::admission::{Approval, digest};

    fn notes() -> sandbox::Inspected {
        let bytes = include_bytes!("../../../../../applications/fixtures/notes.tnapp");
        let approval = Approval {
            app: "Notes".into(),
            kind: Kind::Application,
            sha256: digest(bytes),
        };
        sandbox::checked(bytes.to_vec(), &approval).unwrap()
    }

    #[test]
    fn only_an_exact_duplicate_hides_the_starter() {
        let mut rows = vec![("Notes".into(), json!({"digest": "different"}))];
        append(&mut rows, "Installed", &[], notes());
        assert_eq!(rows.len(), 2);
        assert!(rows[1].0.contains("starter · offline"));
        let digest = notes().pin.release_digest().to_string();
        assert!(rows[1].0.contains(&digest[..12]));
        assert!(!rows[1].0.contains(&digest));
        assert_eq!(
            serde_json::from_value::<Pin>(rows[1].1["starter"].clone()).unwrap(),
            notes().pin
        );
        rows[1] = (
            "Offloaded".into(),
            json!({"digest": digest, "offline":false}),
        );
        append(&mut rows, "Installed", &[], notes());
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn operator_inventory_does_not_require_a_draft() {
        let mut rows = vec![];
        append(&mut rows, "Storage", &[], notes());
        assert!(rows[0].0.contains("component bytes"));
        assert!(rows[0].1.get("private_bytes").is_none());
        let review = facts(&notes(), true).join(" ");
        assert!(review.contains("list-items") && review.contains("collection"));
        assert!(review.contains(&notes().pin.release_digest().to_string()));
    }
}
