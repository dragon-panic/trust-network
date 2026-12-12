# kerux

Catalog selection, signed video editions, membership publication, playback and operator composition.

Build the player and the lab CLI from the repository root with `cargo build --locked -p kerux -p trust-cli`. Run `target/debug/kerux --help` or `target/debug/kerux operator --help` for the [commands](src/main.rs).

- [Archive playback](../../docs/applications/kerux-streaming.md) uses a bounded edition, a pass and a metered archive. [Recovery](../../docs/applications/kerux-hardening.md) distinguishes flushed output from paid delivery.
- [Indexed playback](../../docs/applications/kerux-indexed.md) reads from a local cache or buys blocks from households. Keep the viewer’s session directory to resume.
- [Independent operators](../../docs/applications/kerux-operators.md) run their own homes and choose which credentials and grants they accept.

Run `cargo check -p kerux --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
