# Archive service

The [Archive service](../../services/archive) retains encrypted blocks and delivers them to authorized readers. A Trust Network can operate without an archive.

This guide covers delivery grants, block retrieval and custody transfer under the experimental [`content-archive/1` profile](../../crates/trust-protocol/src/profiles.rs). It describes the behavior the Rust and Python implementations share.

## Reading encrypted blocks

Mira owns a retained inventory. She authorizes Jo to fetch its ciphertext from a particular host. The parties select that host's credential and circuit endpoint out of band. The client's original private share contains a root address and a decryption key. Only ciphertext and public inventory information cross the custody boundary.

## Authority and ordering

The [permission vocabulary](../protocols/authorization.md) for `content-archive/1` scopes the commands `GrantDelivery`, `RevokeDelivery`, `ReadBlock`, `ReadBlockMeasured` and `AuditBlock` to a `Root` reference. All three block commands spend delivery allowance. The host accepts the delivery terms below from the authenticated owner.

* A host accepts a delivery grant on a Command circuit authenticated as the inventory owner's GUID. It records the reader GUID, inventory root, purpose, inclusive Unix-seconds expiry, byte allowance and grant reference. A grant ends by the host's retention deadline. The holder identifies its own inventory and owner. A permit at a different host conveys no delivery rights here.
* Credentials authenticate an actor at circuit establishment. A new credential recognized for the same GUID can exercise its existing delivery grant. Circuit admission is independently required. The function purchasing profile separately binds a delegate credential. These are two profile choices.
* The active grant is indexed by root, reader and purpose. Submitting the same active terms and reference recovers the original decision and preserves spent bytes. A new reference can replace the grant. Replaying a retired reference fails. Revoking the exact active grant disables it. Repeating an old withdrawal leaves a later grant intact.
* For each read, authenticate the circuit and require a Command to the archive. Derive the actor from the session. Select its live grant for the command’s purpose, check membership of the requested address, verify the SHA-256 of the stored ciphertext, and check remaining allowance. All addresses, including the encrypted root manifest, consume their actual ciphertext length.
* A successful dispatch commits one local event and its debit together before the reply. Reads and withdrawals have a single order at the archive. A withdrawal that commits first prevents the dispatch. A previously committed reply can still arrive after withdrawal. Two callers competing for the last block can receive at most one funded dispatch.
* This profile charges **per committed dispatch**. A request after a lost reply is another dispatch and needs another allowance. A denial spends zero. The host retains a dispatch record. The reader can compare delivered bytes with the agreed digest. A dispatch record alone establishes no successful pickup. Clearing requires the reader's separate signed observation.

## Wire contract

Each packet has a four-byte unsigned big-endian payload length, then 1 through 1,048,576 payload bytes. One circuit runs on a duplex byte stream until EOF. JSON uses UTF-8, compact separators, decimal unsigned integers and byte arrays of JSON integers. GUIDs contain 16 bytes, SHA-256 addresses and keys 32 bytes. All fields listed below are in signing order. Receivers reconstruct typed fields in that order before verifying.

A credential is `{id,key}`. A signed value is `{issuer,body,signature}`. Its Ed25519 signing input is the JSON array `["trust-internet-lab/1",schema,issuer,body]`. Its reference is SHA-256 of the compact signed value including its signature.

