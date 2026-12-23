//! Advance both the seller clock and custodian clock without changing the host.
use anyhow::Result;
use archive::market::Sale;
use circuit::{Ncs, Pattern};
use directory::{Directory, Registration};
use payment::Payment;
use std::{collections::BTreeMap, fs};
use trust_network::{
    Address, Id, Wallet,
    archive::{
        ArchiveClient, Cache, graph as g,
        paid::{Accounts, Limit, Settlement},
    },
    cas::{Mode, merkle},
    data::Edition,
    profiles,
    resources::{Collection, Content, Payload, Record},
};

struct Originals(BTreeMap<Address, Vec<u8>>);
impl Cache for Originals {
    fn get(&self, h: Address) -> Result<Option<Vec<u8>>> {
        Ok(self.0.get(&h).cloned())
    }
    fn put(&self, _: Address, _: &[u8]) -> Result<()> {
        unreachable!()
    }
}

#[test]
fn a_new_reader_after_seven_years_needs_a_live_verified_seed() -> Result<()> {
    const YEAR: u64 = 365 * 86400;
    let home = std::env::temp_dir().join(format!("seed-{}", Id::new()?));
    let authority = Wallet::new()?;
    let directory = Directory::attach(&home, authority.credential());
    let ncs = Ncs::at(&home, authority.credential());
    let publisher = Wallet::new()?;
    let ids = Wallet::new()?;
    let bank = Wallet::new()?;
    let clearer = Wallet::new()?;
    let seed = Wallet::new()?;
    let replacement = Wallet::new()?;
    let reader = Wallet::new()?;
    for actor in [&ids, &bank, &clearer, &seed, &replacement, &reader] {
        directory.register(
            &authority,
            actor.sign(Registration {
                network: authority.id(),
                recovery: authority.credential(),
            })?,
            None,
        )?;
    }
    for (actor, target) in [
        (&ids, &bank),
        (&clearer, &bank),
        (&ids, &seed),
        (&ids, &replacement),
        (&reader, &replacement),
    ] {
        ncs.permit(
            &authority,
            trust_network::Id::new()?,
            actor.id(),
            target.id(),
            true,
        )?;
    }
    let ledger = Payment::at(&home, &bank);
    ledger.admit(clearer.credential())?;
    ledger.issue_opening(ids.id(), 16)?;
    let pins = Accounts {
        custodian: bank.credential(),
        clearer: clearer.credential(),
    };
    let bytes = (0..251u8).cycle().take(9051).collect::<Vec<_>>();
    let mut original = Originals(BTreeMap::new());
    let (share, _) = merkle::pack(&bytes[..], bytes.len() as u64, Mode::Small, |h, b| {
        original.0.insert(h, b.to_vec());
        Ok(())
    })?;
    let root = share.root;
    let item = Collection::named(publisher.id(), "recordings").item(Address::of(b"kept"));
    let signed = publisher.sign(Record {
        item,
        schema: "recording/data/1".into(),
        revision: 1,
        content: Content::MerkleV1 {
            payload: Payload::of(&bytes),
            root,
            previous: None,
        },
    })?;
    let pin = Record::verify(&signed, publisher.credential(), item, "recording/data/1")?;
    let mut credit = ncs.establish(&directory, &ids, &bank, "payment/1")?;
    let limit = Limit {
        payer: ids.id(),
        purpose: pin.digest,
        cap: 16,
    };
    credit.call(Pattern::Command, &limit, |caller, l| {
        ledger.authorize_limit(caller, l)
    })?;
    let open = |seller| archive::Market::at(&home, seller, 1 << 20);
    let mut costs = vec![];
    let mut through = 0;
    for year in 0..8 {
        let now = 100 + YEAR * year;
        let seller = if year < 4 { &seed } else { &replacement };
        let post = |claim: &g::Claim| -> Result<Settlement> {
            let instruction = clearer.sign(claim.instruction(pins)?)?;
            let posting = ncs
                .establish(&directory, &clearer, &bank, "payment/1")?
                .call(Pattern::Command, &instruction, |caller, i| {
                    ledger.post(caller, i, now)
                })?;
            Ok(Settlement {
                instruction,
                posting,
            })
        };
        let market = open(seller).with_sale(Sale {
            price: 0,
            pins,
            file: &|_| unreachable!(),
            seed_price: 2,
            max_term: YEAR + 60,
            graph_file: &post,
        });
        let mut circuit = ncs.establish(&directory, &ids, seller, profiles::ARCHIVE)?;
        let mut client = ArchiveClient::new(ids.id(), seller.credential(), |pattern, req| {
            circuit.call(pattern, &req, |caller, r| market.handle(caller, r, now))
        })
        .with_clock(move || Ok(now));
        through = now + YEAR + 60;
        let wanted = g::Request {
            operation: Id::new()?,
            buyer: ids.credential(),
            root,
            selection: g::Selection::Seed { through },
            ceiling: 2,
            deadline: now + 180,
        };
        if year == 0 || year == 4 {
            assert!(client.graph_quote(&wanted).is_err());
            client.deposit(Id::new()?, &original.0, now + 300)?;
        }
        if year == 2 {
            let h = merkle::Node::root(root, &original.0[&root])?.children()[0].hash;
            let path = home
                .join(seller.id().to_string())
                .join("market/blocks")
                .join(h.to_string());
            fs::remove_file(path)?;
            assert!(client.graph_quote(&wanted).is_err());
            assert!(market.memberships(&[root], now)?.roots[&root].complete[0] != 7);
            client.deposit(
                Id::new()?,
                &BTreeMap::from([(h, original.0[&h].clone())]),
                now + 300,
            )?;
        }
        let quote = client.graph_quote(&wanted)?;
        assert_eq!(quote.body.inventory.bytes, 12404);
        let approval = ids.sign(g::Approval(quote))?;
        let terms = g::terms(pins, &approval)?;
        let funds = credit.call(Pattern::Command, &terms, |caller, f| {
            ledger.reserve_under_limit(caller, pin.digest, f, now)
        })?;
        let funded = g::Funded { approval, funds };
        let receipt = client.graph_accept(pins, &funded)?;
        let claim = client.verify_graph(pins, &ids, &funded, &receipt, &original)?;
        let posting = client.settle_graph(pins, &claim)?;
        costs.push(posting.posting.body.paid);
        for &hash in original.0.keys() {
            market.evict(hash, now + 301)?;
        }
        market.reclaim(now + 301)?;
        assert_eq!(
            market.memberships(&[root], now + 301)?.roots[&root].complete[0],
            7
        );
        if year == 4 {
            ncs.permit(
                &authority,
                trust_network::Id::new()?,
                ids.id(),
                seed.id(),
                false,
            )?;
            open(&seed).reclaim(now + 301)?;
            assert!(
                open(&seed)
                    .memberships(&[root], now + 301)?
                    .roots
                    .is_empty()
            );
        }
    }
    assert_eq!(costs, [2; 8]);
    assert_eq!(ledger.balance(ids.id())?.available, 0);
    for seller in [&seed, &replacement] {
        assert_eq!(ledger.balance(seller.id())?.available, 8);
    }
    drop(original);
    for now in [100 + 7 * YEAR + 301, through] {
        let market = open(&replacement);
        market.reclaim(now)?;
        let mut circuit = ncs.establish(&directory, &reader, &replacement, profiles::ARCHIVE)?;
        let mut client =
            ArchiveClient::new(reader.id(), replacement.credential(), |pattern, req| {
                circuit.call(pattern, &req, |caller, r| market.handle(caller, r, now))
            })
            .with_clock(move || Ok(now));
        let mut cold = Edition::open(
            &pin,
            &signed,
            publisher.credential(),
            &serde_json::to_vec(&share)?,
        )?;
        let mut recovered = vec![];
        let result = cold.copy(|h| client.buy(h), &mut recovered);
        if now == through {
            assert!(result.is_err() && !cold.verified() && recovered.is_empty());
            assert!(client.have(root)?.is_none());
        } else {
            result?;
            assert!(cold.verified());
            assert_eq!(recovered, bytes);
        }
    }
    fs::remove_dir_all(home)?;
    Ok(())
}
