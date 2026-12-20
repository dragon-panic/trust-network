//! A local tracker never invokes Directory peering or the item handler.
use anyhow::{Result, ensure};
use crypto::{Address, Id, Signed, Wallet};
use protocol::{
    Pattern,
    directory::{Busy, Reply, Request, TrackerReply, TrackerRequest},
    profiles::TRACKER,
};
use runtime::{Network, endpoint};
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path, sync::Mutex};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    readers: Vec<String>,
    publishers: Vec<String>,
    concurrency: usize,
    retry_seconds: u64,
    #[serde(default)]
    busy_keys: Vec<String>,
    #[serde(default)]
    predecessor: Option<String>,
}

#[derive(Default)]
struct Work {
    active: usize,
    notice: Option<Signed<Busy>>,
}

pub fn run(home: &Path, attachment: &Path, path: &Path) -> Result<()> {
    let policy: Policy = store::load(path)?;
    ensure!(
        (1..=60).contains(&policy.retry_seconds) && policy.concurrency <= 128,
        "invalid tracker capacity"
    );
    let ids = |list: Vec<String>| {
        list.iter()
            .map(|v| v.parse::<Id>())
            .collect::<Result<BTreeSet<_>>>()
    };
    let readers = ids(policy.readers)?;
    let publishers = ids(policy.publishers)?;
    let hot = policy
        .busy_keys
        .iter()
        .map(|v| v.parse::<Address>())
        .collect::<Result<BTreeSet<_>>>()?;
    crate::standalone::run(home, attachment, "tracker", TRACKER, "tracking", |lab| {
        let network = lab.authority()?.issuer.id;
        let predecessor = policy.predecessor.map(|id| id.parse::<Id>()).transpose()?;
        let probe = if let Some(id) = predecessor {
            let authority = lab.authority()?.clone();
            let wallet = lab.wallet("tracker")?;
            ensure!(wallet.id() != id, "tracker cannot probe itself");
            // A zero-capacity channel drops excess demand while a probe runs.
            // Health requests themselves never activate another probe.
            let (tx, rx) = std::sync::mpsc::sync_channel::<()>(0);
            std::thread::spawn(move || {
                let breakers = crate::breaker::Breakers::default();
                let mut next = 0;
                while rx.recv().is_ok() {
                    let Ok(now) = types::now() else {
                        continue;
                    };
                    if now < next {
                        continue;
                    }
                    next = now + policy.retry_seconds;
                    let _ = breakers.attempt(&authority, &wallet, id, None, || {
                        cost::count("tracker", "predecessor_probe", 1);
                        authority.tracker(&wallet, id)?.health()
                    });
                }
            });
            Some(tx)
        } else {
            None
        };
        let directory = records::Directory::at(&lab.providers, network);
        let work = Mutex::new(Work::default());
        Ok(move |lab: &Network, stream: transport::endpoint::Stream| {
            let (input, output) = stream.split();
            endpoint::serve(
                lab,
                cost::Traffic("tracker", input),
                cost::Traffic("tracker", output),
                &[("tracker", TRACKER)],
                |_, owner: &Wallet, caller, req| {
                    let (pattern, key, name) = match &req {
                        TrackerRequest::Health => (Pattern::Query, None, "health"),
                        TrackerRequest::Local(Request::Lookup { key, .. }) => {
                            (Pattern::Query, Some(*key), "lookup")
                        }
                        TrackerRequest::Local(Request::Publish(r)) if r.body.value.is_some() => {
                            (Pattern::Command, Some(r.body.key), "publish")
                        }
                        TrackerRequest::Local(Request::Withdraw(r)) if r.body.value.is_none() => {
                            (Pattern::Command, Some(r.body.key), "withdraw")
                        }
                        _ => anyhow::bail!("wrong tracker operation"),
                    };
                    let actor = caller.for_service(owner.credential(), pattern)?;
                    cost::count("tracker_calls", name, 1);
                    let allowed = match &req {
                        TrackerRequest::Health => {
                            readers.contains(&actor.id) || publishers.contains(&actor.id)
                        }
                        TrackerRequest::Local(Request::Lookup { .. }) => {
                            readers.contains(&actor.id)
                        }
                        _ => publishers.contains(&actor.id),
                    };
                    ensure!(allowed, "tracker admission denied");
                    let now = types::now()?;
                    {
                        let mut state = work.lock().unwrap();
                        let full = state.active >= policy.concurrency;
                        if full || key.is_some_and(|k| hot.contains(&k)) {
                            let scope = if full { None } else { key };
                            if state
                                .notice
                                .as_ref()
                                .is_none_or(|s| s.body.key != scope || s.body.retry <= now)
                            {
                                state.notice = Some(owner.sign(Busy {
                                    network,
                                    key: scope,
                                    issued: now,
                                    retry: now + policy.retry_seconds,
                                })?);
                            }
                            cost::count("tracker", "busy", 1);
                            cost::count(
                                "tracker_retry",
                                "deadline",
                                state.notice.as_ref().unwrap().body.retry,
                            );
                            return Ok(TrackerReply::Busy(state.notice.clone().unwrap()));
                        }
                        state.active += 1;
                        cost::count("peak", "active", state.active as u64);
                    }
                    if key.is_some()
                        && let Some(tx) = &probe
                    {
                        let _ = tx.try_send(());
                    }
                    let result = match req {
                        TrackerRequest::Health => Ok(TrackerReply::Healthy),
                        TrackerRequest::Local(Request::Lookup { key, after }) => directory
                            .lookup(key, after, now)
                            .map(|page| TrackerReply::Local(Reply::Resolved(page))),
                        TrackerRequest::Local(Request::Publish(r) | Request::Withdraw(r)) => {
                            match directory.apply(actor, &r, now) {
                                Ok(reference) => Ok(TrackerReply::Local(Reply::Applied(reference))),
                                Err(e) if e.is::<records::Full>() => Ok(TrackerReply::Full),
                                Err(e) => Err(e),
                            }
                        }
                    };
                    work.lock().unwrap().active -= 1;
                    result
                },
            )
        })
    })
}
