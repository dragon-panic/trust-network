# trust-app-runtime

The Application Runtime owns the restricted worker connection, per-instance references and [validated turns](../../docs/architecture/host-interface.md#one-turn). It has no participant, provider, terminal, engine or codec dependency. The [Application Host](../../applications/tn-app/) chooses an admitted release, supplies supported features and brokers proposals. Only the host knows how to authorize a read or submit a write.

Run `cargo test --locked --offline -p trust-app-runtime` from the workspace root.
