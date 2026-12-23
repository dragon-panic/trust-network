# tn-agent

The foreground Linux signing agent holds participant keys for [tn and independent clients](../../docs/applications/signing-agent.md). Build from the root with `cargo build --locked -p tn -p tn-agent`. Test the [participant scenarios](../../features/applications/tn.feature) with `cargo test --locked --offline --test spec -- --input features/applications/tn.feature`.

The sibling `tn` is the default trusted manager. Follow the [policy example](../../docs/applications/signing-agent.md#specify-applications-and-targets) to enable other programs. A native client requests a persona through the SDK and receives a connection-bound signer. Only the trusted console offers the choice. The encrypted vault holds remembered access alongside the keys. Back it up while stopped and review bindings on restore.

Use [signing controls](../../docs/applications/signing-agent.md#limit-signatures-within-the-allowlist) to block a provider, ask once or for the unlocked session, or remember a target. The executable allowlist and mandatory signature confirmations still apply.

Run `tests/architecture/verify.sh` to exercise independent executable checks, switching and revocation, and `cargo test --locked --offline -p tn-agent` for the [vault transition](../../docs/architecture/migration.md#participant-agent-and-context-storage).

A manager with the `private` operation can [protect a collection](../../docs/applications/private-collections.md). Each release of a private value requires a separate console decision. Application bindings alone provide no data keys.

[Back up a named software key](../../docs/applications/signing-agent.md#back-up-one-software-signing-key) with manager and terminal approval. Check a disposable copy and its credential before relying on it.

The [source chooser](src/transfer/selection.rs) starts empty. The receiving agent installs the verified subset and consumes the request in one snapshot. [Review both consoles](../../docs/applications/tn.md#bring-a-selected-persona-to-another-installation) before releasing or accepting a parcel.

[Password vaults](../../docs/applications/passwords.md) require a separate unlock. Sensitive fields stay in the trusted agent terminal. Reader pairing grants access to one selected password key version after independent approval.

[Vault exports](../../docs/applications/passwords.md#back-up-and-restore-a-vault) bind separately protected keys to a signed history. A key-only backup requires a separate database.

For [one-use enrollment](../../docs/applications/invitations.md#offer-one-enrollment), confirm the signed application and the claim naming its exact offer on the agent console.

A [grant for one item](../../docs/applications/invitations.md#share-fridays-note-with-a-separate-reader) signs only the item read right, with the provider pin and expiry shown on the local console.

The trusted [recovery terminal](../../docs/applications/recovery.md) runs with the ordinary signing socket closed. It seals selected keys, verifies the kit and protects staged material under a new passphrase.
