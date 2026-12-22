use super::World;
use anyhow::Result;
use circuit::{Circuit, Pattern};
use collection::{Collection, Edition, ReadAccess};
use cucumber::{given, then, when};
use lab::Lab;
use trust_network::{
    Address, Id, Signed, Wallet,
    authorization::{Grant, Permission, RevocationReceipt, Revoke, Rights, Role, Scope},
};

#[derive(Default)]
pub struct Case {
    grant: Option<Signed<Grant>>,
    circuit: Option<Circuit>,
}

fn collection(lab: &Lab) -> Result<Collection> {
    Ok(Collection::at(
        &lab.providers,
        lab.attachment.role("collection")?,
        lab.attachment.role("mira")?,
        lab.attachment.collection,
    ))
}

fn submit(lab: &Lab, grant: &Signed<Grant>) -> Result<Address> {
    lab.call(
        &lab.wallet("mira")?,
        "collection",
        Pattern::Command,
        grant,
        |_, c, g| collection(lab)?.grant(c, g),
    )
}

fn publish(lab: &Lab, circuit: &mut Circuit, signer: &Wallet, revision: u64) -> Result<()> {
    let edition = signer.sign(Edition {
        collection: lab.attachment.collection,
        revision,
        previous: (revision > 1).then(|| Address::of(b"first")),
        root: Address::of(if revision == 1 { b"first" } else { b"second" }),
    })?;
    circuit.call(Pattern::Command, &edition, |c, e| {
        collection(lab)?.publish(c, e)
    })
}

#[given(
    "Mira requires grants on her collection and gives Jo an editor role and a separate reading grant"
)]
fn setup(w: &mut World) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let jo = lab.wallet("jo")?;
    lab.call(
        &owner,
        "collection",
        Pattern::Command,
        &ReadAccess::Granted,
        |_, c, mode| collection(lab)?.set_read_access(c, mode),
    )?;
    let role = owner.sign(Role {
        profile: "collection/1".into(),
        name: "Editor".into(),
        version: 1,
        permissions: vec![
            Permission::Command("PublishEdition".into()),
            Permission::Subscribe("EditionPublished".into()),
        ],
    })?;
    let editor = owner.sign(Grant {
        issuance: Id::new()?,
        subject: jo.id(),
        service: lab.attachment.role("collection")?.id,
        profile: role.body.profile.clone(),
        scope: Scope::Id("Collection".into(), lab.attachment.collection),
        rights: Rights::Role(role),
        through: u64::MAX,
    })?;
    assert_eq!(submit(lab, &editor)?, editor.reference()?);
    assert_eq!(submit(lab, &editor)?, editor.reference()?);
    let mut circuit = lab.ncs()?.establish(
        &lab.directory()?,
        &jo,
        &lab.wallet("collection")?,
        "collection/1",
    )?;
    assert!(
        circuit
            .call(Pattern::Query, &(), |c, ()| collection(lab)?.current(c))
            .is_err()
    );
    submit(
        lab,
        &owner.sign(Grant {
            issuance: Id::new()?,
            rights: Rights::Direct(vec![Permission::Query("GetEdition".into())]),
            ..editor.body.clone()
        })?,
    )?;
    w.authorization = Case {
        grant: Some(editor),
        circuit: Some(circuit),
    };
    Ok(())
}

#[when("Jo publishes Mira's signed edition and follows the release on an open circuit")]
fn follow(w: &mut World) -> Result<()> {
    let lab = w.lab.as_ref().unwrap();
    let circuit = w.authorization.circuit.as_mut().unwrap();
    publish(lab, circuit, &lab.wallet("mira")?, 1)?;
    let releases = circuit.call(Pattern::Subscribe, &0u64, |c, n| {
        collection(lab)?.since(c, n)
    })?;
    assert_eq!(releases.len(), 1);
    releases[0].verify(lab.attachment.role("mira")?)?;
    Ok(())
}

#[when("Mira files the signed withdrawal in her IDS and Jo still receives the release")]
fn file_withdrawal(w: &mut World) -> Result<()> {
    use trust_network::resources::{Collection as Folder, Content, Definition, Record};
    let lab = w.lab.as_ref().unwrap();
    let owner = lab.wallet("mira")?;
    let claim = owner.sign(Revoke {
        grant: w.authorization.grant.as_ref().unwrap().reference()?,
    })?;
    let evidence = Folder::named(owner.id(), "media/watchlist/1");
    let ids = lab.wallet("ids")?;
    let schema = "authorization/revoke/1";
    lab.session(&owner, &ids, "ids/2", |channel| {
        let mut client = service_host::resource_client(lab, &ids, channel)?;
        client.define(Definition {
            metadata: Default::default(),
            collection: evidence,
            schemas: vec![schema.into()],
        })?;
        let key = evidence.item(claim.reference()?);
        let record = owner.sign(Record {
            item: key,
            revision: 1,
            schema: schema.into(),
            content: Content::Value(serde_json::to_vec(&claim)?),
        })?;
        client.submit(1, record.clone())?;
        assert_eq!(client.read(key, schema)?.record, record);
        assert!(
            client
                .withdraw(evidence, claim.clone())
                .unwrap_err()
                .to_string()
                .contains("unknown grant")
        );
        Ok(())
    })?;
    let circuit = w.authorization.circuit.as_mut().unwrap();
    let updates = circuit.call(Pattern::Subscribe, &0u64, |c, n| {
        collection(lab)?.since(c, n)
    })?;
    assert_eq!(updates.len(), 1);
    Ok(())
}

