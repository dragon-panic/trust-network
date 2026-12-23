use anyhow::Result;
use archive::market::Market;
use circuit::Ncs;
use directory::{Directory, Registration};
use std::fs;
use trust_network::{
    Address, Id, Signed, Wallet,
    archive::{ArchiveClient, DeliveryQuote, FreeOrders, QUOTE_SECONDS, Reply, Request},
    profiles,
};

#[test]
fn zero_price_retries_recover_the_dispatch_after_restart() -> Result<()> {
    let home = std::env::temp_dir().join(format!("delivery-{}", Id::new()?));
    let authority = Wallet::new()?;
    let directory = Directory::attach(&home, authority.credential());
    let ncs = Ncs::at(&home, authority.credential());
    let buyer = Wallet::new()?;
    let seller = Wallet::new()?;
    for actor in [&buyer, &seller] {
        directory.register(
            &authority,
            actor.sign(Registration {
                network: authority.id(),
                recovery: authority.credential(),
            })?,
            None,
        )?;
    }
    ncs.permit(&authority, Id::new()?, buyer.id(), seller.id(), true)?;
    let bytes = b"TNM1\0\0\0\0";
    let hash = Address::of(bytes);
    let reopen = || Market::at(&home, &seller, 4096);
    reopen().cache(hash, bytes, 1000, 1)?;
    let quotes = home.join("quotes");
    fs::create_dir(&quotes)?;
    let ad = reopen().listing(hash, 1)?;

    for (index, kind) in ["delivery", "advertised", "manifest"]
        .into_iter()
        .enumerate()
    {
        let attempt = |operation: Id, now: u64, lose: bool| -> Result<_> {
            let provider = reopen();
            let mut circuit = ncs.establish(&directory, &buyer, &seller, profiles::ARCHIVE)?;
            let path = quotes.clone();
            let orders = FreeOrders::new(operation, move |order, propose| {
                store::prepared(&path.join(order.to_string()), propose)
            });
            let mut received = None;
            let mut client =
                ArchiveClient::new(buyer.id(), seller.credential(), |pattern, request| {
                    if let Request::Fetch {
                        order, ref quote, ..
                    } = request
                    {
                        let saved: Signed<DeliveryQuote> =
                            store::load(&quotes.join(order.to_string()))?;
                        assert_eq!(&saved, quote);
                    }
                    let frame = circuit.request(pattern, &request)?;
                    let reply = circuit.dispatch(&frame, |caller, r| {
                        let result = provider.handle(caller, r, now)?;
                        if let Reply::Part { dispatch, .. } = &result {
                            received = Some(dispatch.clone());
                        }
                        Ok(result)
                    })?;
                    if lose && received.is_some() {
                        anyhow::bail!("lost dispatch reply");
                    }
                    circuit.response(pattern, &reply)
                })
                .with_clock(move || Ok(now))
                .with_orders(orders);
            let result = match kind {
                "delivery" => client.buy(hash),
                "advertised" => client.buy_stock(&ad),
                "manifest" => client.buy_manifest(hash),
                _ => unreachable!(),
            };
            if lose {
                assert_eq!(result.unwrap_err().to_string(), "lost dispatch reply");
            } else {
                assert_eq!(result?, bytes);
            }
            Ok(received.unwrap())
        };
        let saved = home.join(kind);
        store::save(&saved, &Id::new()?)?;
        let original = attempt(store::load(&saved)?, 10, true)?;
        let operation = store::load(&saved)?;
        let another = attempt(Id::new()?, 11, false)?;
        assert_ne!(original.body.order, another.body.order);
        std::thread::scope(|scope| -> Result<()> {
            let race = scope.spawn(|| attempt(operation, 12, false));
            assert_eq!(attempt(operation, 13, false)?, original);
            assert_eq!(race.join().unwrap()?, original);
            Ok(())
        })?;
        let expired = attempt(operation, 10 + QUOTE_SECONDS, false).unwrap_err();
        assert!(expired.to_string().contains("unapproved delivery terms"));
        assert_eq!(
            reopen().dispatched_bytes()?,
            (2 * (index + 1) * bytes.len()) as u64
        );
    }
    fs::remove_dir_all(home)?;
    Ok(())
}
