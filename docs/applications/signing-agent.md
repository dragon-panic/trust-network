# Keep participant keys in tn-agent

On Linux, [tn](tn.md) and other [SDK clients](../../src/agent.rs) can ask an agent to sign a statement. The application sees the public credential, the statement it supplied and the signature. The agent holds the signing seed or calls a configured external signer. The network still recognizes **one credential per identity per network**. Running several applications adds no credentials to the directory.

The agent's application policy names **native executables**. For a Wasm editor the peer is the [Application Host](tn-app.md). The host identifies the editor and checks its requests separately. Admitting a package gives the editor no connection to the agent.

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

For [a new local network](tn-node.md#create-another-network) or `tn network enroll --fresh`, the manager reserves a random GUID for a new persona before asking the agent to create its initial key. A retry with the same name and GUID recovers the public credential after a lost reply. A conflict stops enrollment. The agent still asks before signing each registration and invitation claim.

Locking exits the foreground process. With the agent stopped, requests fail. To unlock, run `tn-agent serve` again. Use `tn-agent serve --idle-seconds 300` for five minutes of inactivity. The default is 900 seconds. Successful signatures and durable vault updates reset the timer. The agent handles one request at a time. A confirmation and any adapter call share the shorter of two minutes or the remaining idle time. A lock request waits behind the current request. Press Ctrl-C in the foreground agent to stop immediately. A stopped process may leave a socket behind. The next agent clears it under the vault lock.

Both commands choose `--home`, then `TN_HOME`, then `~/.tn`. Set `TN_AGENT_SOCKET` for a client using a different home, for example `export TN_AGENT_SOCKET="$HOME/.tn-example/agent.sock"`. Keep the socket path short enough for Linux Unix sockets. Use a trusted path and account. The agent requires an owner-only directory and creates files and its socket with mode 0600.

## What approval means

The default policy trusts only the sibling `tn` executable as manager. It permits local public-key listings, locking and circuit introductions to any target without a prompt. It always asks before creating or importing a key, registering an identity, signing either side of a rotation, signing an IDS record or schema, or attesting an audit. A separate [reader approval](#collection-reader-approvals) authorizes a specific IDS grant or withdrawal. Other statement types are refused. For every sign request the agent reconstructs the typed statement, checks its canonical encoding and applies the policy to its actual fields. A prompt shows the key, target details and a SHA-256 request fingerprint. A record prompt includes its address, revision, schema, link count, relation names, stable or pinned destination addresses, content digest and whether it removes the item. Inspect the intended contents in your application before you approve. The prompt summarizes the statement.

**A circuit carries authority.** A client with `connect` can ask the service to perform any operation the service permits that identity on the circuit. For example, defining a collection uses the existing authenticated channel. Limiting record signatures cannot prevent a definition change. An Archive may commit a dispatch before asking the auditor to sign a report. Refusing the report cannot undo delivery. Locking stops new signatures. It leaves existing circuits and previously issued statements in place. For narrower access, authorize a distinct delegate at the service.

## Prepare a bounded task

A trusted launcher can request a [task signer](../../src/agent/task.rs) for one restricted route. The CLI manager chooses its key. A desktop launch uses the already selected persona. The agent sends a single-use ticket on that persona connection and checks the executable again when redeeming it on a new connection. Several tasks can run concurrently. Each handle works only on its own connection and ends when that connection closes. Closing the parent persona or switching its selection also ends access.

The agent permits a restricted introduction to the selected IRS, then one to an IDS on that network. A pinned IDS must match exactly. Without a pin, the launcher checks the provider against the signed assignment. The agent sees the mode, network, service credential and profile. It cannot see the encrypted capability list. The launcher and provider must check the actual item and operations. A read task cannot sign a record. An edit task may then request one signature on the exact record committed to when the task began. The ordinary policy, confirmation and audit still apply to every signature.

The task cannot open an ordinary circuit, request another task, select a key or manage the agent. The native parent retains its own configured access. Keep all handles and connections outside the guest. The agent authenticates the executable. Only the launcher can attribute the work to a guest. The IDS sees the credential used to open the circuit, including the separate reader identity when one is used.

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
"$tn" program show publisher -o json
```

On first use, enter `once new finch` in the agent terminal. Approve the introduction with `yes`. The client prints the selected GUID and `signed`. The agent keeps the new identity. The application still has no default. Repeat with `remember finch` to bind and select it. You can also type `once NAME` or `remember NAME` for an eligible existing persona, or `remember new NAME` when creation is allowed. Every new GUID still needs independent enrollment for network use.

Use `--different` in place of `--persona` to reopen the chooser. Press Enter to decline. Refusal, timeout and an unattended terminal yield no new handle or binding. Cancellation preserves the previous default. A one-time choice leaves that default on disk. Only the trusted console sees the eligible names. Reusing an identity makes it recognizable across applications.

The [management commands](tn.md#share-a-persona-with-a-program) bind two pen names, select one and withdraw access. `program show` reports the program path, flags, configured `allow` rules, bound `personas`, `active` default and `effective` rules before checks on the specific key and target. Adding a second binding leaves the first selected. Unbinding the default never selects a substitute. The participant must confirm changes.

The agent keeps separate selections for each program name, executable path and [pinned issuer](../decisions/0090-network-personas.md). The local probe above requests an unscoped selection. For the desktop on Home, use `tn program --network home show tn-app`. Check the network GUID and key fingerprint on the agent console. The SDK chooses a subject before asking that network's IRS to resolve it. A different authority requires its own choice, even if it uses the same GUID. A task or private collection request must match its parent's pin. The desktop can reopen its own offline work with the initial key and the same selection without calling the IRS.

### Check current signing access

Use `tn program show publisher` while the application holds a signing connection. Check it again after an agent restart. The default can survive a restart even though the connection has ended. The optional `review` in `-o json` reports the agent's current view. Only a verified manager with unrestricted `list` access gets these details. Otherwise a rule naming a particular key could disclose whether the key exists.

The agent counts activated connections under this executable in the selected scope. It withholds handles and the names of one-time selections. For each kind of request, `supported` says whether the agent offers it to this class of client. The one-based numbers in `rules` point to matching target scopes in `allow`, before key selection. `confirmation` gives the prompt requirement for an eligible request.

| Availability | What the agent checked |
| --- | --- |
| `Available` | At least one permitted target and a matching key on a held connection, or a matching manager request under named-key or private policy. |
| `Denied` | Manager-only operation, missing rule or no key matching the current selection. |
| `Unknown` | No activated persona connection, a matching external signer whose availability the agent has not tested, or additional [signing controls](#limit-signatures-within-the-allowlist) that depend on the exact request. |

The [check](../../runtime/tn-agent/src/policy/review.rs) covers introductions, notes, orders, publication records, private values, initialization and item or collection reader changes. A publication may qualify through only one schema. Inspect the referenced rules to see which. The check never sends an introduction, prompts, tests a private collection key or asks a service for access. The exact target, current network credential, required keys and participant approval still matter. A connection can end while you read the result.

### Private channel signatures

Use `tn-agent serve --desktop --channels` for [private channel posts](channels.md). The agent checks the signed event header's author, channel credential, operation and derived item address. The host checks the audience and displays the exact proposed text. The signing prompt shows the channel and terms because the record body is encrypted. For a [local photograph](channels.md#share-one-photograph) the host reviews the original and the agent identifies the encrypted attachment by length and digest. Public publishing and private posting have separate policy switches.

### Policy rules

The JSON replaces the default. Each application needs a unique local `name` and a distinct absolute executable. The flags `manager`, `interactive` and `confirm_connect` default to false. Managers can inspect the application configuration and change bindings. Only managers can use named keys, list inventory, import or install keys directly, still subject to their rules. Other clients need a remembered selection or explicit `interactive` permission. A `create` rule for an interactive application lets the participant create a fresh initial identity in the terminal. The application cannot name it or request a replacement key. See the [migration instructions](../architecture/migration.md#participant-agent-and-context-storage) for explicit clients.

Each entry's `allow` array combines rules by **or**. The fields in one `scope` combine by **and**. Omitted constraints are unrestricted. A requested constraint must be present in the statement or key selection. Use lowercase hyphenated GUIDs, case-sensitive local names and exact versioned schema names.

| Operation | Available scope fields | Approval |
| --- | --- | --- |
| `list` | `identity`, `key` filter the returned keys | Automatic |
| `lock` | None | Automatic |
| `create`, `import` | `identity`, `key` | Always |
| `connect` | `identity`, `key`, `issuer`, `service` | When the application's `confirm_connect` is true |
| `register`, `rotate` | `identity`, `key`, `network` | Always |
| `record` | `identity`, `key`, `collection`, `schema`, `issuer` for channel events | Always |
| `schema` | `identity`, `key`, `schema` | Always |
| `audit` | `identity`, `key` | Always |

For [introductions](../decisions/0092-network-introductions.md), set `issuer` to the network credential and `service` to the destination credential. Each includes both `id` and `key` byte arrays, as in the attachment. A `network` GUID alone cannot authorize an introduction. Ordinary record signatures bind the owner, collection, item and contents. They omit the network and host. A channel event also carries its full network credential in the signed header. To restrict a channel rule, use `schema` set to `tn/channel-event/1` and the exact `issuer`. The interactive signer requires the same network on the persona selection. A `network` GUID restriction on a record rule cannot match. The [independent client test](../../tests/architecture/agent.py) builds a policy from actual attachment pins.

The agent checks the local account with [Linux peer credentials](https://man7.org/linux/man-pages/man7/unix.7.html) and matches the process executable in `/proc` against an open file by device and inode. Restart after replacing a binary or editing the policy. Do not allow a general interpreter on a real installation. Every script using that executable would share the permission. Trust the OS, user account, executable files, policy, console and adapters. Another process with control of the account can run an allowed executable or change files. Use separate OS accounts or isolation for hostile code.

Use the controlling terminal for normal operation. `--console-stdin` is for a trusted supervisor supplying a private pipe. It reads the passphrase and subsequent decisions one line at a time. Never pipe unconditional approvals into a personal agent. The [disposable walkthrough](../../experiments/identity/tn.py) supplies a finite script for its own temporary keys.

### Limit signatures within the allowlist

Use the trusted policy file to remember an allow or a block. Stop the agent before editing. Each application's optional `controls` array applies to its verified executable, including all guests of that executable. Put these checks on the calendar in the [two-program example](#specify-applications-and-targets) to ask before an introduction to the calculator and refuse the directory. From the client terminal, with that example's `TN_HOME` and `work` still set, run the following.

```sh
python3 - "$TN_HOME/policy.json" "$work/home/attachment.json" <<'PYTHON'
import json, pathlib, sys
path = pathlib.Path(sys.argv[1])
policy = json.loads(path.read_bytes())
pins = json.loads(pathlib.Path(sys.argv[2]).read_bytes())["roles"]
calendar = next(a for a in policy["applications"] if a["name"] == "calendar")
calendar["controls"] = [
    {"decision": "block", "rule": {"operation": "connect", "scope": {"service": pins["network"]}}},
    {"decision": "ask", "rule": {"operation": "connect", "scope": {"service": pins["calculator"]}}}
]
path.write_text(json.dumps(policy))
PYTHON
```

Restart with `target/debug/tn-agent serve --policy "$TN_HOME/policy.json"` in the agent terminal. Inspect the application with `"$tn" program show calendar` in the client terminal. A manager with full list access sees the numbered controls. Without a live persona the review says `NoSession`. With an eligible local key it reports `TargetControls` when an exact request is needed. The agent withholds session answers.

```sh
"$TN_HOME/programs/calendar" "$work/home/attachment.json" --persona "$TN_HOME/agent.sock" <<'END'
network
calculator
calculator
calculator
close
END
```

Select an eligible persona if prompted. The directory request prints `denied` without a question. Type `once` at the first calculator prompt and `session` at the second. The client prints `signed` three times. Pressing Enter at a question refuses that request. These probes contact only the agent.

- **Once** covers this request. **Session** covers the same program and actual credential until lock, restart, idle expiry, a persona switch or removal of access. For introductions it also fixes the network, complete service credential, opening mode and exact profile. For records it fixes the collection, item and schema and covers later revisions and removal. Other signing requests require the identical typed statement. Session answers take effect only after a successful signature.
- **Remember** by changing `ask` to `allow` for the intended scope in the policy file. **Block** by setting `block`. To remove a control delete its entry. Restart after each change. Removing the last control for an operation restores its original allowlist behavior. A broad scope in the file may cover more than the target of one session answer.
- **Expiry** is an optional `expires` field beside `decision`, in Unix seconds. The entry stops matching at that second, even for session answers. An expired block can expose a separate matching allow. The agent checks expiry again before signing and after obtaining a signature.
- **Precedence** applies after the executable's original `allow` check. For an operation with controls, a live matching control is required. Block wins over ask, then allow. With equal priority the last matching entry decides. A control's `rule` uses the same scope fields as the allowlist. A network-specific allow can never match a portable record. The agent rejects blocks on unsupported scope fields at startup.

Controls cover `connect`, `register`, `rotate`, `record`, `schema`, `audit`, `reader`, `itemreader`, `retain` and `delivery`. They also apply to signatures requested on task connections. Persona selection, private values and management have their own policies. The host still decides which guest can make a request. Every required signature confirmation, including `confirm_connect`, still needs its own `yes`. A rule block stops the signature before that prompt. The audit records the outcome independently.

## SDK and local messages

Use [Agent::persona](../../src/agent.rs) with a trusted network attachment. The SDK obtains a fresh IRS answer for the selected subject and requests the matching local credential. Use `offline_persona(network.issuer, false)` for the initial key under the same pin without a lookup. Without a network, `persona(None, false)` selects the initial key for an unscoped client such as the local signing probe. Task, item grant and private collection requests with a persona handle require a matching pin. No other credential is tried after failure. A rotation can require a new handle.

```rust
let signer = agent.persona(Some(&network), false)?;
let page = network.assignments(&signer, None)?;
signer.close()?;
```

The local protocol uses one framed JSON request and response at a time. The SDK keeps a dedicated connection open for each persona. Replies use the Rust `Result` encoding with `Ok` or `Err`. The following operations are local to this installation.

| Request | Successful reply |
| --- | --- |
| `Choose { network, different }` | `Selected` with just the subject GUID. Supply an issuer credential or null for the unscoped binding. Set `different` to true to prompt again. |
| `Activate { recognized }` | `Ready` with one credential and a random opaque handle. Supply the resolved credential or null for the initial key. |
| `SignAs { handle, schema, body }` | `Signature` over the canonical typed statement. The agent checks the connection, application, selected key, operation, target and confirmation. The SDK verifies the result. |
| `Applications`, `ApplicationsAt(issuer)`, `Manage { network, application, change }` | `Applications` with all entries in the requested scope or the affected entry. A manager with full inventory access receives the optional `review` on inspection. Changes are `Bind`, `Unbind`, `Use` or `Clear` and omit the review. |
| `List`, `Create`, `Import`, `Sign` | Manager-only `Keys`, `Installed` or `Signature` under named-key policy. |
| `Lock` | `Locked` when allowed, followed by agent exit. |

An ordinary client cannot supply its application identity. Denials use a generic operation error such as `{"Err":"agent denied connect"}` even for an unknown or unshared key. Disconnect, explicit close, idle expiry, lock or restart ends the handle. A switch or unbinding invalidates previous handles for that program in the selected scope immediately. A handle works only on its own connection. A session answer can cover matching requests on another connection from the same program in that scope. Idle handles leave the agent available to other clients. A remembered choice permits a fresh request after restart under the loaded policy. A disconnected or interrupted update can have committed, so inspect `tn program --network home show tn-app` and `tn persona list` before retrying.

## Disclosure

A signed link identifies a relationship and does not prove common ownership. Only the trusted terminal flags another locally controlled destination. The signer, relation and target address are already in the statement. No local label or binding goes into it. Separate identities offer pseudonymity between cooperating clients. A common network operator, recovery signer, payment source, transport metadata, repeated content or public relationship can link them.

## Backup and recovery

- Stop the agent and back up `vault.json` privately. It includes remembered bindings. Keep its passphrase separately. Preserve your network pins, policy, rotation intents and client preferences as well. To restore, place the saved vault in an empty private home with mode 0600, start `serve` and compare the public credentials with your trusted copies. A stale snapshot may restore previously removed access or lack the currently recognized key. Review the restored policy and bindings before running applications.
- Run `tn-agent passwd` while stopped to change the passphrase. This changes the vault encryption and leaves the signing keys untouched. Older backups still require their original passphrases. Without the passphrase or a usable backup, use the network's agreed recovery procedure. The agent has no reset or plaintext export command.
- Import a trusted private wallet with `tn identity import mira FILE`. The agent opens that file after confirmation. The file stays in place and retains its original protections. Import each additional key with `--key NAME`. Compare public credentials afterward. Never send a private wallet to a network operator.
- The [vault](../../runtime/tn-agent/src/vault.rs) uses libsodium [Argon2id](https://doc.libsodium.org/password_hashing/default_phf) with a random 16-byte salt, three passes and 64 MiB to derive a 32-byte key. Each save uses [authenticated encryption](https://doc.libsodium.org/secret-key_cryptography/secretbox) with a fresh 24-byte nonce. The agent syncs the encrypted temporary file, renames it and syncs the directory. Authentication detects damage. It cannot detect restoration of a complete older snapshot.
- An unlocked process holds all local keys in memory. The implementation clears wallet seeds, passphrase buffers, serialized plaintext buffers and the derived key on normal drop. Copies can remain in memory, swap or dumps. The vault protects files at rest.
- `audit.jsonl` records time, known application path, operation, request fingerprint and decision. Only manager signing requests have a recorded fingerprint. It hashes the serialized request and can reveal repeats. Application handles, choices and binding details are omitted. The log omits passphrases, seeds, statement bodies and signatures. Unknown applications have a null path. The agent stops if it cannot record a decision and withholds the reply. An allow entry records approval. Check the vault after an interrupted update because persistence can fail after approval. A local operator can alter the log.

## Review signing decisions offline

The mandatory log also records a peer class. After the agent checks the executable against the pinned program, it identifies a sibling `tn` as `Cli`, a sibling `tn-app` as `Desktop` and another authenticated program as `Other`. An unknown peer has no class. For a signature or private collection request, `confirmation` is true when the agent obtained approval, false when the prompt failed or approval was withheld, and null when the prompt was never reached. A policy refusal can happen before any prompt. An adapter can fail after approval.

A trusted operator who already has the audit bytes can use [`agent::activity_from_audit`](../../src/agent/observations.rs) to make a bounded review without contacting the agent. Each decision stands alone. The review omits paths and request fingerprints, and cannot identify which desktop guest asked for a signature. An invalid line or an unknown operation leaves a gap. The original log stays in place.

The [SDK client](../../src/agent.rs) can opt into observations with `Agent::observed`, `AgentSigner::observed` or `Persona::observed`. The client knows which action used the connection. It records a sent request only after writing it and acknowledges a signature only after checking it against the requested statement and pinned credential. A missing or invalid reply leaves the outcome unknown. The agent's own approval alone cannot establish that the client received a signature or submitted a record.

The [independent client](../../tests/architecture/consumer/src/observations.rs) signs and discards one introduction, then opens a circuit and makes two calculator calls. The agent logs two signatures. Only the client knows which introduction it sent and how many replies arrived. In a separate trial the agent locks between calculator calls. The original signer fails a fresh check and cannot sign another introduction. The existing circuit still answers the second query. Likewise, when two editors ask the same executable for signatures concurrently, the host can record the editor for each result. The agent authenticates only the executable. A shared time or operation cannot identify the editor.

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

The manager-only `reader` operation can be scoped by identity, key, collection and service. It permits [an IDS grant for List, Subscribe or both](private-collections.md#give-a-separate-reader-access-to-ciphertext) or withdrawal of an exact signed grant. The prompt includes the reader GUID, IDS credential fingerprint, owner, collection, direct rights and inclusive expiry. The agent derives the grant scope and checks the prior signature for withdrawal. Ordinary signing requests for arbitrary grants or withdrawals fail. The sibling manager has this rule by default. Explicit policies must opt in.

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

The typed `reader` operation also supports an [individual item grant](invitations.md#share-fridays-note-with-a-separate-reader). For an item the only right is Read. For a collection the manager must specify List, Subscribe or both. The agent derives the exact scope and checks the original signed grant on withdrawal. A typed enrollment claim requires the registration policy and binds the offer to a registration signed by the selected key.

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
