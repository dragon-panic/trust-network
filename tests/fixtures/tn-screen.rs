//! Trusted local test operator adapter. Its input directory and role pins
//! come from the operator. No program, route or name comes from a guest.
use anyhow::{Context, Result, bail, ensure};
use crypto::{Address, Signed};
use delivery::{self as media, Selection, indexed, membership, meter};
use serde::{Deserialize, Serialize};
use serde_json::json;
use service_host::Network;
use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};
use store::{load, save};
use transfer::Reader;
use trust_tests::media::catalog;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    network: PathBuf,
    viewer: String,
    publisher: String,
    delivery: Delivery,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Delivery {
    Archive {
        catalog: String,
        archive: String,
        bytes: u64,
        rate: u32,
    },
    Households {
        cap: u64,
        max_credits: u64,
        replace_order: Option<Address>,
    },
}

struct Service {
    dir: PathBuf,
    lab: Network,
    config: Config,
    pin: Address,
    suppliers: Option<Vec<Signed<swarm::Provider>>>,
    offer: Option<Signed<membership::Offer>>,
    review: Vec<String>,
}

fn reply(value: impl Serialize) -> Result<()> {
    serde_json::to_writer(io::stdout().lock(), &value)?;
    Ok(())
}

impl Service {
    fn open(dir: &Path) -> Result<Self> {
        let raw = fs::read(dir.join("service.json"))?;
        let config: Config = serde_json::from_slice(&raw)?;
        let lab = Network::open(&config.network)?;
        let role = |name: &str| lab.attachment.role(name);
        let viewer = role(&config.viewer)?;
        let publisher = role(&config.publisher)?;
        let mut review = vec![
            format!("Local test network {}", role("network")?.id),
            format!("Viewer {} {}", config.viewer, viewer.id),
            format!("Publisher {} {}", config.publisher, publisher.id),
            format!("Key service {}", role("collection")?.id),
            format!("Clearer {}", role("clearer")?.id),
        ];
        let mut suppliers = None;
        let mut offer = None;
        match &config.delivery {
            Delivery::Archive {
                catalog,
                archive,
                bytes,
                rate,
            } => {
                ensure!(
                    catalog::ROLES.contains(&catalog.as_str())
                        && matches!(archive.as_str(), "archive" | "archive-b")
                        && *bytes > 0
                );
                let maximum = bytes.checked_mul(u64::from(*rate)).context("ceiling")?;
                review.extend([
                    format!("Catalog {catalog} {}", role(catalog)?.id),
                    format!("Supplier {archive} {}", role(archive)?.id),
                    format!("{bytes} bytes at {rate} picodollars/byte"),
                    format!("Allowance ceiling {maximum} picodollars"),
                ]);
            }
            Delivery::Households {
                cap,
                max_credits,
                replace_order,
            } => {
                let terms: Signed<membership::Offer> = load(&dir.join("offer"))?;
                terms.verify(publisher)?;
                let o = &terms.body;
                ensure!(
                    o.credits <= *max_credits
                        && o.key_service == role("collection")?
                        && o.clearer == role("clearer")?
                        && o.custodian == role("payment")?
                );
                review.extend([
                    format!("Payment service {}", o.custodian.id),
                    format!("Membership {} credits through {}", o.credits, o.through),
                    format!("Edition delivery cap {cap} credits"),
                ]);
                if let Some(order) = replace_order {
                    review.push(format!(
                        "Pay again for uncertain order {order}. Earlier fee remains allocated."
                    ));
                }
                let peers = swarm::suppliers(&dir.join("suppliers"))?;
                for p in &peers {
                    review.push(format!(
                        "Supplier {} pays {} at {} credits/KiB",
                        p.issuer.id, p.body.payout.id, p.body.credits_per_kib
                    ));
                }
                suppliers = Some(peers);
                offer = Some(terms);
            }
        }
        let pin = Address::of(&serde_json::to_vec(&(
            Address::of(&raw),
            &lab.attachment,
            &suppliers,
            &offer,
        ))?);
        Ok(Self {
            dir: dir.to_owned(),
            lab,
            config,
            pin,
            suppliers,
            offer,
            review,
        })
    }

