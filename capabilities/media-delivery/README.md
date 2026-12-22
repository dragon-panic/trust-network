# trust-media-delivery

Deliver [WebM editions](../webm) under an existing membership or purchase. The Archive path meters acknowledged bytes. The [indexed path](src/indexed.rs) buys missing blocks against a spending limit. Its [network adapter](src/indexed/network.rs) accepts only zero-price stock and keeps each request for retry. Checkpointed output is independent of the order journal.

The operator supplies the service attachment and approved spending policy. Keep them away from the viewer and decoder. The [recovery report](src/meter/recovery.rs) distinguishes local evidence from Archive and clearing observations. The [paid scenarios](../../features/applications/paid_media.feature) exercise failures and replays. Run `cargo test --locked --offline -p trust-media-delivery --lib` for the custody test.
