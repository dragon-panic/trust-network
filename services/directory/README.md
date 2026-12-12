# trust-directory

A network's assignments of subjects to identity providers and its recognition of peer records.

Use `Directory::attach` with the network pin. `resolve` rejects contradictory locators. A withdrawal affects the selected peer record for that subject.

Run `cargo check -p trust-directory --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
