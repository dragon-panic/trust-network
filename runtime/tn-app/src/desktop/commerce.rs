//! A catalog is approved data. A parts order uses a separately configured
//! counterparty. Only signed, reviewed instructions enter the local outbox.
use super::{Desktop, Input, Outcome, Pin};
use crate::storage::{Space, atomic};
use anyhow::{Context, Result, ensure};
use app_runtime::messages::{date, number};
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
    resources::{Content, Item, Record},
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

struct Order {
    network: Credential,
    host: Host,
    terms: Terms,
    journal: Journal,
    request: Request,
    status: bool,
    path: PathBuf,
}

struct Quote {
    supplier: Credential,
    item: Item,
    digest: Address,
    price: UnitPrice,
    historical: bool,
}

enum Proposal {
    Load(PathBuf, u32),
    Apply(Box<Quote>),
    Order(Box<Order>),
}

pub(super) struct Review {
    trace: Trace,
    pin: Pin,
    proposal: Proposal,
}

// Include canonical digits and Unix seconds beside local conventions. A
// separator in a credit amount is never a fractional unit. Beyond the civil
// calendar range the exact Unix time is still available.
fn amount(value: u64, region: &str) -> String {
    let formatted = number(value, region);
    if value < 1000 {
        formatted
    } else {
        format!("{formatted} ({value})")
    }
}

fn instant(value: u64, region: &str) -> String {
    let order = if region == "es-ES" { "DD/MM" } else { "MM/DD" };
    match date(value, region) {
        Some(local) => format!("{local} ({order}, Unix {value} s)"),
        None => format!("Unix {value} s UTC"),
    }
}

impl Quote {
    fn current(&self, data: &[u8], at: u64) -> bool {
        let valid = (self.price.valid_from..self.price.valid_until).contains(&at);
        valid != self.historical && self.digest == Address::of(data)
    }

    fn rows(&self, es: bool, region: &str) -> Vec<String> {
        let supplier = self.supplier.id;
        let key = Address::of(&self.supplier.key);
        let collection = self.item.collection.collection;
        let item = self.item.key;
        let UnitPrice {
            part,
            unit,
            revision,
            digest,
            valid_from,
            valid_until,
        } = &self.price;
        let cost = amount(*unit, region);
        let start = instant(*valid_from, region);
        let end = instant(*valid_until, region);
        if es {
            vec![
                format!("Proveedor {supplier} clave {key}"),
                format!("Catálogo {collection} elemento {item} r{revision} resumen {digest}"),
                format!(
                    "Pieza {part}. Precio por unidad en créditos enteros: {cost}. Vigente desde {start} inclusive hasta {end} exclusive."
                ),
                if self.historical {
                    "Fuera del período de validez. ¿Usar este precio histórico?"
                } else {
                    "¿Aplicar este precio al presupuesto privado?"
                }
                .into(),
            ]
        } else {
            vec![
                format!("Supplier {supplier} key {key}"),
                format!("Catalog {collection} item {item} r{revision} digest {digest}"),
                format!(
                    "Part {part} costs {cost} credits per unit, valid from {start} inclusive until {end} exclusive"
                ),
                if self.historical {
                    "Outside validity window. Confirm using this historical price?"
                } else {
                    "Apply this price to the private estimate?"
                }
                .into(),
            ]
        }
    }
}

