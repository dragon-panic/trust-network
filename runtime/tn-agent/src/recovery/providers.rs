//! Retry each destination separately. Commands are saved before dispatch.
use super::*;
use service::{Action::*, Enrollment, Outcome::*, Receipt, Request, Route};

#[derive(Serialize, Deserialize)]
pub(super) struct Destination {
    name: String,
    pub pin: Pin,
    admin: Wallet,
    writer: Wallet,
    authority: Credential,
    enrollment: Option<Signed<Request>>,
    upload: Option<Signed<Request>>,
    queued: u64,
    withdrawal: Option<Signed<Request>>,
    pub confirmed: u64,
    receipt: Option<Signed<Receipt>>,
    decision: Option<Signed<service::Reply>>,
    error: Option<String>,
}
impl Destination {
    pub fn active(&self) -> bool {
        self.decision.is_none() && self.withdrawal.is_none()
    }
    pub fn status(&self) -> Value {
        json!({"name":self.name,"method":self.pin.terms.method,"limit":self.pin.terms.limit,
        "retention":self.pin.terms.retention,"service":self.pin.route.body.service.id.to_string(),"agreement":self.pin.agreement.to_string(),"confirmed":self.confirmed,
        "retain_through":self.receipt.as_ref().map(|r|r.body.retain_through),
        "expired":self.receipt.as_ref().is_some_and(|r|timestamp().is_ok_and(|t|t>r.body.retain_through)),
        "pending":self.upload.is_some()||self.enrollment.is_some(),"withdrawal_pending":self.withdrawal.is_some(),
        "decision":self.decision.as_ref().map(|r|&r.body.outcome),"error":self.error})
    }
    pub fn queue(&mut self, generation: u64, recipient: &[u8; 32], bytes: &[u8]) -> Result<bool> {
        if !self.active() || self.upload.is_some() {
            return Ok(false);
        }
        self.prepare(recipient, bytes)?;
        self.queued = generation;
        Ok(true)
    }
    pub fn prepare(&mut self, recipient: &[u8; 32], bytes: &[u8]) -> Result<()> {
        if !self.active() {
            return Ok(());
        }
        let version = self.receipt.as_ref().map_or(1, |r| r.body.version + 1);
        let parent = self.receipt.as_ref().map(|r| r.body.digest);
        let pin = &self.pin;
        let ad = ::backup::binding(pin.route.body.service, pin.agreement, version, parent)?;
        let data = ::backup::seal(recipient, &ad, bytes)?;
        ensure!(
            data.len() as u64 <= pin.terms.limit,
            "{} snapshot exceeds provider limit",
            self.name
        );
        self.upload = Some(pin.route.sign(
            &self.writer,
            Some(pin.agreement),
            service::Action::store(version, parent, &data),
        )?);
        Ok(())
    }
    fn send(&mut self) -> Result<()> {
        let route = &self.pin.route;
        if let Some(q) = &self.enrollment {
            ensure!(
                matches!(
                    route.connect(&self.admin)?.exchange(q)?.body.outcome,
                    Enrolled(_)
                ),
                "enrollment refused"
            );
            self.enrollment = None;
        }
        if let Some(q) = &self.withdrawal {
            let answer = route.connect(&self.admin)?.exchange(q)?;
            ensure!(
                matches!(answer.body.outcome, Terminated { .. } | Revoked { .. }),
                "withdrawal refused"
            );
            self.decision = Some(answer);
            self.withdrawal = None;
            self.upload = None;
        }
        if let Some(q) = &self.upload {
            let Stored(receipt) = route.connect(&self.writer)?.exchange(q)?.body.outcome else {
                anyhow::bail!("snapshot refused")
            };
            ensure!(
                receipt.body.retain_through >= timestamp()?,
                "receipt expired"
            );
            self.receipt = Some(receipt);
            self.confirmed = self.queued;
            self.upload = None;
        }
        Ok(())
    }
}
pub(super) fn deliver(plan: &mut Plan, path: &Path) -> Result<()> {
    for i in 0..plan.providers.len() {
        let p = &mut plan.providers[i];
        p.error = p.send().err().map(|e| e.to_string());
        save(path, plan, true)?;
    }
    Ok(())
}
fn route(path: &Path) -> Result<Route> {
    let pin: Route = serde_json::from_slice(&read(path, 16384)?)?;
    pin.verify(pin.issuer)?;
    Ok(pin)
}
pub(super) fn add(plan: &mut Plan, kit: &Kit, tty: &mut Console, file: &Path) -> Result<()> {
    let route = route(file)?;
    let name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .context("missing provider name")?
        .to_owned();
    crate::sign::check_label(&name)?;
    ensure!(
        plan.providers.len() < 8
            && plan
                .providers
                .iter()
                .all(|p| p.name != name && p.pin.route.body.service.id != route.body.service.id),
        "duplicate or excess provider"
    );
    let terms = route.describe()?;
    terms.unattended()?;
    let agreement = Id::new()?;
    let authority = kit.authority(route.body.service, agreement)?.credential();
    let admin = Wallet::new()?;
    let writer = Wallet::new()?;
    approve(
        tty,
        &format!(
            "Enroll {name} at {:?} network {} service {} attachment fingerprint {}. Agreement {agreement}, {} bytes per snapshot, {} seconds retention, no fees. Only the kit may recover.",
            route.body.connection,
            route.issuer.id,
            route.body.service.id,
            route.reference()?,
            terms.limit,
            terms.retention
        ),
    )?;
    let request = route.sign(
        &admin,
        Some(agreement),
        EnrollRecovery(Enrollment {
            terms: terms.clone(),
            writer: writer.credential(),
            authorities: vec![authority],
        }),
    )?;
    plan.tested = None;
    plan.providers.push(Destination {
        name,
        pin: Pin {
            route,
            terms,
            agreement,
        },
        admin,
        writer,
        authority,
        enrollment: Some(request),
        upload: None,
        queued: 0,
        withdrawal: None,
        decision: None,
        confirmed: 0,
        receipt: None,
        error: None,
    });
    Ok(())
}
pub(super) fn end(
    plan: &mut Plan,
    path: &Path,
    tty: &mut Console,
    name: &str,
    terminate: bool,
) -> Result<()> {
    let p = plan
        .providers
        .iter_mut()
        .find(|p| p.name == name)
        .context("unknown provider")?;
    ensure!(
        p.withdrawal.is_none()
            && (p.active()
                || terminate
                    && p.decision
                        .as_ref()
                        .is_some_and(|r| matches!(r.body.outcome, Revoked { .. }))),
        "already withdrawn or pending"
    );
    let action = if terminate {
        TerminateAgreement
    } else {
        RevokeRecovery {
            authority: p.authority,
        }
    };
    approve(
        tty,
        &format!(
            "{action:?} at {name} for {}. Existing copies survive.",
            p.pin.agreement
        ),
    )?;
    plan.tested = None;
    p.withdrawal = Some(p.pin.route.sign(&p.admin, Some(p.pin.agreement), action)?);
    save(path, plan, true)?;
    deliver(plan, path)
}
pub(super) fn relocate(plan: &mut Plan, tty: &mut Console, file: &Path) -> Result<()> {
    let route = route(file)?;
    let p = plan
        .providers
        .iter_mut()
        .find(|p| {
            p.pin.route.issuer == route.issuer && p.pin.route.body.service == route.body.service
        })
        .context("changed authority requires a separate enrollment")?;
    approve(
        tty,
        &format!(
            "Replace endpoint for {} with {:?} fingerprint {}",
            p.name,
            route.body.connection,
            route.reference()?
        ),
    )?;
    let Current(status) = route.call(&p.writer, Some(p.pin.agreement), GetStatus)? else {
        anyhow::bail!("unknown agreement")
    };
    ensure!(
        status.available && status.latest == p.receipt,
        "unverified replacement"
    );
    plan.tested = None;
    p.pin.route = route;
    Ok(())
}
