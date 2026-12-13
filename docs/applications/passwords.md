# Use a password vault

Mira wants a password stored only on her own installation. Start with [personal@home](../../README.md#start-a-personal-network), the local network and an unlocked [signing agent](signing-agent.md). Try a disposable entry in this reference implementation. A trusted account, OS, executable and terminal are essential. Never use a terminal that is recording its session.

## Create and unlock

```sh
tn vault create personal --storage local
tn vault list
tn vault unlock personal
tn vault status personal
```

The vault name is a private alias in the current context. The operator assigns a random collection on the local IDS. In the **agent terminal** confirm creation and enter a separate, unique vault passphrase twice. A new vault starts locked. Unlocking opens only that vault. The default idle timeout is five minutes. Choose one to 3,600 seconds with `--idle-seconds`. A status check does not extend access. The signing agent also has its own idle timeout. Quitting it locks every vault.

## Store and view

```sh
tn password add --vault personal
tn password generate --vault personal --length 32
tn password list --vault personal
```

Approve the save, then enter all fields privately in the agent terminal. Use a fictional title and the reserved domain `unused.invalid`. The agent hides input for title, URL, username, password, notes and tags. When generating, it supplies the password itself. Choose 16–128 characters, default 32. Each character uses six random bits from the OS for an alphabet of upper and lowercase ASCII letters, digits, hyphen and underscore. Approve the signed encrypted revision separately. Saving or editing a login changes only this record. Change a real site password separately at that site.

The list shows opaque item addresses and revisions. Use one item address as `ENTRY`.

```sh
tn password show ENTRY --vault personal
tn password edit ENTRY --vault personal --expected 1
tn password remove ENTRY --vault personal --expected 2
tn vault lock personal
```

Check the item, revision and requesting program before confirming a reveal. Only the foreground agent's controlling terminal displays the fields. The CLI and SDK receive a confirmation. Terminal scrollback can retain the value. The supervisor pipe does not support reveal. The agent never sends a password to a browser, clipboard or site.

An edit replaces all fields. Omitting `--expected` uses the revision read before prompting. A concurrent edit can cause a conflict. Retrying `tn vault sync personal` submits the same pending signed revision after a lost reply. Inspect conflicts before making a new edit. Removal is a signed revision. The service retains history and the [visible fields](../protocols/private-collections.md#what-remains-visible).

## Protection and permissions

Use `tn vault passwd personal` while unlocked to change the independent passphrase and lock again. An earlier copy still opens with its original passphrase. Use `tn vault rotate personal` to generate an independent key for future entries. Existing records keep their original key version.

The agent snapshot contains an independently protected keyring for each vault. The agent uses Argon2id with its own random salt, three passes and 64 MiB. XChaCha20-Poly1305 authenticates the pinned issuer, collection and version. The [private envelope](../protocols/private-collections.md) protects a password entry under an independent 32-byte random key. Ordinary signing and private record access cannot open it. Loss of every copy of these keys or their protection makes the entries unreadable.

The [SDK](../../src/agent/secrets.rs) uses opaque references and typed requests. The peer must match the executable in the agent policy. The `vault` rule requires a manager and governs vault administration. The `store` rule allows metadata listing and requests to store or remove entries. The `reveal` rule permits requesting a terminal reveal of one selected entry. Scope the rules to a network and collection where possible. A reveal still requires independent approval. The sibling manager includes all three operations by default. Neither a read grant nor signing access implies any of them.

## Move to a host and pair a reader

Choose a second IDS explicitly. Follow the [private collection handoff](private-collections.md#move-encrypted-history-to-another-ids) to pin its descriptor as `barn`, start the host and exchange the frozen package and signed handoff. Substitute these commands for the two owner steps.

```sh
tn vault move personal barn --export /private/path/history
tn vault move personal barn --handoff /private/path/handoff
tn vault status personal
```

The replacement now holds the authoritative ciphertext. The previous host retains history. The local installation keeps the assignment, revision checks, encrypted pending writes and separately protected keys. Listing entries and requesting a reveal through `tn` need a live provider. Use `tn vault discard personal ENTRY` only after reviewing a conflict to abandon the local pending edit.

Enroll a separate reader. Choose the expiry in Unix seconds. Each grant covers this collection at its current provider. Give the recipient a separate grant after a move.

```sh
tn vault grant personal READER_GUID --through 2100000000
# On the reader
tn persona receive request
# On the owner after comparing request fingerprints
tn vault share personal request sealed --version 1 --grant GRANT --fingerprint REQUEST_DIGEST
# On the reader after comparing package fingerprints
tn vault accept shared sealed --fingerprint PACKAGE_DIGEST
tn vault unlock shared
tn password list --vault shared
```

Use private directories to exchange the files. Confirm the password vault purpose, owner, reader, collection and version at both trusted terminals. The first import takes a new local vault passphrase. Unlock the receiving vault before importing further versions. Each version opens **all** entries protected by it. No approval or passphrase travels with the key. An ordinary private collection import cannot install that package. A reader can use the same one-entry terminal reveal and cannot sign owner changes.

```sh
tn vault withdraw personal GRANT
tn vault hide personal READER_GUID
tn vault rotate personal
```

Withdraw every applicable grant and close private lookup if no longer needed. Share the new version only with remaining readers. Previously disclosed entries and keys can survive withdrawal. Change exposed passwords at the affected sites, then update the vault.
