//! One small, temporary circuit. A network pin and a peer certificate are
//! enough to ask for access. They grant no rights over a participant's data.
use anyhow::{Context, Result, ensure};
use client::{
    direct::{Addresses, PROFILE, Published, ReaderAccess, Request},
    invitation::{Claim, Offer},
};
use crypto::{Address, Credential, Id, Signed, Wallet};
use protocol::{Connect, Pattern, Session, Welcome};
use std::{
    sync::{
        Mutex,
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};
use transport::{endpoint::Stream, packet_bounded, send};

pub struct Application {
    pub claim: Box<Signed<Claim>>,
    pub reply: SyncSender<Result<Signed<Offer>, String>>,
    pub deadline: Instant,
}

/// One configured neighbor per port. Share the rate limit across reconnects.
pub struct Attachment {
    pub peer: Address,
    pub control: Option<(
        std::sync::Arc<transport::link::Port>,
        runtime::transit::management::Contact,
    )>,
    pub bind: Addresses,
    pub storage: Credential,
    pub submissions: SyncSender<Application>,
    pub starts: Mutex<Vec<Instant>>,
}

impl Attachment {
    fn admit(&self) -> Result<()> {
        let mut starts = self
            .starts
            .lock()
            .map_err(|_| anyhow::anyhow!("attachment closed"))?;
        starts.retain(|t| t.elapsed() < Duration::from_secs(60));
        ensure!(starts.len() < 12, "attachment rate exceeded");
        starts.push(Instant::now());
        Ok(())
    }

    pub fn serve(&self, owner: &Wallet, mut stream: Stream) -> Result<()> {
        self.admit()?;
        let q: Signed<Connect> = serde_json::from_slice(
            &packet_bounded(&mut stream, 4096)?.context("missing attachment introduction")?,
        )?;
        q.verify(q.issuer)?;
        ensure!(
            q.body.network == owner.id()
                && q.body.service == owner.credential()
                && q.body.service_profile == PROFILE
                && q.body.profile == protocol::PROFILE,
            "wrong attachment service"
        );
        let key = crypto::random()?;
        let circuit = Id::new()?;
        let welcome = owner.sign(Welcome {
            request: q.reference()?,
            circuit,
            sealed_key: crypto::deliver_key(&q.body.recipient, &key)?,
        })?;
        send(&mut stream, &serde_json::to_vec(&Ok::<_, String>(welcome))?)?;
        let session = Session::server(circuit, key);
        let frame =
            packet_bounded(&mut stream, 64 * 1024)?.context("missing attachment request")?;
        let (seq, pattern, request) = session.receive(0, &frame)?;
        let result = self
            .decide(owner, q.issuer, pattern, request)
            .map_err(|e| e.to_string());
        let reply = session.reply(seq, pattern, result)?;
        ensure!(reply.len() <= 16384, "attachment reply too large");
        send(&mut stream, &reply)
    }

    fn decide(
        &self,
        owner: &Wallet,
        caller: Credential,
        pattern: Pattern,
        request: Request,
    ) -> Result<serde_json::Value> {
        match (pattern, request) {
            (Pattern::Query, Request::Challenge { nonce, contact }) => {
                let now = types::now()?;
                Published::check(&contact, owner.credential(), now)?;
                let host = &contact.body;
                ensure!(
                    host.addresses == self.bind && host.storage.binding.issuer == self.storage,
                    "different reader installation"
                );
                let until = host
                    .attachment
                    .body
                    .until
                    .min(host.directory.binding.body.until)
                    .min(host.storage.binding.body.until);
                if let Some((port, relay)) = &self.control {
                    // Admission survives an unavailable provider. A repeat challenge
                    // can retry the same standing agreement without enrollment.
                    if let Err(error) = port
                        .dial()
                        .and_then(|link| relay.activate(&link, owner, self.peer, until))
                    {
                        eprintln!("reader delivery pending. {error:#}");
                    }
                }
                Ok(serde_json::to_value(owner.sign(ReaderAccess {
                    nonce,
                    session: caller,
                    peer: self.peer,
                    contact: contact.reference()?,
                    storage: self.storage,
                    from: now,
                    until,
                })?)?)
            }
            (Pattern::Command, Request::Redeem(claim)) => {
                claim.verify(claim.issuer)?;
                claim.body.check(claim.issuer, owner.credential())?;
                let (reply, receipt) = mpsc::sync_channel(1);
                let limit = Duration::from_secs(25);
                self.submissions
                    .try_send(Application {
                        claim,
                        reply,
                        deadline: Instant::now() + limit,
                    })
                    .map_err(|_| anyhow::anyhow!("operator busy"))?;
                let result = receipt
                    .recv_timeout(limit)
                    .context("enrollment outcome unknown")?;
                Ok(serde_json::to_value(result.map_err(anyhow::Error::msg)?)?)
            }
            _ => anyhow::bail!("unavailable attachment operation"),
        }
    }
}
