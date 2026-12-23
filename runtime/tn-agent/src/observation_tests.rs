use super::*;
use trust_network::{
    Id,
    activity::{Detail, Operation, Rule, Snapshot, Source},
    agent::activity_from_audit,
};

#[test]
fn local_audit_projection_never_links_peer_decisions_to_guests() -> Result<()> {
    let home = env::temp_dir().join(format!("tn-agent-audit-{}", Id::new()?));
    fs::create_dir(&home)?;
    let path = home.join("audit.jsonl");
    let desktop = env::current_exe()?.with_file_name("tn-app");
    let other = home.join("tn-app");
    let fingerprint = Address::of(b"unrelated request");
    audit(&home, Some(&desktop), "record", None, true, Some(true))?;
    audit(&home, Some(&desktop), "record", None, false, Some(false))?;
    audit(
        &home,
        Some(&other),
        "record",
        Some(fingerprint),
        false,
        None,
    )?;
    audit(&home, None, "connect", None, false, None)?;
    let mut bytes = fs::read(&path)?;
    let mut next = serde_json::json!({
        "time": 20, "application": desktop, "operation": "record", "guest": "Notes",
        "action": 999, "decision": "deny"
    });
    writeln!(bytes, "{next}")?;
    next["operation"] = serde_json::json!("unrecognized private command");
    writeln!(bytes, "{next}")?;
    bytes.extend_from_slice(b"broken line");
    let snapshot = activity_from_audit(&bytes, 32).snapshot();
    let encoded = snapshot.encode()?;
    assert_eq!(snapshot, Snapshot::decode(&encoded)?);
    let text = String::from_utf8(encoded)?;
    for excluded in [
        desktop.to_string_lossy().into_owned(),
        other.to_string_lossy().into_owned(),
        fingerprint.to_string(),
        "Notes".into(),
        "unrecognized private command".into(),
        "broken line".into(),
    ] {
        assert!(!text.contains(&excluded));
    }
    assert_eq!(snapshot.gaps, 2);
    assert_eq!(snapshot.events.len(), 5);
    for (event, peer) in snapshot.events.iter().zip([
        Some(Peer::Desktop),
        Some(Peer::Desktop),
        Some(Peer::Other),
        None,
        None,
    ]) {
        assert_eq!(event.source, Source::Agent);
        assert_eq!(event.action, event.sequence);
        assert_eq!(event.parent, None);
        assert_eq!(event.attempt, None);
        assert_eq!(event.guest, None);
        assert_eq!(event.network, None);
        assert_eq!(event.subject, None);
        assert_eq!(event.peer, peer);
    }
    assert_eq!(snapshot.events[0].operation, Operation::SignRecord);
    assert_eq!(
        snapshot.events[0].detail,
        Detail::Permission {
            rule: Rule::Confirmation,
            allowed: true
        }
    );
    assert_eq!(
        snapshot.events[1].detail,
        Detail::Permission {
            rule: Rule::Confirmation,
            allowed: false
        }
    );
    assert_eq!(
        snapshot.events[2].detail,
        Detail::Permission {
            rule: Rule::AgentPolicy,
            allowed: false
        }
    );
    assert_eq!(snapshot.events[4].time, 20);
    assert_eq!(activity_from_audit(&bytes, 1).snapshot().truncated, 4);

    // The observer consumes a copy. It provides no fallback for audit failure.
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    assert!(audit(&home, Some(&desktop), "record", None, true, Some(true)).is_err());
    assert_eq!(activity_from_audit(&bytes, 0).snapshot().gaps, 7);
    fs::remove_dir_all(home)?;
    Ok(())
}