    fn folder(&self, id: Address) -> Result<PathBuf> {
        let viewer = self.lab.attachment.role(&self.config.viewer)?;
        Ok(self.dir.join(viewer.id.to_string()).join(id.to_string()))
    }

    fn list(&self) -> Result<()> {
        let mut items = vec![];
        match &self.config.delivery {
            Delivery::Archive { catalog: name, .. } => {
                let viewer = self.lab.wallet(&self.config.viewer)?;
                let peer = [
                    format!("/proc/{}/exe", std::process::id()).into(),
                    self.dir.clone().into_os_string(),
                    "catalog".into(),
                    self.pin.to_string().into(),
                ];
                let reader = Reader {
                    attachment: &self.lab.attachment,
                    wallet: &viewer,
                    peer: &peer,
                };
                for row in catalog::browse(&reader, name, None)?.into_iter().take(9) {
                    let Ok(edition) =
                        catalog::get(&reader, name, &self.config.publisher, row.reference)
                    else {
                        continue;
                    };
                    let body = &edition.body;
                    let Ok(item) = item(
                        &body.title,
                        row.reference,
                        body.segments.iter().map(|s| s.duration_us),
                    ) else {
                        continue;
                    };
                    let folder = self.folder(row.reference)?;
                    fs::create_dir_all(&folder)?;
                    save(&folder.join("edition"), &edition)?;
                    items.push(item);
                }
            }
            Delivery::Households { .. } => {
                let offer = self.offer.as_ref().context("offer")?;
                let edition: Signed<indexed::Edition> = load(&self.dir.join("edition"))?;
                edition.verify(offer.issuer)?;
                edition.body.validate()?;
                let film = &edition.body;
                let id = edition.reference()?;
                ensure!(
                    id == offer.body.edition
                        && film.root == offer.body.root
                        && film.logical_bytes == offer.body.logical_bytes
                        && film.logical_bytes <= 64 << 20
                );
                let folder = self.folder(id)?;
                fs::create_dir_all(&folder)?;
                save(&folder.join("edition"), &edition)?;
                items.push(item(
                    &film.title,
                    id,
                    film.segments.iter().map(|s| s.duration_us),
                )?);
            }
        }
        reply(items)
    }

