# Keep participant keys in tn-agent

On Linux, [tn](tn.md) and other [SDK clients](../../src/agent.rs) can ask an agent to sign a statement. The application sees the public credential, the statement it supplied and the signature. The agent holds the signing seed or calls a configured external signer. The network still recognizes **one credential per identity per network**. Running several applications adds no credentials to the directory.

## Start and stop

Follow the [Linux setup](../../GETTING_STARTED.md#build-on-linux). In one terminal, from the repository root, run the following. Use a fresh private directory for this example.

```sh
cargo build --locked --offline -p tn -p tn-agent -p trust-cli
export TN_HOME="$HOME/.tn-example"
target/debug/tn-agent init
target/debug/tn-agent serve
```

Choose a strong, unique passphrase when prompted. Type it again to unlock. Wait for `ready`. Leave the agent in the foreground. In a second terminal at the same repository root, run the following.

```sh
export TN_HOME="$HOME/.tn-example"
tn=target/debug/tn
"$tn" agent status
"$tn" identity create mira
"$tn" key create mira winter
"$tn" key list mira
```

The status request needs no confirmation. For the first creation, type `yes` **in the agent terminal** after checking the application and name. For the winter key, press Enter to refuse. The command fails and the list shows only `initial`. Run the winter command again and approve it. Both public keys now have the same identity GUID. Neither creation enrolls a key anywhere. [Registration and rotation](tn.md#attach-and-register) make separate requests.

```sh
"$tn" agent lock
tail "$TN_HOME/audit.jsonl"
```

Locking exits the foreground process. With the agent stopped, requests fail. To unlock, run `tn-agent serve` again. Use `tn-agent serve --idle-seconds 300` for five minutes of inactivity. The default is 900 seconds. Successful signatures and durable vault updates reset the timer. The agent handles one request at a time. A confirmation and any adapter call share the shorter of two minutes or the remaining idle time. A lock request waits behind the current request. Press Ctrl-C in the foreground agent to stop immediately. A stopped process may leave a socket behind. The next agent clears it under the vault lock.

Both commands choose `--home`, then `TN_HOME`, then `~/.tn`. Set `TN_AGENT_SOCKET` for a client using a different home, for example `export TN_AGENT_SOCKET="$HOME/.tn-example/agent.sock"`. Keep the socket path short enough for Linux Unix sockets. Use a trusted path and account. The agent requires an owner-only directory and creates files and its socket with mode 0600.

## What approval means

The default policy trusts only the sibling `tn` executable as manager. It permits local public-key listings, locking and circuit introductions to any target without a prompt. It always asks before creating or importing a key, registering an identity, signing either side of a rotation, signing an IDS record or schema, or attesting an audit. A separate [reader approval](#collection-reader-approvals) authorizes a specific IDS grant or withdrawal. Other statement types are refused. For every sign request the agent reconstructs the typed statement, checks its canonical encoding and applies the policy to its actual fields. A prompt shows the key, target details and a SHA-256 request fingerprint. A record prompt includes its address, revision, schema, link count, relation names, stable or pinned destination addresses, content digest and whether it removes the item. Inspect the intended contents in your application before you approve. The prompt summarizes the statement.

**A circuit carries authority.** A client with `connect` can ask the service to perform any operation the service permits that identity on the circuit. For example, defining a collection uses the existing authenticated channel. Limiting record signatures cannot prevent a definition change. An Archive may commit a dispatch before asking the auditor to sign a report. Refusing the report cannot undo delivery. Locking stops new signatures. It leaves existing circuits and previously issued statements in place. For narrower access, authorize a distinct delegate at the service.

## Specify applications and targets

Stop the agent before switching policy. This example builds the [outside SDK client](../../tests/architecture/consumer/) and installs two copies in a fresh directory under your private home. Use disposable keys for the example. From the repository root in the agent terminal, with the same `TN_HOME`, run the following.

```sh
cargo build --locked --offline --manifest-path tests/architecture/consumer/Cargo.toml \
  --target-dir target
mkdir -m 700 "$TN_HOME/programs"
cp target/debug/outside-client "$TN_HOME/programs/calendar"
cp target/debug/outside-client "$TN_HOME/programs/publisher"
python3 - "$TN_HOME" <<'PY'
import json, pathlib, sys
home = pathlib.Path(sys.argv[1]).resolve()
manager = {"name": "tn", "program": str(pathlib.Path("target/debug/tn").resolve()),
           "manager": True, "allow": [{"operation": op} for op in
           ("list", "lock", "create", "import", "connect", "register", "rotate",
            "record", "schema", "audit")]}
calendar = {"name": "calendar", "program": str(home / "programs/calendar"),
            "interactive": True, "allow": [{"operation": "connect"},
                                            {"operation": "create"}]}
publisher = {"name": "publisher", "program": str(home / "programs/publisher"),
             "interactive": True, "confirm_connect": True,
             "allow": [{"operation": "create"}, {"operation": "connect"},
                       {"operation": "record", "scope": {"schema": "reviews/rating/1"}}]}
(home / "policy.json").write_text(json.dumps({"applications": [manager, calendar, publisher]}))
PY
target/debug/tn-agent serve --policy "$TN_HOME/policy.json"
```

This policy gives the two programs broad circuit access. For a real application, restrict `connect` to the required network and service. The agent shows the verified executable and permissions in its own terminal. Start the agent with this policy each time you want to use these programs. Never grant management to a general-purpose application.

In the client terminal, run the following against a new disposable calculator attachment. These probes sign a circuit introduction locally. They send nothing to the calculator. Use a publisher with no default for this exercise.

```sh
work=$(mktemp -d)
target/debug/trust-share init "$work/home" --calculator-only
app="$TN_HOME/programs/publisher"
"$app" "$work/home/attachment.json" --persona "$TN_HOME/agent.sock" <<'END'
calculator
close
END
"$tn" app show publisher -o json
```

On first use, enter `once new finch` in the agent terminal. Approve the introduction with `yes`. The client prints the selected GUID and `signed`. The agent keeps the new identity. The application still has no default. Repeat with `remember finch` to bind and select it. You can also type `once NAME` or `remember NAME` for an eligible existing persona, or `remember new NAME` when creation is allowed. Every new GUID still needs independent enrollment for network use.

Use `--different` in place of `--persona` to reopen the chooser. Press Enter to decline. Refusal, timeout and an unattended terminal yield no new handle or binding. Cancellation preserves the previous default. A one-time choice leaves that default on disk. Only the trusted console sees the eligible names. Reusing an identity makes it recognizable across applications.

The [management commands](tn.md#share-a-persona-with-an-application) bind two pen names, select one and withdraw access. `app show` reports the program path, flags, configured `allow` rules, bound `personas`, `active` default and `effective` rules before checks on the specific key and target. Adding a second binding leaves the first selected. Unbinding the default never selects a substitute. The participant must confirm changes. Remembered selections are tied to the configured name, absolute executable path and subject GUID.

### Policy rules

The JSON replaces the default. Each application needs a unique local `name` and a distinct absolute executable. The flags `manager`, `interactive` and `confirm_connect` default to false. Managers can inspect the application configuration and change bindings. Only managers can use named keys, list inventory, import or install keys directly, still subject to their rules. Other clients need a remembered selection or explicit `interactive` permission. A `create` rule for an interactive application lets the participant create a fresh initial identity in the terminal. The application cannot name it or request a replacement key. See the [migration instructions](../architecture/migration.md#participant-agent-and-context-storage) for explicit clients.

Each entry's `allow` array combines rules by **or**. The fields in one `scope` combine by **and**. Omitted constraints are unrestricted. A requested constraint must be present in the statement or key selection. Use lowercase hyphenated GUIDs, case-sensitive local names and exact versioned schema names.

| Operation | Available scope fields | Approval |
| --- | --- | --- |
| `list` | `identity`, `key` filter the returned keys | Automatic |
| `lock` | None | Automatic |
| `create`, `import` | `identity`, `key` | Always |
| `connect` | `identity`, `key`, `network`, `service` | When the application's `confirm_connect` is true |
| `register`, `rotate` | `identity`, `key`, `network` | Always |
| `record` | `identity`, `key`, `collection`, `schema` | Always |
| `schema` | `identity`, `key`, `schema` | Always |
| `audit` | `identity`, `key` | Always |

A service pin is a full public credential, including both `id` and `key` byte arrays, as in the attachment. Record signatures are portable. They bind the owner, collection, item and contents. They omit the network and host. A network restriction on a record rule therefore cannot match. The [independent client test](../../tests/architecture/agent.py) builds a policy from actual attachment pins.

The agent checks the local account with [Linux peer credentials](https://man7.org/linux/man-pages/man7/unix.7.html) and matches the process executable in `/proc` against an open file by device and inode. Restart after replacing a binary or editing the policy. Do not allow a general interpreter on a real installation. Every script using that executable would share the permission. Trust the OS, user account, executable files, policy, console and adapters. Another process with control of the account can run an allowed executable or change files. Use separate OS accounts or isolation for hostile code.

Use the controlling terminal for normal operation. `--console-stdin` is for a trusted supervisor supplying a private pipe. It reads the passphrase and subsequent decisions one line at a time. Never pipe unconditional approvals into a personal agent. The [disposable walkthrough](../../experiments/identity/tn.py) supplies a finite script for its own temporary keys.

## SDK and local messages

Use [Agent::persona](../../src/agent.rs) with a trusted network attachment. The SDK obtains a fresh IRS answer for the selected subject and requests the matching local credential. Without a network, `persona(None, false)` selects the initial key, useful for enrollment or a lab fixture. No other credential is tried after failure. A rotation can require a new handle.

```rust
let signer = agent.persona(Some(&network), false)?;
let page = network.assignments(&signer, None)?;
signer.close()?;
```

The local protocol uses one framed JSON request and response at a time. The SDK keeps a dedicated connection open for each persona. Replies use the Rust `Result` encoding with `Ok` or `Err`. The following operations are local to this installation.

| Request | Successful reply |
| --- | --- |
| `Choose { different }` | `Selected` with just the subject GUID. Set `different` to true to prompt again. |
| `Activate { recognized }` | `Ready` with one credential and a random opaque handle. Supply the resolved credential or null for the initial key. |
| `SignAs { handle, schema, body }` | `Signature` over the canonical typed statement. The agent checks the connection, application, selected key, operation, target and confirmation. The SDK verifies the result. |
| `Applications`, `Manage { application, change }` | `Applications` with all entries or the affected entry. Manager changes are `Bind`, `Unbind`, `Use` or `Clear`. |
| `List`, `Create`, `Import`, `Sign` | Manager-only `Keys`, `Installed` or `Signature` under named-key policy. |
| `Lock` | `Locked` when allowed, followed by agent exit. |

An ordinary client cannot supply its application identity. Denials use a generic operation error such as `{"Err":"agent denied connect"}` even for an unknown or unshared key. Disconnect, explicit close, idle expiry, lock or restart ends the handle. A switch or unbinding invalidates previous handles for that program immediately. No approval travels to a second connection. Idle handles leave the agent available to other clients. A remembered choice permits a fresh request after restart under the loaded policy. A disconnected or interrupted update can have committed, so inspect `tn app show` and `tn persona list` before retrying.

## Disclosure

A signed link identifies a relationship and does not prove common ownership. Only the trusted terminal flags another locally controlled destination. The signer, relation and target address are already in the statement. No local label or binding goes into it. Separate identities offer pseudonymity between cooperating clients. A common network operator, recovery signer, payment source, transport metadata, repeated content or public relationship can link them.

## Backup and recovery

- Stop the agent and back up `vault.json` privately. It includes remembered bindings. Keep its passphrase separately. Preserve your network pins, policy, rotation intents and client preferences as well. To restore, place the saved vault in an empty private home with mode 0600, start `serve` and compare the public credentials with your trusted copies. A stale snapshot may restore previously removed access or lack the currently recognized key. Review the restored policy and bindings before running applications.
- Run `tn-agent passwd` while stopped to change the passphrase. This changes the vault encryption and leaves the signing keys untouched. Older backups still require their original passphrases. Without the passphrase or a usable backup, use the network's agreed recovery procedure. The agent has no reset or plaintext export command.
- Import a trusted private wallet with `tn identity import mira FILE`. The agent opens that file after confirmation. The file stays in place and retains its original protections. Import each additional key with `--key NAME`. Compare public credentials afterward. Never send a private wallet to a network operator.
- The [vault](../../tools/tn-agent/src/vault.rs) uses libsodium [Argon2id](https://doc.libsodium.org/password_hashing/default_phf) with a random 16-byte salt, three passes and 64 MiB to derive a 32-byte key. Each save uses [authenticated encryption](https://doc.libsodium.org/secret-key_cryptography/secretbox) with a fresh 24-byte nonce. The agent syncs the encrypted temporary file, renames it and syncs the directory. Authentication detects damage. It cannot detect restoration of a complete older snapshot.
- An unlocked process holds all local keys in memory. The implementation clears wallet seeds, passphrase buffers, serialized plaintext buffers and the derived key on normal drop. Copies can remain in memory, swap or dumps. The vault protects files at rest.
- `audit.jsonl` records time, known application path, operation, request fingerprint and decision. Only manager signing requests have a recorded fingerprint. It hashes the serialized request and can reveal repeats. Application handles, choices and binding details are omitted. The log omits passphrases, seeds, statement bodies and signatures. Unknown applications have a null path. The agent stops if it cannot record a decision and withholds the reply. An allow entry records approval. Check the vault after an interrupted update because persistence can fail after approval. A local operator can alter the log.

## External signers

An optional top-level `external` array in the policy binds names to public credentials and operator-selected executables. To use an existing device-backed Mira credential, add an object shaped like this using the real public credential from your trusted attachment.

```python
policy["external"] = [{
    "key": {"identity": "mira", "name": "initial", "credential": pins["mira"]},
    "program": "/opt/tn/device-adapter",
    "args": ["--slot", "2"]
}]
```

Start with an initialized vault even for external-only use. Names must be unique across local and external keys. Define `initial` first. All keys for that name share its identity GUID. The application gets the same SDK handle and approval rules either way. Changing an external subject while keeping the label requires a fresh binding.

The agent starts the program directly for each approved signature. It supplies the [exact signing bytes](../../crates/trust-crypto/src/lib.rs) on stdin through EOF, the compact JSON array `["trust-internet-lab/1",schema,issuer,body]`. Sign those bytes as received with Ed25519. Write exactly 64 binary signature bytes to stdout and exit successfully. Keep device authentication or remote transport inside the adapter. The agent verifies the signature against the pinned credential and statement. The SDK checks again. There is no fallback to another key. Back up and recover device or remote keys with their custodian. The vault contains no copy.

Run `tests/architecture/verify.sh` for the [separate SDK client](../../tests/architecture/consumer/), a process adapter using disposable keys, wrong-key refusal, policy limits, damaged storage, lock and expiry checks.

## Collection keys

The `private` policy operation is available to the sibling manager by default. An explicit manager rule may restrict it by network and collection GUID. Every operation requires console approval. The [SDK](../../src/agent/private.rs) provides typed requests for initialization, encryption, release of an accepted private value to the requesting manager and key rotation. Signing permissions alone cannot perform any of these. The agent stores random versioned keys separately from signing seeds inside the same encrypted snapshot. Locking ends both kinds of access. Include the corresponding [encrypted data and context](private-collections.md) in your backup.

## Collection reader approvals

The manager-only `reader` operation can be scoped by identity, key, collection and service. It permits [one IDS list and subscription grant](private-collections.md#give-a-separate-reader-access-to-ciphertext) or withdrawal of an exact signed grant. The prompt includes the reader GUID, IDS credential fingerprint, owner, collection, direct rights and inclusive expiry. The agent derives the grant scope and checks the prior signature for withdrawal. Ordinary signing requests for arbitrary grants or withdrawals fail. The sibling manager has this rule by default. Explicit policies must opt in.

## Recipient checks

The manager-only `transfer` policy operation enables [reader pairing](private-collections.md#pair-a-reader-for-one-collection-key). Verify the request fingerprint before release and the package fingerprint before import. Read the values on the trusted terminals, independently of the file delivery path. Anyone can encrypt to a public recipient. The fingerprints bind your approval to the actual exchange.

A request has a random transaction ID, an ephemeral Curve25519 public key, an expiry and format `tn/recipient/1`. Each package wraps a fresh 32-byte encryption key with a [libsodium sealed box](https://doc.libsodium.org/public-key_cryptography/sealed_boxes). XChaCha20-Poly1305 authenticates the compact JSON request as associated data with a fresh 24-byte nonce and encrypts the selected payload. Compute fingerprints over compact [SDK structure encodings](../../src/agent/transfer.rs) in declaration order with SHA-256. The agent records consumption and key installation together. The encrypted vault holds outstanding request secrets. Restoring an older agent snapshot can reintroduce unexpired requests. Cancel those requests before resuming.

## Back up one software signing key

A backup contains **one named key**. A restored copy can sign at every network still recognizing that credential. It cannot be revoked separately from the original. Prefer a [reader grant](private-collections.md#give-a-separate-reader-access-to-ciphertext) for independent withdrawal.

The manager needs `list` and `backup` for the selected identity and key. The sibling manager includes both by default. Review the credential fingerprint and destination in the agent terminal. Supply a unique, separate backup passphrase there. Keep it and the fingerprint apart from the destination.

```sh
tn key backup personal initial --file "$TN_HOME/personal-initial"
tn key backups
tn key check --file "$TN_HOME/personal-initial" --fingerprint FINGERPRINT
```

Use the returned fingerprint as `FINGERPRINT`. Copy the file to independent private storage. Losing the installation and its only local backup loses both copies. A private file requires a fresh filename in an owner-only directory. The clear header contains the public credential, format, random package ID and salt. The agent encrypts the local name, key label, credential and software wallet together using Argon2id with a random 16-byte salt, three passes, 64 MiB and a 32-byte result. XChaCha20-Poly1305 authenticates the compact JSON array of format, purpose `software signing key`, package ID, credential and salt. The [SDK](../../src/agent/backup.rs) carries opaque encrypted key material. External signing programs and hardware hold their own keys.

To use an assigned IDS, first [pair an independent reader](private-collections.md#pair-a-reader-for-one-collection-key) for the current version. Use a collection reserved for material that reader may access. On the owner installation substitute the reader grant digest.

```sh
tn key backup personal initial --collection orchard --reader GRANT
```

The location list records individual writes. A saved location remains unverified until you retrieve it independently. A grant cannot guarantee the reader still has the collection key or the provider is available. On the paired reader, use the returned item address, its local collection alias and the credential fingerprint.

```sh
tn key check --collection fruit --item ITEM --fingerprint FINGERPRINT
tn key restore --collection fruit --item ITEM --fingerprint FINGERPRINT
```

Check for `verified_reader` in JSON. The first command decrypts and checks the credential without importing it. The second asks separately before resealing it into the local vault. To restore a file, use `tn key restore --file FILE --fingerprint FINGERPRINT`. A conflicting name or credential stops import. Check `tn key list personal`, then select a trusted context and run `tn whoami` to verify current recognition. Import does not enroll, change the selected context or create application bindings. An old key may already have been replaced on one network while still accepted on another.

Each backup is a single operation. After rotation, decide whether to back up the replacement. To retire a file remove the chosen copy privately. To retire a hosted item use `tn private remove orchard ITEM --expected 1` after verifying its revision. The signed history and previously copied packages survive removal. Replace a compromised signing credential wherever it is still recognized. An IDS-only copy requires independent reader access and separate decryption material even after a loss.

Use the [password policy](passwords.md#protection-and-permissions) to separate management, storage and terminal reveals. An idle password vault can lock while the signing agent stays active.

Keep signing backups separate from [vault backups](passwords.md#back-up-and-restore-a-vault). The latter contain only the selected vault's protected keys and, for an export, signed encrypted history. A vault restore never installs a signer.

The typed `reader` operation also supports an [individual item grant](invitations.md#share-fridays-note-with-a-separate-reader). For an item the only right is Read. For a collection the rights are List and Subscribe. The agent derives the exact scope and checks the original signed grant on withdrawal. A typed enrollment claim requires the registration policy and binds the offer to a registration signed by the selected key.

## Offline recovery recipient

Use [recovery setup](recovery.md#create-the-kit) through a trusted controlling terminal with the agent stopped. The exclusive owner process seals each selected software key to the recovery recipient. The public SDK and application socket never receive the plaintext wallet or kit. A fixed inclusion policy keeps routine copies independent of the words. After recovery review each public credential. The new vault has fresh encryption and no inherited application approval. External signing programs require independent installation and verification.

## Files and Viewer

For [desktop notes](tn-app.md#save-a-note-on-a-network) run `tn-agent serve --desktop`. The sibling `tn-app` receives a connection-scoped persona and may request connections and signatures on `personal/note/1` records in `notes`. The agent asks before signing. This policy grants no manager rights or key listing. The host authenticates each package and mediates individual reads and writes. The agent sees the trusted host executable. Choose one of the built-in policies or supply an explicit policy file.

For the [parts desk](../decisions/0064-parts-orders.md), use `tn-agent serve --desktop --orders`. The selected persona can sign `trial/parts-operation/1` records in its own `orders` collection. Each request still needs confirmation. Check the payer, supplier, operation, expiry and fee in the host before signing.

The [publication policy](../decisions/0063-publication-access.md) adds two independent options to `tn-agent serve --desktop`. Use `--publications` to allow signature requests on publication records and reviews. Use `--reading-collection GUID` to allow private follows, reading state and views in one dedicated collection. Get the GUID from the `collection` field of `tn private show reading` after [creating the collection](publications.md). Keep unrelated values elsewhere. The record signature rule covers the whole collection's outer encrypted schema. The desktop receives no collection management permission.

For the [personal file workflow](files.md) run `tn-agent serve --desktop --files`. Bind the intended persona to the sibling `tn-app`. The agent checks its live connection, selected subject and the [file policy](../decisions/0061-desktop-file-access.md) on each request. An explicit policy can scope the additional operations as follows.

| Operation | Available constraints beyond identity and key | Built-in grant |
| --- | --- | --- |
| `privateinit` | Network, collection | Initialize the library key collection |
| `privatevalue` | Network, collection, schema | Seal or open a `personal/library-key/1` value in that collection |
| `itemreader` | Service, collection | Grant or withdraw access to one item in the share collection |

File record signatures use separate `record` rules for the library, key and share schemas. Inspect the subject and service on both consoles. The `--files` option requires `--desktop`. The sibling host can act only through its selected persona.

## Block market approvals

The [paid swarm client](../architecture/cas-swarm-walkthrough.md) uses a separate manager rule for `trust-share` with `list`, `connect`, `retain` and `delivery`. See the [working policy and commands](../../experiments/storage/agent-market.py). Use `agent:NAME` or `agent:NAME:KEY` for the customer. Check the inventory, period, total and supplier payout for a retention agreement. For delivery, compare the exact quoted block, price, expiry and session ceiling. Approve an acknowledgment only after verification. Refusing it can leave the funds reserved. Keep the session directory for [reconciliation](../architecture/cas-swarm-walkthrough.md#authority-to-serve-a-block).
