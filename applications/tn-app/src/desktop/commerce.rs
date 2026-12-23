//! A catalog is approved data. A parts order uses a separately configured
//! counterparty. Only signed, reviewed instructions enter the local outbox.
use super::{Desktop, Input, Outcome};
use crate::storage::{Space, atomic};
use anyhow::{Context, Result, ensure};
use app_runtime::selections::{OrderRequest, UnitPrice};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use tn_app::{
    estimate::{
        Catalog,
        orders::{self, Action, Host, Request, ResultCode},
    },
    kit::PublicLink,
};
use trust_network::{
    Address, Credential, Id, Signer,
    activity::{
        Attempt, Category, Claim, Direction, Evidence, Operation, Outcome as Observed, Recipient,
        Rule, Scope, Trace,
    },
    resources::{Content, Record},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prices {
    supplier: Credential,
    link: PublicLink,
    objects: Vec<(Address, Vec<u8>)>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Terms {
    provider: Credential,
    stock: u64,
    reserve: u64,
    purchase: u64,
    limit: u64,
    through: u64,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Eq)]
struct Journal {
    pending: Option<Request>,
    hold: Option<Request>,
}

pub(super) struct Order {
    host: Host,
    terms: Terms,
    journal: Journal,
    request: Request,
    status: bool,
    path: PathBuf,
}

pub(super) enum Review {
    Load(Trace, u32),
    Apply(Trace, Address, UnitPrice, bool),
    Order(Trace, Box<Order>),
}

fn instruction(action: Action) -> Operation {
    match action {
        Action::Stock => Operation::Stock,
        Action::Reserve => Operation::Reserve,
        Action::Buy => Operation::Purchase,
        Action::Cancel => Operation::CancelOrder,
    }
}

fn desk(trace: &Trace, action: Action, provider: Id, id: Id) -> Attempt {
    trace.attempt(
        instruction(action),
        Recipient::SimulatedDesk(provider),
        Scope::order(id),
    )
}

impl Review {
    pub(super) fn purchase(&self) -> bool {
        matches!(self,Self::Order(_,o) if !o.status && o.request.action==Action::Buy)
    }
    fn decision(&self, allowed: bool) {
        let (trace, step, scope) = match self {
            Self::Load(trace, _) | Self::Apply(trace, ..) => {
                (trace, Operation::Catalog, Scope::Session)
            }
            Self::Order(trace, order) => (
                trace,
                if order.status {
                    Operation::OrderStatus
                } else {
                    instruction(order.request.action)
                },
                Scope::order(order.request.operation),
            ),
        };
        trace.permission(step, scope, Rule::Confirmation, allowed);
        if !allowed {
            trace.finish(Observed::Refused);
        }
    }
}

fn now() -> Result<u64> {
    Ok(std::time::UNIX_EPOCH.elapsed()?.as_secs())
}

fn terms(profile: &Path) -> Result<Terms> {
    Ok(serde_json::from_slice(&crate::release::read_limit(
        &profile.join("parts.json"),
        4096,
    )?)?)
}

fn current(space: &Space) -> Result<Journal> {
    Ok(space.load("current")?.unwrap_or_default())
}

impl Desktop {
    fn commerce_trace(&self, step: Operation) -> Trace {
        self.library
            .action(self.page.guest.as_ref().map(|g| &g.pin), step)
    }

    fn customer(&self, trace: &Trace) -> Result<&super::files::Settings> {
        let files = self
            .library
            .work
            .as_ref()
            .and_then(|w| w.files.as_ref())
            .context("network required")?;
        ensure!(!files.options.offline, "offline");
        files
            .signer
            .as_ref()
            .context("no visitor")?
            .check_observed(trace)?;
        Ok(files)
    }
    fn order_space(&self, trace: &Trace) -> Result<Space> {
        let account = self.customer(trace)?;
        self.library.work.as_ref().unwrap().store.scope(
            account.network.issuer,
            account.signer.as_ref().unwrap().id(),
            "desktop/orders-v1",
        )
    }

    fn active_buyer(&self) -> Result<String> {
        let guest = self.page.guest.as_ref().context("missing instance")?;
        ensure!(
            guest.live() && guest.waiting() && self.context == self.page.context,
            "worker lost"
        );
        Ok(guest.pin.label())
    }

    pub(super) fn ask_price(&mut self, part: u32) {
        let trace = self.commerce_trace(Operation::Catalog);
        let (Some(path), Ok(app)) = (&self.import, self.active_buyer()) else {
            trace.finish(Observed::LocalFailure);
            return self.refuse("Unavailable");
        };
        self.review_commerce(
            Review::Load(trace, part),
            vec![
                app,
                format!(
                    "Verify the signed catalog in {path:?} for part {part}? No supplier request."
                ),
            ],
        );
    }

    fn price(&self, part: u32, trace: &Trace) -> Result<(Review, Vec<String>)> {
        let path = self.import.as_ref().context("no input")?;
        let bytes = crate::release::read_limit(path, 8 << 20)?;
        let Prices {
            supplier,
            link,
            objects,
        } = serde_json::from_slice(&bytes)?;
        let objects = BTreeMap::from_iter(objects);
        let verified = trace.attempt(
            Operation::Catalog,
            Recipient::Local,
            Scope::item(link.record.body.item),
        );
        let catalog = Catalog::open(supplier, link.record.body.item, &link, |h| {
            objects.get(&h).cloned().context("missing block")
        })
        .inspect_err(|_| verified.finish(Observed::LocalFailure))?;
        verified.trust(Claim::Catalog, Evidence::SupplierSignature);
        verified.finish(Observed::Acknowledged);
        let at = now()?;
        let estimate = catalog.edit(String::new(), part, 1, at)?;
        let pin = estimate.catalog.clone();
        let mut rows = vec![
            self.active_buyer()?,
            format!(
                "Supplier {} key {}",
                supplier.id,
                Address::of(&supplier.key)
            ),
            format!(
                "Catalog {} item {} r{} digest {}",
                pin.item.collection.collection, pin.item.key, pin.revision, pin.digest
            ),
            format!(
                "Part {part} costs {} credits, valid from {} until {} exclusive",
                estimate.unit, estimate.dates.from, estimate.dates.until
            ),
        ];
        if estimate.needs_confirmation(at) {
            rows.push("Outside validity window. Confirm using this historical price?".into())
        } else {
            rows.push("Apply this price to the private estimate?".into())
        }
        Ok((
            Review::Apply(
                trace.clone(),
                Address::of(&bytes),
                UnitPrice {
                    part,
                    unit: estimate.unit,
                    valid_from: estimate.dates.from,
                    valid_until: estimate.dates.until,
                    revision: pin.revision,
                    digest: pin.digest.to_string(),
                },
                estimate.needs_confirmation(at),
            ),
            rows,
        ))
    }

    fn offer(&self, requested: OrderRequest, trace: &Trace) -> Result<(Order, Vec<String>)> {
        if matches!(requested, OrderRequest::Purchase) {
            self.purchase_ticket()?.check(None)?;
        }
        let account = self.customer(trace)?;
        let payer = account.signer.as_ref().unwrap().credential();
        let profile = self.profile.directory().context("no profile")?;
        let terms = terms(profile)?;
        let space = self.order_space(trace)?;
        let journal = current(&space)?;
        let key = Address::of(&serde_json::to_vec(&(
            account.network.issuer,
            payer,
            terms.provider,
        ))?);
        let path = profile.join("parts").join(key.to_string());
        let host = Host::open(&path, payer, terms.provider)?;
        let status = matches!(requested, OrderRequest::Reconcile);
        let request = if status {
            journal.pending.clone().context("no unresolved order")?
        } else {
            ensure!(
                journal.pending.is_none() && now()? <= terms.through,
                "pending or expired"
            );
            let (action, part, cost, hold) = match requested {
                OrderRequest::Stock(part) => (Action::Stock, part, terms.stock, None),
                OrderRequest::Reserve(part) => {
                    ensure!(journal.hold.is_none(), "existing reservation");
                    (Action::Reserve, part, terms.reserve, None)
                }
                OrderRequest::Purchase | OrderRequest::Cancel => {
                    let hold = journal.hold.as_ref().context("no reservation")?;
                    ensure!(
                        hold.provider == terms.provider && hold.persona == payer,
                        "changed parties"
                    );
                    let (action, cost) = if matches!(requested, OrderRequest::Cancel) {
                        (Action::Cancel, 0)
                    } else {
                        (Action::Buy, terms.purchase)
                    };
                    (action, hold.part, cost, Some(hold.operation))
                }
                OrderRequest::Reconcile => unreachable!(),
            };
            host.offer(action, part, cost, terms.limit, terms.through, hold)?
        };
        ensure!(
            request.provider == terms.provider && request.persona == payer,
            "changed parties"
        );
        let question = if status {
            "Check the signed receipt locally? This cannot send another order."
        } else {
            "Sign this one instruction for the local parts desk? It learns the part, payer and terms. The estimate stays private."
        };
        let rows = vec![
            self.active_buyer()?,
            format!(
                "Network {} supplier key {}",
                account.network.issuer.id,
                Address::of(&terms.provider.key)
            ),
            request.review(),
            format!("Session {}", request.session),
            question.into(),
        ];
        Ok((
            Order {
                host,
                terms,
                request,
                journal,
                status,
                path,
            },
            rows,
        ))
    }

    pub(super) fn ask_order(&mut self, request: OrderRequest) {
        let trace = self.commerce_trace(match request {
            OrderRequest::Stock(_) => Operation::Stock,
            OrderRequest::Reserve(_) => Operation::Reserve,
            OrderRequest::Purchase => Operation::Purchase,
            OrderRequest::Cancel => Operation::CancelOrder,
            OrderRequest::Reconcile => Operation::OrderStatus,
        });
        match self.offer(request, &trace) {
            Ok((review, rows)) => {
                self.review_commerce(Review::Order(trace, Box::new(review)), rows)
            }
            Err(_) => {
                trace.finish(Observed::LocalFailure);
                self.refuse("Unavailable");
            }
        }
    }

    fn process_order(&self, review: Order, trace: &Trace) -> Result<(Outcome, Observed)> {
        let Order {
            host,
            terms: accepted,
            request,
            journal: mut state,
            status,
            path,
        } = review;
        let ticket = (!status && request.action == Action::Buy)
            .then(|| self.purchase_ticket())
            .transpose()?;
        let space = self.order_space(trace)?;
        let _lock = space.lock()?;
        ensure!(
            current(&space)? == state
                && terms(self.profile.directory().context("no profile")?)? == accepted,
            "review changed"
        );
        let id = request.operation;
        self.active_buyer()?;
        if !status {
            let signer = self.customer(trace)?.signer.as_deref().unwrap();
            let approval = host.approve(
                &request,
                now()?,
                true,
                |_| true,
                |file| {
                    if let Some(t) = &ticket {
                        t.check(None)?;
                    }
                    signer.observed(trace).sign(Record {
                        item: request.item()?,
                        revision: 1,
                        schema: orders::SCHEMA.into(),
                        content: Content::Value(crate::release::read_limit(file, 4096)?),
                    })
                },
            )?;
            ensure!(approval == orders::Outcome::Pending, "unsigned");
            self.active_buyer()?;
            signer.check_observed(trace)?;
            ensure!(
                terms(self.profile.directory().context("no profile")?)? == accepted,
                "terms changed during signing"
            );
            let mut queued = false;
            host.dispatch(id, now()?, |claim| {
                if let Some(t) = &ticket {
                    t.check(None)?;
                }
                state.pending = Some(request.clone());
                space.save("current", &state)?;
                let bytes = serde_json::to_vec(claim)?;
                let outbox = desk(trace, request.action, request.provider.id, id);
                atomic(&path.join(format!("{id}.outgoing")), &bytes, false)
                    .inspect_err(|_| outbox.finish(Observed::Unknown))?;
                // Only the local write was observed. The broker runs separately.
                outbox.access(Direction::Out, Category::OrderFields);
                outbox.order_terms(request.price, request.ceiling, request.through);
                outbox.finish(Observed::Pending);
                queued = true;
                Ok(None)
            })?;
            if !queued {
                // A durable queue write may have failed after rename. Never
                // retry an ambiguous operation under a new ID.
                ensure!(current(&space)? == state, "failed to journal order");
                return Ok((Outcome::Refused("Indeterminate".into()), Observed::Unknown));
            }
            return Ok((
                Outcome::Content(format!("Pending {id}. Check order status.")),
                Observed::Pending,
            ));
        }
        let check = desk(trace, request.action, request.provider.id, id);
        let outcome = host
            .reconcile(id, |_| {
                let file = path.join(format!("{id}.incoming"));
                if file.try_exists()? {
                    Ok(Some(serde_json::from_slice(&crate::release::read_limit(
                        &file, 65536,
                    )?)?))
                } else {
                    Ok(None)
                }
            })
            .inspect_err(|_| check.finish(Observed::Unknown))?;
        let (reply, charged) = match outcome {
            orders::Outcome::Completed(signed) => {
                let part = request.part;
                let receipt = signed.body;
                match receipt.result {
                    ResultCode::Reserved => state.hold = Some(request),
                    ResultCode::Purchased | ResultCode::Cancelled => state.hold = None,
                    _ => (),
                }
                let reply = if let Some(count) = receipt.available {
                    Outcome::Stock((part, count))
                } else {
                    Outcome::Content(format!(
                        "{:?} charged {} credits. Receipt {id}",
                        receipt.result, receipt.charged
                    ))
                };
                (reply, receipt.charged)
            }
            orders::Outcome::Failed(result) => {
                if result == ResultCode::Expired && request.hold.is_some() {
                    state.hold = None;
                }
                (
                    Outcome::Content(format!("{result:?}. No charge. Receipt {id}")),
                    0,
                )
            }
            _ => {
                check.finish(Observed::Unknown);
                return Ok((Outcome::Refused("Indeterminate".into()), Observed::Unknown));
            }
        };
        // Fresh and cached receipts both passed the signature, request digest,
        // result and amount checks. Record that evidence even if cleanup fails.
        check.access(Direction::In, Category::Receipt);
        check.trust(Claim::Receipt, Evidence::SupplierSignature);
        check.charge(charged);
        check.finish(Observed::Simulated);
        state.pending = None;
        space.save("current", &state)?;
        Ok((reply, Observed::Recovered))
    }

    pub(super) fn decide_commerce(&mut self, review: Review, allowed: bool) {
        let allowed = allowed && self.active_buyer().is_ok();
        review.decision(allowed);
        if !allowed {
            return self.refuse("Denied");
        }
        match review {
            Review::Load(trace, part) => match self.price(part, &trace) {
                Ok((review, rows)) => self.review_commerce(review, rows),
                Err(_) => {
                    trace.finish(Observed::LocalFailure);
                    self.refuse("Failed");
                }
            },
            Review::Apply(trace, digest, quote, historical) => {
                if !historical
                    && !now().is_ok_and(|at| (quote.valid_from..quote.valid_until).contains(&at))
                {
                    trace.finish(Observed::Conflict);
                    return self.refuse("Conflict");
                }
                if !self.import.as_ref().is_some_and(|path| {
                    crate::release::read_limit(path, 8 << 20)
                        .is_ok_and(|data| Address::of(&data) == digest)
                }) {
                    trace.finish(Observed::Conflict);
                    return self.refuse("Conflict");
                }
                let guest = self.page.guest.as_ref().unwrap();
                let before = guest.generation();
                let delivery = trace.attempt(
                    Operation::Catalog,
                    Recipient::Guest(super::observe::guest(&guest.pin)),
                    Scope::Session,
                );
                self.send(false, Input::Reply(Outcome::Price(quote)));
                if self
                    .page
                    .guest
                    .as_ref()
                    .is_some_and(|guest| guest.generation() > before)
                {
                    delivery.access(Direction::Out, Category::UnitPrice);
                    delivery.finish(Observed::Acknowledged);
                    trace.finish(Observed::Acknowledged);
                } else {
                    delivery.finish(Observed::Unknown);
                    trace.finish(Observed::Unknown);
                }
            }
            Review::Order(trace, order) => match self.process_order(*order, &trace) {
                Ok((reply, observed)) => {
                    trace.finish(observed);
                    self.send(false, Input::Reply(reply));
                }
                Err(_) => {
                    trace.finish(Observed::LocalFailure);
                    self.refuse("Failed");
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::activity::{Capture, Guest, Review as History, Snapshot, Source};

    #[test]
    fn repeated_receipt_after_restart_counts_one_simulated_purchase() -> Result<()> {
        let (network, payer, supplier, order) = (Id::new()?, Id::new()?, Id::new()?, Id::new()?);
        let mut history = History::default();
        let mut observe = |id, result, expected| -> Result<()> {
            let capture = Capture::new(Source::Desktop, 32);
            let trace = capture.action(
                Some(Guest::Panels),
                Operation::OrderStatus,
                Some(network),
                Some(payer),
            );
            let check = desk(&trace, Action::Buy, supplier, id);
            if result == Observed::Simulated {
                check.charge(49);
            }
            check.finish(result);
            let bytes = capture.snapshot().encode()?;
            let snapshot = Snapshot::decode(&bytes)?;
            history.import(&snapshot)?;
            history.import(&snapshot)?;
            let totals = history.totals(|_| true);
            assert_eq!(totals.simulated_orders, expected);
            assert_eq!(totals.simulated_credits, expected as u128 * 49);
            assert_eq!((totals.sent, totals.recipients), (0, 0));
            Ok(())
        };
        observe(order, Observed::Unknown, 0)?;
        observe(order, Observed::Simulated, 1)?;
        observe(order, Observed::Simulated, 1)?;
        observe(Id::new()?, Observed::Simulated, 2)?;
        assert_eq!(history.totals(|_| true).attempts, 4);
        Ok(())
    }
}