    fn action(&self, action: &str, id: Address, play: Option<(Address, u32)>) -> Result<()> {
        let folder = self.folder(id)?;
        let session = folder.join("receipts");
        let viewer = self.lab.wallet(&self.config.viewer)?;
        // Status probes run under timeout. /proc/self/exe there would be
        // timeout itself. Keep the running adapter image as the endpoint.
        let program: OsString = format!("/proc/{}/exe", std::process::id()).into();
        let peer: Vec<OsString> = vec![
            program.clone(),
            self.dir.clone().into_os_string(),
            "serve".into(),
            self.pin.to_string().into(),
        ];
        let reader = Reader {
            attachment: &self.lab.attachment,
            wallet: &viewer,
            peer: &peer,
        };
        let message = match &self.config.delivery {
            Delivery::Archive {
                archive,
                bytes,
                rate,
                ..
            } => {
                let path = folder.join(format!("{archive}.pass"));
                let edition: Signed<media::Edition> = load(&folder.join("edition"))?;
                ensure!(edition.reference()? == id);
                edition.verify(self.lab.attachment.role(&self.config.publisher)?)?;
                let film = &edition.body;
                film.validate()?;
                if action == "admit" {
                    media::admit_offer(
                        &self.lab,
                        &self.config.publisher,
                        &edition,
                        &self.config.viewer,
                        media::DeliveryOffer {
                            archive,
                            limit: *bytes,
                            rate: *rate,
                        },
                        &path,
                    )?;
                    fs::create_dir_all(&session)?;
                    return reply("Membership issued");
                }
                if action == "quote" && !path.try_exists()? {
                    return reply(format!(
                        "Proposed {bytes} bytes at {rate} picodollars/byte. Request admission for signed terms."
                    ));
                }
                let pass: meter::Pass = load(&path)?;
                let q = meter::quote(&self.lab.attachment, &pass)?;
                ensure!(
                    pass.access.body.release == film.root
                        && pass.access.issuer == edition.issuer
                        && pass.terms.body.viewer == viewer.credential()
                        && pass.terms.body.providers == [self.lab.attachment.role(archive)?]
                        && q.byte_limit == *bytes
                        && q.picodollars_per_byte == *rate
                );
                match action {
                    "quote" => format!(
                        "{} bytes at {} picodollars/byte, maximum {} picodollars through {}",
                        q.byte_limit, q.picodollars_per_byte, q.maximum_picodollars, q.through
                    ),
                    "status" => {
                        let s = meter::status(&reader, &pass, &session)?;
                        format!(
                            "Dispatched {} bytes, acknowledged {}, remaining {}, accrued {} picodollars",
                            s.archive.body.dispatched_bytes,
                            s.locally_acknowledged_bytes,
                            s.archive.body.spendable_bytes,
                            s.clearing.body.accrued_picodollars
                        )
                    }
                    "reconcile" => {
                        let s = meter::reconcile(&reader, &pass, &session)?;
                        format!(
                            "Matched {} bytes, accrued {} picodollars",
                            s.body.matched_bytes, s.body.accrued_picodollars
                        )
                    }
                    "prepare" | "play" => {
                        let Some(start) = authorize(
                            play,
                            pass.terms.reference()?,
                            q.through,
                            film.segments[0].duration_us,
                        )?
                        else {
                            return Ok(());
                        };
                        media::play_selection(
                            &reader,
                            &edition,
                            &pass,
                            &session,
                            Selection {
                                start,
                                max_picodollars: Some(q.maximum_picodollars),
                                ..Default::default()
                            },
                            io::stdout().lock(),
                        )?;
                        return Ok(());
                    }
                    _ => bail!("action"),
                }
            }
            Delivery::Households {
                cap,
                max_credits,
                replace_order,
            } => {
                let approved = Some(swarm::service::Approved {
                    program: &program,
                    offers: self.suppliers.as_deref().context("suppliers")?,
                });
                let path = folder.join("member.pass");
                let offer = self.offer.as_ref().context("offer")?;
                ensure!(offer.body.edition == id);
                if action == "admit" && !path.try_exists()? {
                    let result = membership::buy(&self.lab, &viewer, offer.clone(), *max_credits)?;
                    save(&path, &result)?;
                }
                if action == "quote" {
                    return reply(format!(
                        "Membership {} credits through {}, delivery cap {} credits",
                        offer.body.credits, offer.body.through, cap
                    ));
                }
                let pass: membership::Pass = load(&path)?;
                pass.verify(&self.lab, viewer.id())?;
                ensure!(pass.purchase.offer.reference()? == offer.reference()?);
                match action {
                    "admit" => format!("Membership confirmed for {} credits", offer.body.credits),
                    "reconcile" | "status" => {
                        if action == "reconcile" {
                            swarm::download::reconcile_with(
                                &self.lab, &viewer, &session, &peer, approved,
                            )?;
                        }
                        let status = swarm::download::status(&session)?;
                        ensure!(status.purpose == Some(id) && status.viewer == viewer.id());
                        format!(
                            "Verified {} bytes, {} orders, allocated {}, posted {} of {} credits",
                            status.verified_bytes,
                            status.transfers.len(),
                            status.allocated,
                            status.posted,
                            status.cap
                        )
                    }
                    "prepare" | "play" => {
                        let edition: Signed<indexed::Edition> = load(&folder.join("edition"))?;
                        ensure!(edition.reference()? == id);
                        edition.body.validate()?;
                        let Some(start) = authorize(
                            play,
                            pass.activation.reference()?,
                            offer.body.through,
                            edition.body.segments[0].duration_us,
                        )?
                        else {
                            return Ok(());
                        };
                        indexed::Paid {
                            lab: &self.lab,
                            viewer: &viewer,
                            pass: &pass,
                            edition: &edition,
                            suppliers: &self.dir.join("suppliers"),
                            session: &session,
                            cap: *cap,
                            replace_order: *replace_order,
                            clearing_peer: peer,
                            approved,
                        }
                        .play(
                            &indexed::Selection {
                                start,
                                ..Default::default()
                            },
                            io::stdout().lock(),
                        )?;
                        return Ok(());
                    }
                    _ => bail!("action"),
                }
            }
        };
        reply(message)
    }
}

