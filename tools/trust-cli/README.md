# trust-cli

The `trust-share` executable for provisioning a lab, sharing files and operating storage participants.

Run `cargo run --locked -p trust-cli -- --help` from the repository root. `init` provisions a [lab](../trust-lab), `calc` calls the [calculator](../../services/calculator) and `share` runs the [file application](../../tools/trust-share). Use `actions`, `prepare-audit` and `sample` to [audit a selected inventory](../../tools/trust-share/README.md#audit-without-the-private-ticket). The [CAS](src/cas_cli.rs) and [swarm](src/swarm_cli.rs) commands support [indexed storage and paid delivery](../../docs/architecture/cas-swarm-walkthrough.md).

Run `cargo check -p trust-cli --all-targets` from the workspace root.

[Source](src/main.rs) · [Scenarios](../../features/applications/file_sharing.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
