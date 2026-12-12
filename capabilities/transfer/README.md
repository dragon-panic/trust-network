# trust-transfer

The shared archive request protocol and metered dispatch and filing handlers.

Construct a `Reader` with a trusted attachment, caller wallet and peer command. `with_service` opens a pinned channel. The [archive client](src/archive_client.rs) manages retention and delivery calls. The [meter handlers](src/meter.rs) record dispatch at the archive and file signed evidence with the clearer.

Run `cargo check -p trust-transfer --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/media.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
