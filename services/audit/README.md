# trust-audit

An auditor's sampled observations about a signed ciphertext inventory.

Use `sample_inventory` with an independently selected archive pin. Preserve the signed report alongside the original inventory so a reviewer can check exactly what was sampled.

Run `cargo check -p trust-audit --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Workspace guide](../../docs/architecture/workspace.md)
