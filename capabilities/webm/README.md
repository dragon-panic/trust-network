# trust-webm

Prepare signed archive or indexed WebM editions. Validate the cut list and initialization, open only the authenticated ranges requested by the caller, and checkpoint complete output cuts. An indexed [Source](src/indexed.rs) supplies ciphertext. Its caller controls authorization, cache access, spending and retries. No network, account or device is required to use the local source.

Use `cargo test --locked --offline -p trust-webm` for range and output recovery tests. The [indexed scenarios](../../features/applications/indexed_media.feature) also exercise the service adapters with real AV1 and Opus fixtures.
