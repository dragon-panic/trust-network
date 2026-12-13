# tn-agent

The foreground Linux signing agent holds participant keys for [tn and independent clients](../../docs/applications/signing-agent.md). Build from the root with `cargo build --locked -p tn -p tn-agent`. Test the [participant scenarios](../../features/applications/tn.feature) with `cargo test --locked --offline --test spec -- --input features/applications/tn.feature`.