#[when("Mira revokes the editor grant while Jo stays connected")]
fn revoke(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let revoke = owner.sign(Revoke {
        grant: w.authorization.grant.as_ref().unwrap().reference()?,
    })?;
    let deliver = || {
        lab.call(
            &owner,
            "collection",
            Pattern::Command,
            &revoke,
            |service, c, r| collection(lab)?.revoke(service, c, r),
        )
    };
    let ack = deliver()?;
    let target = lab.attachment.role("collection")?;
    RevocationReceipt::verify(&ack, target, "collection/1", revoke.body.grant)?;
    assert_eq!(ack, deliver()?);
    assert!(
        RevocationReceipt::verify(&ack, owner.credential(), "collection/1", revoke.body.grant)
            .is_err()
    );
    assert!(RevocationReceipt::verify(&ack, target, "ids/2", revoke.body.grant).is_err());
    assert!(
        RevocationReceipt::verify(&ack, target, "collection/1", Address::of(b"other grant"))
            .is_err()
    );
    Ok(())
}

#[then("Jo cannot publish or receive further releases on that circuit")]
fn closed(w: &mut World) -> Result<()> {
    let lab = w.lab.as_ref().unwrap();
    let circuit = w.authorization.circuit.as_mut().unwrap();
    assert!(
        publish(lab, circuit, &lab.wallet("mira")?, 2)
            .unwrap_err()
            .to_string()
            .contains("permission denied")
    );
    assert!(
        circuit
            .call(Pattern::Subscribe, &0u64, |c, n| collection(lab)?
                .since(c, n))
            .unwrap_err()
            .to_string()
            .contains("permission denied")
    );
    Ok(())
}

#[then("Jo can still query the edition after the collection reopens")]
fn read(w: &mut World) -> Result<()> {
    let lab = Lab::open(&w.lab()?.path)?;
    let head = lab
        .call(
            &lab.wallet("jo")?,
            "collection",
            Pattern::Query,
            &(),
            |_, c, ()| collection(&lab)?.current(c),
        )?
        .unwrap();
    assert_eq!(head.body.revision, 1);
    Ok(())
}

#[then("replaying the old grant fails while a fresh issuance works")]
fn replay(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let old = w.authorization.grant.as_ref().unwrap();
    assert!(
        submit(lab, old)
            .unwrap_err()
            .to_string()
            .contains("revoked")
    );
    let owner = lab.wallet("mira")?;
    let new = owner.sign(Grant {
        issuance: Id::new()?,
        ..old.body.clone()
    })?;
    assert_ne!(submit(lab, &new)?, old.reference()?);
    revoke(w)?;
    let lab = w.lab.as_ref().unwrap();
    publish(lab, w.authorization.circuit.as_mut().unwrap(), &owner, 2)
}

#[then(
    "the collection refuses grants for another collection, expired grants and delegated administration"
)]
fn invalid(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let g = &w.authorization.grant.as_ref().unwrap().body;
    for invalid in [
        Grant {
            scope: Scope::Id("Collection".into(), Id::new()?),
            ..g.clone()
        },
        Grant {
            through: 0,
            ..g.clone()
        },
        Grant {
            rights: Rights::Direct(vec![Permission::Command("Grant".into())]),
            ..g.clone()
        },
    ] {
        assert!(submit(lab, &owner.sign(invalid)?).is_err());
    }
    Ok(())
}

#[then("Jo cannot revoke Mira's grant or publish a substitution signed only by Jo")]
fn substitution(w: &mut World) -> Result<()> {
    let lab = w.lab.as_ref().unwrap();
    let jo = lab.wallet("jo")?;
    let circuit = w.authorization.circuit.as_mut().unwrap();
    let revoke = jo.sign(Revoke {
        grant: w.authorization.grant.as_ref().unwrap().reference()?,
    })?;
    assert!(
        circuit
            .call(Pattern::Command, &revoke, |c, r| collection(lab)?.revoke(
                &lab.wallet("collection")?,
                c,
                r
            ))
            .is_err()
    );
    assert!(publish(lab, circuit, &jo, 1).is_err());
    assert!(
        publish(lab, circuit, &lab.wallet("mira")?, 2)
            .unwrap_err()
            .to_string()
            .contains("revision conflict")
    );
    Ok(())
}

#[then("a different connected actor cannot use Jo's permissions")]
fn other(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let observer = lab.wallet("observer")?;
    lab.session(
        &observer,
        &lab.wallet("collection")?,
        "collection/1",
        |circuit| {
            assert!(
                circuit
                    .call(Pattern::Query, &(), |c, ()| collection(lab)?.current(c))
                    .is_err()
            );
            assert!(publish(lab, circuit, &lab.wallet("mira")?, 1).is_err());
            Ok(())
        },
    )
}
