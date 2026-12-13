use super::*;

#[test]
fn clean_staging_keep_commitments_and_recheck_bytes() -> Result<()> {
    let root = std::env::temp_dir().join(format!("recovery-{}", Id::new()?));
    let service = Wallet::new()?;
    let provider = Provider {
        service,
        root: root.clone(),
        terms: Terms {
            method: BASE.into(),
            seconds: 30,
            retention: 100,
            limit: LIMIT as u64,
            capacity: LIMIT as u64,
            fee: 0,
        },
    };
    let id = Id::new()?;
    let admin = Wallet::new()?;
    let writer = Wallet::new()?;
    let reader = Wallet::new()?;
    let call = |actor: &Wallet, action: Action| -> Result<Outcome> {
        let pattern = action.permission().pattern();
        let request = actor.sign(Request {
            id: Id::new()?,
            provider: provider.service.credential(),
            agreement: Some(id),
            action,
        })?;
        Ok(provider
            .dispatch(actor.credential(), pattern, &request)?
            .body
            .outcome)
    };
    let enroll = Enrollment {
        terms: provider.terms.clone(),
        writer: writer.credential(),
        authorities: vec![reader.credential()],
    };
    assert_eq!(
        call(&admin, EnrollRecovery(enroll.clone()))?,
        Enrolled(enroll)
    );
    let data = vec![255; LIMIT];
    let Stored(receipt) = call(&writer, Action::store(1, None, &data))? else {
        panic!()
    };
    let path = provider.body(id, receipt.body.digest);
    let objects = path.parent().unwrap();
    let pending = objects.join(".transfer.pending");
    let orphan = objects.join(Address::of(b"uncommitted").to_string());
    for extra in [&pending, &orphan] {
        fs::write(extra, b"uncommitted")?;
    }
    provider.clean()?;
    assert!(!pending.exists() && !orphan.exists());
    let journal = objects.parent().unwrap().join("decisions");
    let events = || journal.read_dir().unwrap().count();
    let before = events();
    for expected in [true, false, false] {
        let Current(status) = call(&writer, GetStatus)? else {
            panic!()
        };
        assert_eq!(status.available, expected);
        assert_eq!(status.latest.as_ref(), Some(&receipt));
        assert_eq!(events(), before);
        if expected {
            fs::write(&path, vec![42; LIMIT])?;
        } else if path.exists() {
            fs::remove_file(&path)?;
        }
    }
    assert_eq!(
        call(
            &reader,
            BeginRecovery {
                version: 1,
                recipient: Wallet::new()?.credential()
            }
        )?,
        Refused
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
