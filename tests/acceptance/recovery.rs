//! Run the same SDK against unrelated provider processes and storage engines.
use super::{World, binary};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
};
use trust_network::{
    Address, Id, Signed, Wallet,
    recovery::{Action::*, Outcome::*, *},
};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(super) struct Case {
    host: String,
    service: Option<Process>,
    route: Route,
    id: Id,
    admin: Wallet,
    writer: Wallet,
    first: Wallet,
    second: Wallet,
    reply: Wallet,
    receipt: Option<Signed<Receipt>>,
}
fn provider(host: &str, path: &Path) -> Command {
    let mut c = if host == "SQLite" {
        let mut cmd = Command::new("python3");
        cmd.arg("interop/recovery.py");
        cmd
    } else {
        Command::new(binary("tn-recovery"))
    };
    c.arg(path.join("provider"));
    c
}
fn start(host: &str, path: &Path) -> Result<(Process, Route)> {
    let mut cmd = provider(host, path);
    cmd.args(["serve", "--seconds", "3", "--capacity", "32"]);
    if host == "reviewed" {
        cmd.arg("--review");
    }
    let mut process = Process(cmd.stdout(Stdio::piped()).spawn()?);
    let mut line = String::new();
    BufReader::new(process.0.stdout.take().unwrap()).read_line(&mut line)?;
    Ok((process, serde_json::from_str(&line)?))
}
#[given(expr = "a separate {word} recovery provider")]
fn launch(w: &mut World, host: String) -> Result<()> {
    let (service, route) = start(&host, &w.temp.0)?;
    w.recovery = Some(Box::new(Case {
        host,
        service: Some(service),
        route,
        id: Id::new()?,
        admin: Wallet::new()?,
        writer: Wallet::new()?,
        first: Wallet::new()?,
        second: Wallet::new()?,
        reply: Wallet::new()?,
        receipt: None,
    }));
    Ok(())
}
impl Case {
    fn call(&self, who: &Wallet, action: Action) -> Result<Outcome> {
        self.route.call(who, Some(self.id), action)
    }
    fn begin(&self, who: &Wallet) -> Result<Signed<Challenge>> {
        let ChallengeIssued(c) = self.call(
            who,
            BeginRecovery {
                version: 1,
                recipient: self.reply.credential(),
            },
        )?
        else {
            anyhow::bail!("no challenge")
        };
        Ok(c)
    }
    fn approve(&self, who: &Wallet) -> Result<Challenge> {
        let challenge = self.begin(who)?;
        ensure!(matches!(
            self.call(
                who,
                SubmitEvidence {
                    challenge: challenge.reference()?
                }
            )?,
            Approved { .. }
        ));
        Ok(challenge.body)
    }
    fn status(&self) -> Result<Status> {
        let Current(s) = self.call(&self.writer, GetStatus)? else {
            anyhow::bail!("no status")
        };
        Ok(s)
    }
}
fn case(w: &World) -> &Case {
    w.recovery.as_ref().unwrap()
}
#[when("a writer enrolls with two recovery authorities and stores a complete snapshot")]
fn enroll(w: &mut World) -> Result<()> {
    let c = w.recovery.as_mut().unwrap();
    let terms = c.route.describe()?;
    ensure!(terms.unattended().is_ok() == (c.host != "reviewed"));
    let operation = EnrollRecovery(Enrollment {
        terms,
        writer: c.writer.credential(),
        authorities: vec![c.first.credential(), c.second.credential()],
    });
    let request = c.route.sign(&c.admin, Some(c.id), operation.clone())?;
    let mut channel = c.route.connect(&c.admin)?;
    let reply = channel.exchange(&request)?;
    assert!(matches!(reply.body.outcome, Enrolled(_)));
    assert_eq!(reply, channel.exchange(&request)?);
    assert_eq!(c.call(&c.first, operation)?, Refused);
    assert_eq!(
        c.call(&c.first, Action::store(1, None, b"synthetic"))?,
        Refused
    );
    assert_eq!(c.call(&c.first, TerminateAgreement)?, Refused);
    let Stored(receipt) = c.call(&c.writer, Action::store(1, None, b"synthetic"))? else {
        anyhow::bail!("no receipt")
    };
    c.receipt = Some(receipt);
    assert_eq!(c.status()?.latest, c.receipt);
    Ok(())
}
#[then("concurrent successors yield one receipt even after a lost response and restart")]
fn race(w: &mut World) -> Result<()> {
    let c = w.recovery.as_mut().unwrap();
    let parent = c.receipt.as_ref().unwrap().body.digest;
    let requests = [b"a", b"b"].map(|v| {
        c.route
            .sign(&c.writer, Some(c.id), Action::store(2, Some(parent), v))
            .unwrap()
    });
    let run = |q: &Signed<Request>| c.route.connect(&c.writer)?.exchange(q);
    let replies = std::thread::scope(|s| {
        let first = s.spawn(|| run(&requests[0]));
        let second = run(&requests[1]);
        [first.join().unwrap().unwrap(), second.unwrap()]
    });
    assert_eq!(
        replies
            .iter()
            .filter(|r| matches!(r.body.outcome, Stored(_)))
            .count(),
        1
    );
    c.service.take();
    let (server, route) = start(&c.host, &w.temp.0)?;
    assert_eq!(route, c.route);
    c.service = Some(server);
    for (request, response) in requests.iter().zip(replies) {
        assert_eq!(c.route.connect(&c.writer)?.exchange(request)?, response);
    }
    assert_eq!(c.status()?.latest.unwrap().body.version, 2);
    Ok(())
}
#[then("another agreement, an unrelated proof and the wrong reply key cannot retrieve")]
fn scope(w: &mut World) -> Result<()> {
    let c = case(w);
    let challenge = c.begin(&c.first)?;
    let proof = SubmitEvidence {
        challenge: challenge.reference()?,
    };
    assert_eq!(
        c.route.call(&c.first, Some(Id::new()?), proof.clone())?,
        Refused
    );
    assert_eq!(c.call(&c.second, proof.clone())?, Refused);
    assert_eq!(
        c.call(
            &c.first,
            SubmitEvidence {
                challenge: Address::of(b"other")
            }
        )?,
        Refused
    );
    ensure!(matches!(c.call(&c.first, proof)?, Approved { .. }));
    let action = RetrieveSnapshot {
        attempt: challenge.body.attempt,
    };
    assert_eq!(c.call(&c.first, action.clone())?, Refused);
    for _ in 0..2 {
        let Snapshot { receipt, data } = c.call(&c.reply, action.clone())? else {
            anyhow::bail!("no release")
        };
        assert_eq!(data, b"synthetic");
        assert_eq!(Some(receipt), c.receipt);
    }
    Ok(())
}
#[then("withdrawal stops pending and approved attempts on open circuits")]
fn revoke(w: &mut World) -> Result<()> {
    let c = case(w);
    let pending = c.begin(&c.first)?;
    let challenge = c.begin(&c.first)?;
    let proof = c.route.sign(
        &c.first,
        Some(c.id),
        SubmitEvidence {
            challenge: challenge.reference()?,
        },
    )?;
    let mut first = c.route.connect(&c.first)?;
    let approved = first.exchange(&proof)?;
    ensure!(matches!(approved.body.outcome, Approved { .. }));
    let mut open = c.route.connect(&c.reply)?;
    let read = c.route.sign(
        &c.reply,
        Some(c.id),
        RetrieveSnapshot {
            attempt: challenge.body.attempt,
        },
    )?;
    ensure!(matches!(
        open.exchange(&read)?.body.outcome,
        Snapshot { .. }
    ));
    ensure!(matches!(
        c.call(
            &c.admin,
            RevokeRecovery {
                authority: c.first.credential()
            }
        )?,
        Revoked { .. }
    ));
    assert_eq!(open.exchange(&read)?.body.outcome, Refused);
    assert_eq!(
        c.call(
            &c.first,
            SubmitEvidence {
                challenge: pending.reference()?
            }
        )?,
        Refused
    );
    assert_eq!(first.exchange(&proof)?, approved);
    assert_eq!(open.exchange(&read)?.body.outcome, Refused);
    Ok(())
}
#[then("the other authority still recovers until termination")]
fn end(w: &mut World) -> Result<()> {
    let c = case(w);
    let read = RetrieveSnapshot {
        attempt: c.approve(&c.second)?.attempt,
    };
    ensure!(matches!(c.call(&c.reply, read.clone())?, Snapshot { .. }));
    let stop = c.route.sign(&c.admin, Some(c.id), TerminateAgreement)?;
    let mut admin = c.route.connect(&c.admin)?;
    let decision = admin.exchange(&stop)?;
    let Terminated { retain_through } = decision.body.outcome else {
        anyhow::bail!("no termination")
    };
    assert_eq!(
        retain_through,
        c.receipt.as_ref().unwrap().body.retain_through
    );
    assert_eq!(admin.exchange(&stop)?, decision);
    assert_eq!(c.call(&c.reply, read)?, Refused);
    assert_eq!(c.call(&c.writer, GetStatus)?, Refused);
    Ok(())
}
#[then("incomplete, over-quota and conflicting commands cannot advance the receipt")]
fn bounds(w: &mut World) -> Result<()> {
    let c = case(w);
    let parent = Some(c.receipt.as_ref().unwrap().body.digest);
    let mut incomplete = Action::store(2, parent, b"partial");
    if let StoreSnapshot { data, .. } = &mut incomplete {
        data.pop();
    }
    let request = c.route.sign(&c.writer, Some(c.id), incomplete)?;
    let mut ch = c.route.connect(&c.writer)?;
    assert_eq!(ch.exchange(&request)?.body.outcome, Refused);
    let mut changed = request.body;
    changed.action = Action::store(2, parent, b"full");
    assert_eq!(ch.exchange(&c.writer.sign(changed)?)?.body.outcome, Refused);
    assert_eq!(
        c.call(&c.writer, Action::store(2, parent, &[1; 32]))?,
        Refused
    );
    assert_eq!(c.status()?.latest, c.receipt);
    Ok(())
}
#[then("an expired attempt cannot release another copy")]
fn expire(w: &mut World) -> Result<()> {
    let c = case(w);
    let challenge = c.approve(&c.first)?;
    let read = RetrieveSnapshot {
        attempt: challenge.attempt,
    };
    super::wait_until(challenge.through + 1)?;
    assert_eq!(c.call(&c.reply, read)?, Refused);
    Ok(())
}
#[then("an unattended client declines the terms and a consenting client awaits approval")]
fn review(w: &mut World) -> Result<()> {
    enroll(w)?;
    let c = case(w);
    let challenge = c.begin(&c.first)?;
    let proof = SubmitEvidence {
        challenge: challenge.reference()?,
    };
    ensure!(matches!(c.call(&c.first, proof.clone())?, Pending { .. }));
    let attempt = challenge.body.attempt;
    assert_eq!(c.call(&c.reply, RetrieveSnapshot { attempt })?, Refused);
    ensure!(
        provider(&c.host, &w.temp.0)
            .args(["approve", &c.id.to_string(), &attempt.to_string()])
            .status()?
            .success()
    );
    ensure!(matches!(c.call(&c.first, proof)?, Approved { .. }));
    Ok(())
}
