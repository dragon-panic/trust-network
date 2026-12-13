# tn

Use the [participant client](../../docs/applications/tn.md) with your own private wallet and a trusted network attachment. From the workspace root, run `cargo build --locked -p tn` and `target/debug/tn --help`. The client depends only on the public SDK within the workspace.

Run the [participant scenarios](../../features/applications/tn.feature) from the workspace root.

```sh
cargo test --locked --offline --test spec -- --input features/applications/tn.feature
```
