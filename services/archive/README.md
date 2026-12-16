# trust-archive

[Market](src/market.rs) holds ciphertext by SHA-256. Customers contract for retention. Admitted readers buy available blocks independently. [Protocol, audit and conformance](../../docs/services/archive.md)

The host supplies the [acquisition policy](../../tools/tn-node/src/distribution.rs) and optional payment services. The market owns retention, admission, verified inventory and per-buyer dispatches. A stock quote never authorizes an upstream order. See [the scenarios](../../features/services/archive_trade.feature) for independent purchases and sales.

Run `cargo test --locked --offline -p trust-archive` from the workspace root.