1. The client sends a signed `ncs/connect/1` body `{profile,network,service,recipient}`. The profile string is `trust-internet/circuit-json-secretbox/1`. Service is the pinned archive credential. Recipient is a fresh libsodium crypto_box public key. The host recognizes the network, its own credential and the actor's current public credential and connect permission.
2. Success is `{"Ok":signedWelcome}`. The service signs `ncs/established/1` with body `{request,circuit,sealed_key}`. Request references that signed introduction. Circuit is a fresh GUID. The fresh 32-byte session key is sealed to recipient with crypto_box_seal. A rejected introduction may return `{"Err":"reason"}`.
3. Each following packet is a fresh 24-byte nonce followed by crypto_secretbox_easy ciphertext of `{circuit,sequence,pattern,reply,body}`. Sequence starts at 1 and increments by one. Requests use pattern `Command` and reply `false`. Responses echo circuit, sequence and pattern, set reply to true and carry `{"Ok":value}` or `{"Err":"reason"}`. An invalid frame ends the session.
4. Read with `{"ReadBlock":{"root":address,"address":address}}`. Success returns the ciphertext byte array. The optional experiment operation `ReadBlockMeasured` takes the same fields and returns `{block,events_read,events_written}`. These count archive domain event records decoded and appended for that dispatch, excluding identity/circuit setup, index lookups and physical database pages.
5. The owner sends `{"GrantDelivery":grant}` for a JSON null success or `{"RevokeDelivery":grant}` for a [signed withdrawal receipt](../protocols/authorization.md#deliver-a-withdrawal). The archive requires the exact issued terms, including on retry. For the receipt's `grant`, take SHA-256 of the compact UTF-8 JSON object in the field order below, encoding a missing reference as `null`. Grant fields are `{reference,root,reader,purpose,through,byte_limit}`. Use a fresh GUID reference for each issuance. A `null` reference counts as one distinct value per root, reader and purpose. Replacing or revoking it prevents its reuse for that combination. Purpose is `Retrieval` or `Audit`. The public ReadBlock operation always consumes Retrieval.

## Audit a selected inventory

`{"AuditBlock":{"root":address,"address":address}}` spends the authenticated auditor's `Audit` grant on the selected root. The same membership, expiry, digest and debit checks apply as for `ReadBlock`. The archive refuses a retrieval request funded only for audit. Both [Rust and SQLite](../../features/services/archive_interop.feature) check the two allowances separately.

In the [Trust Share example](../../applications/trust-share/README.md#audit-without-the-private-ticket), Mira files a `cas/retention/1` receipt in `Collection::named(mira, "cas/inventories/1")` under the digest of the signed envelope. Reading the filing requires an IDS grant. Each ciphertext sample requires an archive grant. A file copy needs no IDS grant. Neither source contains the decryption key. Public metadata still reveals the owner, size, block addresses and retention term.

The [audit client](../../applications/trust-share/src/inventory.rs) checks the archive signature against its trusted attachment. For IDS input it first verifies the holder's signature, address and acceptance evidence, then checks that the enclosed receipt matches the selected digest and owner. It samples distinct block addresses without replacement and signs its observations under `cas/audit-sample/1`. The deadline is an inclusive Unix second within retention. A late or missing reply can still consume bytes. The signature identifies the observer. A matching sample covers only the chosen blocks.

## Independent custody

The custody transfer package is JSON `{inventory,blocks}`, where inventory is the source host’s signed `cas/retention/1` statement and blocks is an array of ciphertext byte arrays. Inventory fields are `{owner,root,blocks,bytes,through}`. The addresses are unique and sorted lexicographically by byte. Verify the source against an independently selected public credential. Check every hash, root membership, exact inventory and byte count before accepting. A new custodian chooses its own term and issues its own signed receipt. Transfer no reader grants or private share keys. The reader verifies the second receipt against its separate host pin and the original ticket inventory, then verifies every returned block and the reconstructed file.

## Run the conformance kit

The Rust archive resolves credentials through the [lab directory](directory.md), then consults NCS for permission to open a circuit. The Python archive operator pins a credential for each GUID allowed to connect to this service. Each host makes its own delivery decision after admission. In the rotation test the identity authority or local operator replaces the reader key. The next introduction requires the new credential, and the original reader GUID still holds the grant. The test covers fresh introductions. [Admission and continuity](../../features/services/archive_interop.feature) · [Signed introduction and inventory examples with reference digests](../../interop/vectors.json)

Provision Python 3 with sqlite3, the system libsodium library, and a release build of the Rust CLI. The two endpoints and clients communicate over pipes. The Python host uses its own signing wallet, SQLite database and implementation of the wire protocol. The kit exercises both implementations with the same public operations.

```sh
cargo build --release --locked
lab=$(mktemp -d)
python3 interop/experiment.py setup --directory "$lab"
wallets="$lab/village/wallets"
for host in rust sqlite; do
  for case in race withdraw lost scope bounds; do
    python3 interop/conformance.py "$case" "$lab/$host.route" \
      "$wallets/mira.json" "$wallets/reader.json" "$wallets/observer.json"
  done
done
```

A route is trusted local JSON with four fields. `command` is the argument vector for a process exposing the duplex stream, `network` the network GUID, `host` the pinned provider credential and `retention` the signed agreement. Select the executable and pin locally. To test another host, install the same ciphertext package, obtain its signed receipt and substitute its route file in the loop. The conformance driver uses participant wallets and public protocol operations. Each case issues a fresh grant and spends real allowance in the fixture. The file exit demonstration uses a separate, newly initialized directory. [File exit walkthrough](../../README.md#change-archive-hosts)

The operator commands for the Python host are `init ATTACHMENT`, `pin PUBLIC_CREDENTIAL`, `retain PACKAGE SOURCE_PIN THROUGH` and `rebuild`, each following `python3 interop/archive.py HOST_DIRECTORY`. The last operation reconstructs inventory membership, active grants and spent bytes from the host's ordered events inside one transaction. Peer pins and ciphertext blobs persist separately. To administer a live grant over the circuit, the owner can save the exact terms and withdraw them later.

```sh
python3 interop/control.py "$lab/sqlite.route" "$wallets/mira.json" \
  grant "$lab/reader.pin" 65576 > "$lab/grant.json"
python3 interop/control.py "$lab/sqlite.route" "$wallets/mira.json" revoke "$lab/grant.json"
```

## Cost of a verified pickup

One release-build run on x86-64 Linux used the same 196,625-byte source, encrypted inventory, reader and grant size on both hosts. Each transfer fetched the root manifest and four content blocks, charged 197,327 ciphertext bytes, and appended five archive dispatch events. Every run verified the reconstructed plaintext digest and the harness compared the output with the source file. The root manifest contains JSON addresses, so fresh encryption can vary its encoded length between benchmark invocations.

| Host | Circuits per file | History records decoded per transfer, trials 1–3 | Median verified time | Range |
| --- | ---: | --- | ---: | ---: |
| Rust, reuse | 1 | 90, 180, 210 | 17.9 ms | 16.7–18.7 ms |
| Rust, fresh per block | 5 | 120, 150, 240 | 27.7 ms | 26.9–28.8 ms |
| Python/SQLite, reuse | 1 | 0, 0, 0 | 67.3 ms | 65.0–67.6 ms |
| Python/SQLite, fresh per block | 5 | 0, 0, 0 | 287.6 ms | 267.8–292.7 ms |

The timer covers local process launch, circuit setup, block calls, decryption and plaintext verification. Ticket and retention verification, final output writes and settlement are outside it. Each trial alternates which circuit mode goes first. The Rust stream grows through the experiment because every dispatch appends to it. SQLite reads indexed grant and inventory projections and updates them in the same transaction as each dispatch event. Its zero counts refer specifically to decoded historical domain events. The three trials characterize these local executables and include Python interpreter startup. [Individual measurements](../../interop/measurements.csv) · [Benchmark driver](../../interop/experiment.py)

```sh
python3 interop/experiment.py benchmark --binary target/release/trust-share --runs 3
```

The [archive history control](../applications/kerux-hardening.md#measure-playback-under-delay) measures replay cost with a fixed payload. A reader can spend its last allowance on a lost reply. The archive counts the dispatch even when the reader lacks the bytes to sign a pickup.