fn order_rows(r: &Request, network: Id, status: bool, es: bool, region: &str) -> Vec<String> {
    let key = Address::of(&r.provider.key);
    let price = amount(r.price, region);
    let limit = amount(r.ceiling, region);
    let through = instant(r.through, region);
    let hold = r.hold.map_or_else(
        || if es { "ninguna" } else { "none" }.into(),
        |id| id.to_string(),
    );
    if es {
        let action = match r.action {
            Action::Stock => "Consultar existencias",
            Action::Reserve => "Reservar",
            Action::Buy => "Comprar",
            Action::Cancel => "Cancelar la reserva",
        };
        vec![
            format!("Red {network} clave del proveedor {key}"),
            format!("{action} · pieza {} · proveedor {} · pagador {} · precio {price} créditos · límite {limit} créditos · hasta {through} inclusive · reserva {hold} · operación {}", r.part, r.provider.id, r.persona.id, r.operation),
            format!("Sesión {}", r.session),
            if status {
                "¿Comprobar el recibo firmado localmente? Esto no puede enviar otro pedido."
            } else {
                "¿Firmar esta única instrucción para el servicio local de piezas? Recibirá la pieza, el pagador y las condiciones. El presupuesto seguirá siendo privado."
            }.into(),
        ]
    } else {
        vec![
            format!("Network {network} supplier key {key}"),
            format!("{:?} part {} · provider {} · payer {} · price {price} · limit {limit} credits · through {through} · hold {hold} · operation {}", r.action, r.part, r.provider.id, r.persona.id, r.operation),
            format!("Session {}", r.session),
            if status {
                "Check the signed receipt locally? This cannot send another order."
            } else {
                "Sign this one instruction for the local parts desk? It learns the part, payer and terms. The estimate stays private."
            }.into(),
        ]
    }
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
    pub(super) fn instruction(&self) -> Option<(Operation, bool)> {
        match &self.proposal {
            Proposal::Order(o) if !o.status => {
                Some((instruction(o.request.action), o.request.price > 0))
            }
            _ => None,
        }
    }

    pub(super) fn purchase(&self) -> bool {
        matches!(&self.proposal, Proposal::Order(o) if !o.status && o.request.action == Action::Buy)
    }

    pub(super) fn rows(&self, es: bool, region: &str) -> Vec<String> {
        let mut rows = vec![if es {
            self.pin.label_es()
        } else {
            self.pin.label()
        }];
        match &self.proposal {
            Proposal::Load(path, part) => rows.push(if es {
                format!("¿Verificar el catálogo firmado en {path:?} para la pieza {part}? No se enviará ninguna solicitud al proveedor.")
            } else {
                format!("Verify the signed catalog in {path:?} for part {part}? No supplier request.")
            }),
            Proposal::Apply(quote) => rows.extend(quote.rows(es, region)),
            Proposal::Order(o) => rows.extend(order_rows(&o.request, o.network.id, o.status, es, region)),
        }
        if self.purchase() {
            rows.push(
                if es {
                    "B bloquea las compras de esta versión en todos los servicios"
                } else {
                    "B blocks purchases for this release at all desks"
                }
                .into(),
            );
        }
        rows
    }

    fn decision(&self, allowed: bool) {
        let (step, scope) = match &self.proposal {
            Proposal::Load(..) | Proposal::Apply(_) => (Operation::Catalog, Scope::Session),
            Proposal::Order(order) => (
                if order.status {
                    Operation::OrderStatus
                } else {
                    instruction(order.request.action)
                },
                Scope::order(order.request.operation),
            ),
        };
        self.trace
            .permission(step, scope, Rule::Confirmation, allowed);
        if !allowed {
            self.trace.finish(Observed::Refused);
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
            .with_page(self.page.instance)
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
    fn order_space(&self, account: &super::files::Settings) -> Result<Space> {
        self.library.work.as_ref().unwrap().store.scope(
            account.network.issuer,
            account.signer.as_ref().unwrap().id(),
            "desktop/orders-v1",
        )
    }

    fn active_buyer(&self) -> Result<&Pin> {
        let guest = self.page.guest.as_ref().context("missing instance")?;
        ensure!(
            guest.live() && guest.waiting() && self.context == self.page.context,
            "worker lost"
        );
        Ok(&guest.pin)
    }

    pub(super) fn ask_price(&mut self, part: u32) {
        let trace = self.commerce_trace(Operation::Catalog);
        let (Some(path), Ok(pin)) = (&self.import, self.active_buyer()) else {
            trace.finish(Observed::LocalFailure);
            return self.refuse("Unavailable");
        };
        self.review_commerce(Review {
            trace,
            pin: pin.clone(),
            proposal: Proposal::Load(path.clone(), part),
        });
    }

    fn price(&self, part: u32, trace: &Trace) -> Result<Quote> {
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
        Ok(Quote {
            supplier,
            item: pin.item,
            digest: Address::of(&bytes),
            price: UnitPrice {
                part,
                unit: estimate.unit,
                valid_from: estimate.dates.from,
                valid_until: estimate.dates.until,
                revision: pin.revision,
                digest: pin.digest.to_string(),
            },
            historical: estimate.needs_confirmation(at),
        })
    }

    fn offer(&self, requested: OrderRequest, trace: &Trace) -> Result<Order> {
        if matches!(requested, OrderRequest::Purchase) {
            self.purchase_ticket()?.check(None)?;
        }
        let account = self.customer(trace)?;
        let payer = account.signer.as_ref().unwrap().credential();
        let profile = self.profile.directory().context("no profile")?;
        let terms = terms(profile)?;
        let space = self.order_space(account)?;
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
        Ok(Order {
            network: account.network.issuer,
            host,
            terms,
            request,
            journal,
            status,
            path,
        })
    }

    pub(super) fn ask_order(&mut self, request: OrderRequest) {
        let trace = self.commerce_trace(match request {
            OrderRequest::Stock(_) => Operation::Stock,
            OrderRequest::Reserve(_) => Operation::Reserve,
            OrderRequest::Purchase => Operation::Purchase,
            OrderRequest::Cancel => Operation::CancelOrder,
            OrderRequest::Reconcile => Operation::OrderStatus,
        });
        match (self.offer(request, &trace), self.active_buyer()) {
            (Ok(order), Ok(pin)) => self.review_commerce(Review {
                trace,
                pin: pin.clone(),
                proposal: Proposal::Order(Box::new(order)),
            }),
            _ => {
                trace.finish(Observed::LocalFailure);
                self.refuse("Unavailable");
            }
        }
    }

    fn process_order(&self, review: Order, trace: &Trace) -> Result<(Outcome, Observed)> {
        let Order {
            network,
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
        let account = self.customer(trace)?;
        ensure!(
            network == account.network.issuer
                && account.signer.as_ref().unwrap().credential() == request.persona,
            "changed order identity"
        );
        let space = self.order_space(account)?;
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
        let (price, ceiling, through) = (request.price, request.ceiling, request.through);
        let (reply, charged, result) = match outcome {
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
                (reply, receipt.charged, receipt.result)
            }
            orders::Outcome::Failed(result) => {
                if result == ResultCode::Expired && request.hold.is_some() {
                    state.hold = None;
                }
                (
                    Outcome::Content(format!("{result:?}. No charge. Receipt {id}")),
                    0,
                    result,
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
        use trust_network::activity::{DeskReceipt, DeskResult};
        check.checked_desk_receipt(DeskReceipt {
            result: match result {
                ResultCode::Stock => DeskResult::Stock,
                ResultCode::Reserved => DeskResult::Reserved,
                ResultCode::Cancelled => DeskResult::Cancelled,
                ResultCode::Purchased => DeskResult::Purchased,
                ResultCode::Expired => DeskResult::Expired,
                ResultCode::Rejected => DeskResult::Rejected,
            },
            price,
            ceiling,
            charged,
            through,
        });
        check.charge(charged);
        check.finish(Observed::Simulated);
        state.pending = None;
        space.save("current", &state)?;
        Ok((reply, Observed::Recovered))
    }

    pub(super) fn resume_order(&mut self, review: Review) {
        if self.active_buyer().is_ok_and(|pin| *pin == review.pin)
            && let Proposal::Order(order) = &review.proposal
            && self
                .profile
                .directory()
                .and_then(|path| terms(path).ok())
                .as_ref()
                == Some(&order.terms)
            && now().is_ok_and(|at| at <= order.request.through)
        {
            self.review_terms(review);
        } else {
            review.trace.finish(Observed::Conflict);
            self.refuse("Conflict");
        }
    }

    pub(super) fn decide_commerce(&mut self, review: Review, allowed: bool) {
        let allowed = allowed && self.active_buyer().is_ok_and(|pin| *pin == review.pin);
        review.decision(allowed);
        if !allowed {
            return self.refuse("Denied");
        }
        let Review {
            trace,
            pin,
            proposal,
        } = review;
        match proposal {
            Proposal::Load(path, part) => {
                if self.import.as_ref() != Some(&path) {
                    trace.finish(Observed::Conflict);
                    return self.refuse("Conflict");
                }
                match self.price(part, &trace) {
                    Ok(quote) => self.review_commerce(Review {
                        trace,
                        pin,
                        proposal: Proposal::Apply(Box::new(quote)),
                    }),
                    Err(_) => {
                        trace.finish(Observed::LocalFailure);
                        self.refuse("Failed");
                    }
                }
            }
            Proposal::Apply(quote) => {
                if !self.import.as_ref().is_some_and(|path| {
                    crate::release::read_limit(path, 8 << 20)
                        .is_ok_and(|data| now().is_ok_and(|at| quote.current(&data, at)))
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
                self.send(false, Input::Reply(Outcome::Price(quote.price)));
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
            Proposal::Order(order) => match self
                .watch_activity("Order request", |desk| desk.process_order(*order, &trace))
            {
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
    fn localized_quote_retains_exact_unit_provider_and_half_open_window() -> Result<()> {
        let supplier = Credential {
            id: Id::new()?,
            key: [7; 32],
        };
        let quote = Quote {
            supplier,
            item: trust_network::resources::Collection {
                subject: supplier.id,
                collection: Id::new()?,
            }
            .item(Address::of(b"item")),
            digest: Address::of(b"catalog"),
            price: UnitPrice {
                part: 7000,
                unit: u64::MAX,
                valid_from: 86400,
                valid_until: 86401,
                revision: 2,
                digest: Address::of(b"revision").to_string(),
            },
            historical: false,
        };
        let spanish = quote.rows(true, "es-ES").join(" ");
        for term in [
            "Pieza 7000",
            "18.446.744.073.709.551.615 (18446744073709551615)",
            "créditos",
            "02/01/1970 00:00:00 UTC (DD/MM, Unix 86400 s) inclusive",
            "02/01/1970 00:00:01 UTC (DD/MM, Unix 86401 s) exclusive",
            &supplier.id.to_string(),
            &Address::of(&supplier.key).to_string(),
            &quote.price.digest,
        ] {
            assert!(spanish.contains(term), "missing {term}");
        }
        let us = quote.rows(true, "en-US").join(" ");
        assert!(us.contains("Pieza 7000"));
        assert!(us.contains("18,446,744,073,709,551,615"));
        assert!(us.contains("01/02/1970 00:00:00 UTC (MM/DD, Unix 86400 s)"));
        assert!(!quote.current(b"catalog", 86399));
        assert!(quote.current(b"catalog", 86400));
        assert!(!quote.current(b"catalog", 86401));
        assert!(!quote.current(b"other", 86400));
        Ok(())
    }

    #[test]
    fn order_review_formats_the_request_without_changing_signed_fields() -> Result<()> {
        let request = Request {
            operation: Id::new()?,
            session: Id::new()?,
            provider: Credential {
                id: Id::new()?,
                key: [7; 32],
            },
            persona: Credential {
                id: Id::new()?,
                key: [8; 32],
            },
            action: Action::Buy,
            part: 1001,
            price: 1234,
            ceiling: 2345,
            through: u64::MAX,
            hold: Some(Id::new()?),
        };
        let original = serde_json::to_vec(&request)?;
        let network = Id::new()?;
        for (es, region, price, limit) in [
            (
                true,
                "es-ES",
                "precio 1.234 (1234) créditos",
                "límite 2.345 (2345) créditos",
            ),
            (
                false,
                "en-US",
                "price 1,234 (1234)",
                "limit 2,345 (2345) credits",
            ),
        ] {
            let rows = order_rows(&request, network, false, es, region).join(" ");
            for term in [
                price,
                limit,
                "1001",
                "Unix 18446744073709551615 s UTC",
                &request.provider.id.to_string(),
                &Address::of(&request.provider.key).to_string(),
                &request.persona.id.to_string(),
                &network.to_string(),
                &request.hold.unwrap().to_string(),
                &request.operation.to_string(),
                &request.session.to_string(),
            ] {
                assert!(rows.contains(term), "missing {term}");
            }
        }
        assert_eq!(serde_json::to_vec(&request)?, original);
        Ok(())
    }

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
