# trust-app-runtime

The Application Runtime owns the restricted worker connection, per-instance references and [validated turns](../../docs/architecture/host-interface.md#one-turn). It has no participant, provider, terminal, engine or codec dependency. The [Application Host](../../runtime/tn-app/) chooses an admitted release, supplies supported features and brokers proposals. Only the host knows how to authorize a read or submit a write.

The [resource pool](src/resources/mod.rs) schedules scoped host allocations against a caller-supplied clock. The host serializes admission, measures consumption and confirms release. See the [two-application replay](../../docs/experiments/desktop-allocation.md) and [desktop controls](../../docs/applications/tn-app.md#give-an-application-more-room).

Run `cargo test --locked --offline -p trust-app-runtime` from the workspace root.
