//! Explicit operator purchase against an accepted, exact IDS edition. Save
//! each authorization before dispatch. Recovery reuses the same operation.
use anyhow::{Result, ensure};
use crypto::{Credential, Id};
use market::{
    Cache, graph as g,
    paid::{Account, Accounts},
};
use protocol::resources::Exact;
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    pin: Exact,
    operation: Id,
    seller: Credential,
    pins: Accounts,
    ceiling: u64,
    deadline: u64,
    through: u64,
}

struct Objects<'a>(&'a Path);
impl Objects<'_> {
    fn read(&self, h: crypto::Address) -> Result<Vec<u8>> {
        let mut bytes = vec![];
        fs::File::open(self.0.join(h.to_string()))?
            .take(market::BLOCK_LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= market::BLOCK_LIMIT && crypto::Address::of(&bytes) == h,
            "wrong seed object {h}"
        );
        Ok(bytes)
    }
}
impl Cache for Objects<'_> {
    fn get(&self, h: crypto::Address) -> Result<Option<Vec<u8>>> {
        Ok(Some(self.read(h)?))
    }
    fn put(&self, _: crypto::Address, _: &[u8]) -> Result<()> {
        anyhow::bail!("seed source is read only")
    }
}

pub fn run(home: &Path, order: &Path, objects: &Path) -> Result<()> {
    crate::setup::private(home, true)?;
    ensure!(
        !home.join("retired").try_exists()?
            && !home.with_file_name("recovery-stage").try_exists()?,
        "retired or staged operator"
    );
    let policy: Policy = store::load(order)?;
    let lab = service_host::Network::open(&home.join("ids"))?;
    let network = lab.authority()?;
    let ids = lab.wallet("ids")?;
    let root = identity::collections::Collections::new(&lab.providers, &ids, network.issuer)
        .accepted_manifest(&policy.pin)?;
    let dir = home.join("seed-orders").join(policy.operation.to_string());
    fs::create_dir_all(&dir)?;
    let lock = fs::File::open(&dir)?;
    lock.try_lock()?;
    store::save(&dir.join("policy"), &policy)?;
    let account = Account {
        network,
        payer: &ids,
        pins: policy.pins,
        purpose: crypto::Address::of(&serde_json::to_vec(&("ids/seed/1", policy.operation))?),
    };
    let request = g::Request {
        operation: policy.operation,
        buyer: ids.credential(),
        root,
        selection: g::Selection::Seed {
            through: policy.through,
        },
        ceiling: policy.ceiling,
        deadline: policy.deadline,
    };
    let source = Objects(objects);
    let mut seller = market::open(network, &ids, policy.seller)?;
    let claim_path = dir.join("verified");
    let claim: g::Claim = if claim_path.try_exists()? {
        store::load(&claim_path)?
    } else {
        let reservation = dir.join("reservation");
        let funded = if reservation.try_exists()? {
            store::load(&reservation)?
        } else {
            request.live(types::now()?)?;
            let approval_path = dir.join("approval");
            let approval = if approval_path.try_exists()? {
                store::load(&approval_path)?
            } else {
                let graph = request.verify(|h| source.read(h))?;
                let blocks = graph
                    .blocks
                    .into_iter()
                    .map(|(hash, bytes)| market::Block { hash, bytes })
                    .collect::<Vec<_>>();
                let stage = Id::for_obligation(account.purpose);
                seller.retain(stage, &blocks, policy.deadline, |h| source.read(h))?;
                let quote = seller.graph_quote(&request)?;
                ensure!(
                    graph.inventory == quote.body.inventory,
                    "different seed inventory"
                );
                let approval = account.approve_graph(policy.seller, &request, quote)?;
                store::save(&approval_path, &approval)?;
                approval
            };
            let funded = account.reserve_graph(approval, policy.ceiling)?;
            store::save(&reservation, &funded)?;
            funded
        };
        let accepted = seller.graph_accept(account.pins, &funded)?;
        store::save(&dir.join("accepted"), &accepted)?;
        let claim = seller.verify_graph(account.pins, &ids, &funded, &accepted, &source)?;
        store::save(&claim_path, &claim)?;
        claim
    };
    let quote = claim
        .funded
        .check(account.pins, ids.credential(), policy.seller)?;
    ensure!(request == quote.request, "different seed order");
    let posted = seller.settle_graph(policy.pins, &claim)?;
    store::save(&dir.join("posted"), &posted)?;
    println!(
        "{}",
        serde_json::json!({"pin":policy.pin,"root":root,"seller":policy.seller,
        "through":policy.through,"inventory":quote.inventory,"credits":posted.posting.body.paid,
        "posting":posted.posting.reference()?})
    );
    Ok(())
}
