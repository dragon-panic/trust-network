# tn

[Start a personal network](../../GETTING_STARTED.md#start-a-personal-network) and save a note offline. Build the [operator](../../tools/tn-node) alongside the client and agent. Use `tn init --network home` once and `tn start` each time you want to run the services.

[Read IDs and fingerprints](../../docs/applications/tn.md#read-ids-and-fingerprints) in text mode. Use `tn -o json identity show NAME` to export the full public credential. Keep the [display helpers](src/display.rs) separate from the signed encoding. Format typed IDs with their UUID display and public keys with the full SHA-256 fingerprint under the corresponding ID. Keep application data intact.

For an existing network, use the [participant client](../../docs/applications/tn.md) with a [signing agent](../../docs/applications/signing-agent.md) and a trusted network attachment. From the workspace root, run `cargo build --locked -p tn -p tn-agent` and `target/debug/tn --help`. The client depends only on the public SDK within the workspace.

Use a [verified LAN invitation](../../docs/applications/invitations.md#join-over-a-private-lan) to attach a separate reader without creating a network.

Run the [participant scenarios](../../features/applications/tn.feature) from the workspace root.

```sh
cargo test --locked --offline --test spec -- --input features/applications/tn.feature
```

[Personas](../../docs/applications/tn.md#choose-a-persona) use the same inventory as `tn identity`. With an unlocked agent, use `tn persona create personal` and `tn persona create nightingale`. After attachment, `tn persona use personal --network village` remembers that context. Use `tn app list` to inspect configured programs. Binding a program is a separate decision in the agent terminal.

Run `cargo test --locked --offline --test spec -- --input features/applications/personas.feature` for the [persona journeys](../../features/applications/personas.feature). The [walkthrough](../../experiments/identity/tn.py) uses two independent client programs, two storage providers and an auditor.

[Remember services and applications](../../docs/applications/tn.md#remember-services-and-applications) with `tn service add`, `tn service default` and `tn app remember`. Use `tn context show` to inspect local choices without consulting every provider. An export requires explicit inclusion.

Use [private collections](../../docs/applications/private-collections.md) for encrypted notes, selective preference publication, offline cache and explicit reconciliation.

[Move a private collection](../../docs/applications/private-collections.md#move-encrypted-history-to-another-ids) with a final owner export, replacement verification and a directory switch.

[Grant an enrolled reader a collection subscription](../../docs/applications/private-collections.md#give-a-separate-reader-access-to-ciphertext) and withdraw it by digest. Reader authorization is independent of key transfer.

Use [reader pairing](../../docs/applications/private-collections.md#pair-a-reader-for-one-collection-key) to share one explicit key version after comparing both fingerprints. It copies no signing keys.

[Back up and verify selected software keys](../../docs/applications/signing-agent.md#back-up-one-software-signing-key) with a separate passphrase. File and IDS copies require independent protection.

[Bring selected personas to another installation](../../docs/applications/tn.md#bring-a-selected-persona-to-another-installation) with one-time recipient requests, independent terminal fingerprints and explicit preference review.

[Password vaults](../../docs/applications/passwords.md) require a separate unlock. Sensitive fields stay in the trusted agent terminal. Reader pairing grants access to one selected password key version after independent approval.

[Vault exports](../../docs/applications/passwords.md#back-up-and-restore-a-vault) bind separately protected keys to a signed history. A key-only backup requires a separate database.

Check the [connection method](../../docs/architecture/transport.md) and authority pin before using a network. Unsupported methods have no fallback.

[Join another network](../../docs/applications/invitations.md) by file, link or QR code. Check the fingerprint before installing the pin.

An [expiring enrollment offer](../../docs/applications/invitations.md#offer-one-enrollment) needs a separate choice of credential and operator confirmation.

Use [item access](../../docs/applications/invitations.md#share-fridays-note-with-a-separate-reader) for a single note. [Read it in a family context](../../docs/applications/tn.md#read-a-family-note-and-return-home) and return to the original home.

[Offer a credential or placement](../../docs/applications/federation.md) to a pinned authority. Track the signed decision and outstanding deliveries with `tn federation list`.

[Recover on a clean installation](../../docs/applications/recovery.md) and [exercise both providers](../../docs/applications/recovery-drill.md).

Use the [publication guide](../../docs/applications/publications.md) to edit a signed selection, distribute a public copy, follow a journal privately and save an edition offline.
