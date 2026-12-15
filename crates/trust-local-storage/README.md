# Host storage

A trusted adapter opens an installation and chooses its persona, network and application scope. Each scope has encrypted private files and temporary references. The picker reads a single reviewed selection. The installation also keeps a separate cache of verified service blocks with independent offline pins.

The host must authorize a service read before consulting the cache. Neither the installation key nor this API belongs in a guest. See [sandbox storage](../../docs/decisions/0034-sandbox-storage.md).

Run `cargo test --locked --offline -p trust-local-storage` for selection, isolation, recovery and eviction checks.
