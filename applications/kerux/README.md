# kerux

Catalog selection, signed [AV1 and Opus WebM editions](../../docs/applications/kerux-streaming.md#webm-cut-format), membership publication, playback and operator composition.

Build the player and the lab CLI from the repository root with `cargo build --locked -p kerux -p trust-cli`. Run `target/debug/kerux --help` or `target/debug/kerux operator --help` for the [commands](src/main.rs).

- [Archive playback](../../docs/applications/kerux-streaming.md) uses a bounded edition, a pass and a metered archive. [Recovery](../../docs/applications/kerux-hardening.md) distinguishes flushed output from paid delivery.
- [Indexed playback](../../docs/applications/kerux-indexed.md) reads from a local cache or buys blocks from households. Keep the viewer’s session directory to resume.
- [Network screening](../../docs/applications/kerux-indexed.md#use-an-authorized-network-source) uses a verified membership, an operator-supplied Archive circuit and the same output checkpoints as local playback.
- [Offline screening](../../docs/applications/tn-app.md#play-cached-kerux-films-offline) uses the [cache-only source](examples/tn-source.rs) with a signed developer app and a restricted decoder.
- [Independent operators](../../docs/applications/kerux-operators.md) run their own homes and choose which credentials and grants they accept.

Use [`kerux revoke-delegation`](../../docs/applications/kerux-operators.md#withdraw-a-paid-delegation) to withdraw authority to confirm a paid member after rotation. Keep the outbox until each operator has acknowledged the withdrawal.

## Save a film for later

After [publishing a film](../../README.md#stream-a-kerux-film), use the same lab and edition file to save a note and reopen it in another process.

```sh
key=$("$k" watchlist "$v" save "$work/edition" --note 'Friday')
"$k" watchlist "$v" open "$key"
```

The key identifies the signed edition. A [conditional edit or removal](../../docs/services/identity.md#save-and-reopen-a-film) affects only the watchlist. Playback still requires its own pass.

Run `cargo check -p kerux --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
