# Keep participant keys in tn-agent

On Linux, [tn](tn.md) and other [SDK clients](../../src/agent.rs) can ask an agent to sign a statement. The application sees the public credential, the statement it supplied and the signature. The agent holds the signing seed or calls a configured external signer. The network still recognizes **one credential per identity per network**. Running several applications adds no credentials to the directory.

## Start and stop

Follow the [Linux setup](../../README.md#build-and-test-on-linux). In one terminal, from the repository root, run the following. Use a fresh private directory for this example.

```sh
cargo build --locked --offline -p tn -p tn-agent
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

Locking exits the foreground process. With the agent stopped, requests fail. To unlock, run `tn-agent serve` again. Use `tn-agent serve --idle-seconds 300` for five minutes of inactivity. The default is 900 seconds. Only successful signatures and key installations reset the timer. The agent handles one request at a time. A confirmation and any adapter call share the shorter of two minutes or the remaining idle time. A lock request waits behind the current request. Press Ctrl-C in the foreground agent to stop immediately. A stopped process may leave a socket behind. The next agent clears it under the vault lock.

Both commands choose `--home`, then `TN_HOME`, then `~/.tn`. Set `TN_AGENT_SOCKET` for a client using a different home, for example `export TN_AGENT_SOCKET="$HOME/.tn-example/agent.sock"`. Keep the socket path short enough for Linux Unix sockets. Use a trusted path and account. The agent requires an owner-only directory and creates files and its socket with mode 0600.

## What approval means

The default policy accepts only the sibling `tn` executable. It permits public listings, locking and circuit introductions to any target without a prompt. It always asks before creating or importing a key, registering an identity, signing either side of a rotation, signing an IDS record or schema, or attesting an audit. Other statement types are refused. For every sign request the agent reconstructs the typed statement, checks its canonical encoding and applies the policy to its actual fields. A prompt shows the key, target details and a SHA-256 request fingerprint. A record prompt includes its address, revision, schema, link count, content digest and whether it removes the item. Inspect the intended contents in your application before you approve. The prompt summarizes the statement.

**A circuit carries authority.** A client with `connect` can ask the service to perform any operation the service permits that identity on the circuit. For example, defining a collection uses the existing authenticated channel. Limiting record signatures cannot prevent a definition change. An archive may debit an allowance before asking the auditor to sign a report. Refusing the report cannot undo delivery. Locking stops new signatures. It leaves existing circuits and previously issued statements in place. For narrower access, authorize a distinct delegate at the service.

## Specify applications and targets

Stop the agent before switching policy. This example permits inspection of Mira's public keys, locking and confirmed circuit openings. From the repository root in the agent terminal, with the same `TN_HOME`, run the following.

```sh
python3 - "$TN_HOME/policy.json" <<'PY'
import json, pathlib, sys
app = {"program": str(pathlib.Path("target/debug/tn").resolve()),
       "confirm_connect": True,
       "allow": [{"operation": "list", "scope": {"identity": "mira"}},
                 {"operation": "lock"},
                 {"operation": "connect", "scope": {"identity": "mira"}}]}
pathlib.Path(sys.argv[1]).write_text(json.dumps({"applications": [app]}))
PY
target/debug/tn-agent serve --policy "$TN_HOME/policy.json"
```

In the client terminal `"$tn" key list mira` succeeds. `"$tn" identity create jo` is refused without prompting. Lock and restart with the default policy to follow the complete participant guide.

The JSON replaces the default. Use one entry per absolute executable path. Each entry's `allow` array combines rules by **or**. The fields in one `scope` combine by **and**. Omitted constraints are unrestricted. A requested constraint must be present in the statement or key selection. Use lowercase hyphenated GUIDs, case-sensitive local names and exact versioned schema names.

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

## Backup and recovery

- Stop the agent and back up `vault.json` privately. Keep its passphrase separately. Preserve your network pins, policy, rotation intents and client preferences as well. To restore, place the saved vault in an empty private home with mode 0600, start `serve` and compare the public credentials with your trusted copies. A stale snapshot may lack the currently recognized key.
- Run `tn-agent passwd` while stopped to change the passphrase. This changes the vault encryption and leaves the signing keys untouched. Older backups still require their original passphrases. Without the passphrase or a usable backup, use the network's agreed recovery procedure. The agent has no reset or plaintext export command.
- Import a trusted private wallet with `tn identity import mira FILE`. The agent opens that file after confirmation. The file stays in place and retains its original protections. Import each additional key with `--key NAME`. Compare public credentials afterward. Never send a private wallet to a network operator.
- The [vault](../../tools/tn-agent/src/vault.rs) uses libsodium [Argon2id](https://doc.libsodium.org/password_hashing/default_phf) with a random 16-byte salt, three passes and 64 MiB to derive a 32-byte key. Each save uses [authenticated encryption](https://doc.libsodium.org/secret-key_cryptography/secretbox) with a fresh 24-byte nonce. The agent syncs the encrypted temporary file, renames it and syncs the directory. Authentication detects damage. It cannot detect restoration of a complete older snapshot.
- An unlocked process holds all local keys in memory. The implementation clears wallet seeds, passphrase buffers, serialized plaintext buffers and the derived key on normal drop. Copies can remain in memory, swap or dumps. The vault protects files at rest.
- `audit.jsonl` records time, known application path, operation, request fingerprint and decision. The fingerprint hashes the serialized request. It can reveal repeated requests. The log omits passphrases, seeds, statement bodies and signatures. Unknown applications have a null path. The agent stops if it cannot record a decision and withholds the reply. Check installed keys after an interrupted creation. A local operator can alter the log.

## External signers

An optional top-level `external` array in the policy binds names to public credentials and operator-selected executables. To use an existing device-backed Mira credential, add an object shaped like this using the real public credential from your trusted attachment.

```python
policy["external"] = [{
    "key": {"identity": "mira", "name": "initial", "credential": pins["mira"]},
    "program": "/opt/tn/device-adapter",
    "args": ["--slot", "2"]
}]
```

Start with an initialized vault even for external-only use. Names must be unique across local and external keys. Define `initial` first. All keys for that name share its identity GUID. The application gets the same SDK handle and approval rules either way.

The agent starts the program directly for each approved signature. It supplies the [exact signing bytes](../../crates/trust-crypto/src/lib.rs) on stdin through EOF, the compact JSON array `["trust-internet-lab/1",schema,issuer,body]`. Sign those bytes as received with Ed25519. Write exactly 64 binary signature bytes to stdout and exit successfully. Keep device authentication or remote transport inside the adapter. The agent verifies the signature against the pinned credential and statement. The SDK checks again. There is no fallback to another key. Back up and recover device or remote keys with their custodian. The vault contains no copy.

Run `tests/architecture/verify.sh` for the [separate SDK client](../../tests/architecture/consumer/), a process adapter using disposable keys, wrong-key refusal, policy limits, damaged storage, lock and expiry checks.
