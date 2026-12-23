# trust-archive

[Market](src/market.rs) holds ciphertext by SHA-256. Customers contract for retention. Admitted readers buy available blocks independently. [Protocol, audit and conformance](../../docs/services/archive.md)

The host supplies the [acquisition policy](../../tools/tn-node/src/distribution.rs) and optional payment services. The market owns retention, admission, verified inventory and per-buyer dispatches. A stock quote never authorizes an upstream order. See [the scenarios](../../features/services/archive_trade.feature) for independent purchases and sales.

In the lab, the local Archive operator assigns a customer's retention limit with `Archive::provision(customer, expected, bytes)`. Start at revision zero for that customer on that host. Each accepted decision returns the next revision, even when confirming the same limit. Save the original arguments for retries. The [capacity journal](src/lib.rs) remembers each decision. Repeating it returns its original revision and [leaves a later limit in force](../../features/services/archive.feature). Changing the bytes under the same revision or skipping a revision fails.

Run `cargo test --locked --offline -p trust-archive` from the workspace root.