fn item(
    label: &str,
    id: Address,
    mut cuts: impl Iterator<Item = u64>,
) -> Result<serde_json::Value> {
    let first = cuts.next().context("empty")?;
    ensure!(first > 0 && first.is_multiple_of(1_000_000));
    let segment = first / 1_000_000;
    let mut seconds = segment;
    for cut in cuts {
        ensure!(cut == first);
        seconds = seconds.checked_add(segment).context("duration")?;
    }
    ensure!(
        seconds <= 40 && (1..=140).contains(&label.len()) && !label.chars().any(char::is_control)
    );
    Ok(json!({"label":label,"revision":id.to_string(),"seconds":seconds,"segment":segment}))
}

fn authorize(
    play: Option<(Address, u32)>,
    revision: Address,
    through: u64,
    cut: u64,
) -> Result<Option<usize>> {
    ensure!(through >= types::now()?);
    let Some((expected, start)) = play else {
        reply(json!({"pass":revision.to_string(),"through":through}))?;
        return Ok(None);
    };
    ensure!(expected == revision && cut > 0 && cut.is_multiple_of(1_000_000) && start < 40);
    let us = u64::from(start) * 1_000_000;
    ensure!(us.is_multiple_of(cut));
    Ok(Some((us / cut) as usize))
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let dir = args.next().context("private directory")?;
    if dir == "swarm" {
        ensure!(args.next().is_some_and(|s| s == "serve"));
        let network = args.next().context("network")?;
        let host = args.next().context("household")?;
        ensure!(args.next().is_none());
        return swarm::service::serve(
            &Network::open(Path::new(&network))?,
            Path::new(&host),
            io::stdin().lock(),
            io::stdout().lock(),
        );
    }
    let service = Service::open(Path::new(&dir))?;
    let args = args
        .map(|s| {
            s.into_string()
                .map_err(|_| anyhow::anyhow!("invalid argument"))
        })
        .collect::<Result<Vec<_>>>()?;
    if args == ["inspect"] {
        return reply(
            json!({"pin":service.pin.to_string(),"review":service.review,"paid_membership":service.offer.is_some()}),
        );
    }
    if let [action, slot, revision, start] = args.as_slice()
        && action == "play"
        && slot == "0"
    {
        let parts: Vec<_> = revision.split('.').collect();
        ensure!(parts.len() == 3 && parts[0] == service.pin.to_string());
        return service.action(
            action,
            parts[1].parse()?,
            Some((parts[2].parse()?, start.parse()?)),
        );
    }
    ensure!(args.get(1) == Some(&service.pin.to_string()));
    match args.as_slice() {
        [action, _] if action == "serve" => service_host::endpoint::serve(
            &service.lab,
            io::stdin().lock(),
            io::stdout().lock(),
            &[
                ("collection", "keydesk/1"),
                ("archive", "metering/1"),
                ("archive-b", "metering/1"),
                ("clearer", "clearing/1"),
            ],
            |role, w, c, r| meter::handle(&service.lab, role, w, c, r, false),
        ),
        [action, _] if action == "catalog" => {
            let Delivery::Archive { catalog, .. } = &service.config.delivery else {
                bail!("catalog")
            };
            catalog::serve(
                &service.lab,
                catalog,
                io::stdin().lock(),
                io::stdout().lock(),
            )
        }
        [action, _] if action == "list" => service.list(),
        [action, _, id] if action != "play" => service.action(action, id.parse()?, None),
        _ => bail!("unexpected operation"),
    }
}
