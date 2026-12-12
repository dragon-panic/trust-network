# trust-directory

A network's assignments of subjects to identity providers and its recognition of peer records.

Attach with `Directory::attach` and the network credential. `assign` selects a local identity data service (IDS) for a subject. `recognize` accepts a specific peer binding. Conflicting locators stop resolution for that subject. The selected [IDS](../identity) supplies the credential.

Run `cargo check -p trust-directory --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
