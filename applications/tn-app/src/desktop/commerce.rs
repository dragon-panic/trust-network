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
    Address, Credential, Signer,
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
    Load(u32),
    Apply(Address, UnitPrice, bool),
    Order(Box<Order>),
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
    fn customer(&self) -> Result<&super::files::Settings> {
        let files = self
            .library
            .work
            .as_ref()
            .and_then(|w| w.files.as_ref())
            .context("network required")?;
        ensure!(!files.options.offline, "offline");
        files.signer.as_ref().context("no visitor")?.check()?;
        Ok(files)
    }
    fn order_space(&self) -> Result<Space> {
        let account = self.customer()?;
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
        let (Some(path), Ok(app)) = (&self.import, self.active_buyer()) else {
            return self.refuse("Unavailable");
        };
        self.review_commerce(
            Review::Load(part),
            vec![
                app,
                format!(
                    "Verify the signed catalog in {path:?} for part {part}? No supplier request."
                ),
            ],
        );
    }

    fn price(&self, part: u32) -> Result<(Review, Vec<String>)> {
        let path = self.import.as_ref().context("no input")?;
        let bytes = crate::release::read_limit(path, 8 << 20)?;
        let Prices {
            supplier,
            link,
            objects,
        } = serde_json::from_slice(&bytes)?;
        let objects = BTreeMap::from_iter(objects);
        let catalog = Catalog::open(supplier, link.record.body.item, &link, |h| {
            objects.get(&h).cloned().context("missing block")
        })?;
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

    fn offer(&self, requested: OrderRequest) -> Result<(Order, Vec<String>)> {
        let account = self.customer()?;
        let payer = account.signer.as_ref().unwrap().credential();
        let profile = self.profile.directory().context("no profile")?;
        let terms = terms(profile)?;
        let space = self.order_space()?;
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
        match self.offer(request) {
            Ok((review, rows)) => self.review_commerce(Review::Order(Box::new(review)), rows),
            Err(_) => self.refuse("Unavailable"),
        }
    }

    fn process_order(&self, review: Order) -> Result<Outcome> {
        let Order {
            host,
            terms: accepted,
            request,
            journal: mut state,
            status,
            path,
        } = review;
        let space = self.order_space()?;
        let _lock = space.lock()?;
        ensure!(
            current(&space)? == state
                && terms(self.profile.directory().context("no profile")?)? == accepted,
            "review changed"
        );
        let id = request.operation;
        self.active_buyer()?;
        if !status {
            let signer = self.customer()?.signer.as_deref().unwrap();
            let approval = host.approve(
                &request,
                now()?,
                true,
                |_| true,
                |file| {
                    signer.sign(Record {
                        item: request.item()?,
                        revision: 1,
                        schema: orders::SCHEMA.into(),
                        content: Content::Value(crate::release::read_limit(file, 4096)?),
                    })
                },
            )?;
            ensure!(approval == orders::Outcome::Pending, "unsigned");
            self.active_buyer()?;
            signer.check()?;
            ensure!(
                terms(self.profile.directory().context("no profile")?)? == accepted,
                "terms changed during signing"
            );
            let mut queued = false;
            host.dispatch(id, now()?, |claim| {
                state.pending = Some(request.clone());
                space.save("current", &state)?;
                atomic(
                    &path.join(format!("{id}.outgoing")),
                    &serde_json::to_vec(claim)?,
                    false,
                )?;
                queued = true;
                Ok(None)
            })?;
            if !queued {
                // A durable queue write may have failed after rename. Never
                // retry an ambiguous operation under a new ID.
                ensure!(current(&space)? == state, "failed to journal order");
                return Ok(Outcome::Refused("Indeterminate".into()));
            }
            return Ok(Outcome::Content(format!(
                "Pending {id}. Check order status."
            )));
        }
        let outcome = host.reconcile(id, |_| {
            let file = path.join(format!("{id}.incoming"));
            if file.try_exists()? {
                Ok(Some(serde_json::from_slice(&crate::release::read_limit(
                    &file, 65536,
                )?)?))
            } else {
                Ok(None)
            }
        })?;
        let reply = match outcome {
            orders::Outcome::Completed(signed) => {
                let part = request.part;
                let receipt = signed.body;
                match receipt.result {
                    ResultCode::Reserved => state.hold = Some(request),
                    ResultCode::Purchased | ResultCode::Cancelled => state.hold = None,
                    _ => (),
                }
                if let Some(count) = receipt.available {
                    Outcome::Stock((part, count))
                } else {
                    Outcome::Content(format!(
                        "{:?} charged {} credits. Receipt {id}",
                        receipt.result, receipt.charged
                    ))
                }
            }
            orders::Outcome::Failed(result) => {
                if result == ResultCode::Expired && request.hold.is_some() {
                    state.hold = None;
                }
                Outcome::Content(format!("{result:?}. No charge. Receipt {id}"))
            }
            _ => return Ok(Outcome::Refused("Indeterminate".into())),
        };
        state.pending = None;
        space.save("current", &state)?;
        Ok(reply)
    }

    pub(super) fn accept_commerce(&mut self, review: Review) {
        if self.active_buyer().is_err() {
            return self.refuse("Denied");
        }
        let reply = match review {
            Review::Load(part) => {
                return match self.price(part) {
                    Ok((review, rows)) => self.review_commerce(review, rows),
                    Err(_) => self.refuse("Failed"),
                };
            }
            Review::Apply(digest, quote, historical) => {
                if !historical
                    && !now().is_ok_and(|at| (quote.valid_from..quote.valid_until).contains(&at))
                {
                    return self.refuse("Conflict");
                }
                if !self.import.as_ref().is_some_and(|path| {
                    crate::release::read_limit(path, 8 << 20)
                        .is_ok_and(|data| Address::of(&data) == digest)
                }) {
                    return self.refuse("Conflict");
                }
                Ok(Outcome::Price(quote))
            }
            Review::Order(order) => self.process_order(*order),
        };
        match reply {
            Ok(outcome) => {
                self.send(false, Input::Reply(outcome));
            }
            Err(_) => self.refuse("Failed"),
        }
    }
}
