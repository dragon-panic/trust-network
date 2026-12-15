# Operate a personal Trust Network

Follow the [local quickstart](../../README.md#start-a-personal-network) to run a network and save Mira's note. For a smaller build after [setup](../../README.md#build-and-test-on-linux), run `cargo build --locked --offline -p tn -p tn-agent -p tn-node`. Keep those three executables together in a trusted directory. The client starts siblings by absolute path. Use one Linux account you control and a short, private, stable home on encrypted storage. The longest control socket path, including `/operator/directory/apply`, must fit in 107 bytes.

## Who decides

1. The account operator runs `tn init --network home`. The [agent](signing-agent.md) prompts for a new vault passphrase unless a vault already exists. The operator generates independent network and storage credentials and the client pins the directory as `home`. The installation has no participant identity yet.
2. Run `tn start` in the operator terminal. The foreground process runs the [directory](../services/directory.md) and circuit authority under the same credential. A separate [identity data service](../services/identity.md) (IDS) process registers its signed profile and endpoint at the IRS and looks up assignments there. It publishes the optional detailed statement in its public collection. The operator needs no participant passphrase. `tn status` checks the directory credential and signed IDS route when the node holds the lock.
3. Run `tn-agent serve` in the participant's trusted terminal. Create a persona from a third terminal. For `tn network enroll personal --network home`, compare the network GUID and key fingerprint shown by the client with the recovery signer in the agent prompt. Approving lets the network operator authorize replacement of this persona's lost key on this network. Decline if those terms are unsuitable. The operator must separately approve the exact subject, key and circuits to the directory and IDS. These permissions let the subject reach each service. Each service still enforces access.
4. Select the [participant context](tn.md#choose-a-persona). For `tn collection create notes --schema personal/note/1`, the operator checks the subject, collection ID and destination IDS. The owner defines the assigned collection over an authenticated circuit. The operator sees IDs in the request. The IDS sees the definition, note contents and history. Other readers need separate authority.

Type `yes` for a decision you accept. Enter declines it. A console timeout also refuses the request. The `--console-stdin` switch on init and start is for a trusted supervisor using a private pipe with disposable credentials. Never pipe blanket approvals to either console.

Use `tn start --revision-limit 100` to limit the local IDS to 100 accepted revisions per collection for this run. The permitted range is 1–1,024, default 1,024. Only new submissions count against the remaining space. Existing history, including removals, counts toward the total and stays readable. Lowering a limit cannot truncate a journal. Use [verified rollover](private-collections.md#roll-over-a-collection) to start a fresh history.

## Storage and restart

All paths are under `TN_HOME` (default `~/.tn`, overridable with `--home`).

| Path | Responsibility |
| --- | --- |
| `operator/network/` | Network authority wallet, IRS recognition, assignments and circuit decisions |
| `operator/ids/` | Independent storage wallet, definitions, records, receipts and access decisions |
| `operator/pins`, `operator/directory/`, `operator/data/` | Public pins and local IPC endpoints. The operator stop socket is separate at `operator/stop` |
| `networks/`, `contexts/`, `context`, `selections/`, `rotations/` | Participant attachments, preferences, choices and rotation intents |
| `vault.json`, `agent.sock` | Encrypted participant keys and local signing access |

The operator account can administer both services and stop the node. Wallets are owner-only files containing unencrypted service seeds. Protect the disk and backups accordingly. Anyone who controls this account can take these keys. The participant vault has its own encryption and unlock procedure. Never give anyone a service directory to attach. For another local participant, share just a copy of `operator/network/attachment.json` over a trusted channel. The named pipes require local access under the same trusted account. Separate homes here do not isolate hostile programs.

Stop activity, run `tn stop` and `tn agent lock`, then restart with `tn start` and `tn-agent serve`. A single operator lock prevents duplicate starts. If setup is interrupted, retry the same init command. It reuses staged keys in `.operator-init`, checks existing credentials and restores a missing local attachment. Investigate a pin conflict or missing wallet before proceeding. Never edit a signed location or reuse the home at a different path.

An interrupted enrollment can leave recognition committed before circuit permissions. Check the key and repeat with the same persona and network to request the permissions again. If definition fails after placement, repeat creation with the same name and definition. The name determines the collection ID. A new provider requires a [handoff](../services/identity.md#move-a-collection-and-reopen-it). Refresh with `tn collections` before using a new name. If a write loses its reply, check the record and reuse the exact contents and expected revision.

Before removing an installation, stop both consoles and preserve a consistent private copy of both service homes, pins, participant preferences and the [agent backup](signing-agent.md#backup-and-recovery). Keep the passphrase separately. Exclude temporary sockets and pipes. Keep one authoritative writer. A stale copy can omit removals or withdrawals. Follow [backup reconciliation](../services/identity.md#recover-from-a-backup) when the final state is uncertain. Remove the private directory only after confirming which identities and histories would be lost. Removing local data leaves any external registrations in place.

Run the [offline exercise](../../experiments/network/local.py) with the [IPC launcher](../../tests/sandbox/README.md) to verify a restart, including the original signature and receipt.

## Host a collection for another participant

Use `tn-node --home DIRECTORY host --network FILE` with an independent private directory and a trusted public network file. The host creates one IDS key, pins the network and requests enrollment with that network as recovery signer. Review the GUID, credential fingerprint and absolute endpoint on the network console. Reuse the same paths and key on restart. The operator needs no network wallet. End the process with EOF. Protect its owner-only unencrypted wallet and history as carefully as the initial IDS.

Follow the [handoff commands](private-collections.md#move-encrypted-history-to-another-ids). An enrollment, permission to open a circuit, permission to see a locator, a record grant and a change of assignment each require a separate decision. Temporary visibility for a replacement lasts until the network approves withdrawal. An interrupted import may need `tn-node --home DIRECTORY close-lookup PACKAGE`. The [IDS guide](../services/identity.md#move-a-collection-and-reopen-it) specifies the signed evidence and cutoff checks.

Use [circuit and visibility decisions](invitations.md#share-fridays-note-with-a-separate-reader) to admit a reader to a particular provider. Enrollment through an offer only records the credential and initial public descriptor placement. Another network can enroll the same participant independently. Neither operator needs to accept records from the other.

For [scoped federation](federation.md), review the source and recipient pins, subject, deadline and full evidence on the local console. Directory decisions persist in the subject stream. Keep the private delivery records under `TN_HOME/federation` for acknowledgments and retries.

## Retire a writer

Use the [recovery guide](recovery.md) while the agent and operator are stopped. The trusted agent invokes the sibling node to check both service identities and export the exact directory and storage cutoffs. No software key leaves either role without separate operator confirmation. The separate encrypted archive covers the entire local IDS and selected private states. A final export writes a durable retirement marker. Keep the fenced home private. Only resume from a [verified final cutoff](recovery.md#planned-retirement-and-continuity) at the original path after excluding every other writer. If that evidence is unavailable, [start a new authority](recovery.md#unplanned-loss).

## Run a record directory

Use [tn-node directory](../services/record-directory.md#run-a-provider) to host signed records in a separate home. The service has its own credential and accepts optional peer GUIDs. The network console approves enrollment and circuit admission separately.

## Optional local services

Run `tn start --archive --records` to start a zero-price Archive and a general record Directory alongside the IRS and IDS. Each child has its own identity, home and endpoint. The readiness line includes their GUIDs. Enrolling a persona on this run offers circuit access to these local services on the operator console. Existing participants can ask for access through the [local operator interface](../../crates/trust-client/src/local_operator.rs). Use the same flags on restart. Plain `tn start` streams new IDS submissions directly. Existing links continue to name their supplier.

The local Archive reserves up to 1 GiB of distinct retained ciphertext. For a streamed submission the IDS operator packs a 256 KiB indexed layout, buys a year of retention, saves the receipts separately and selects a link before accepting the item. A retry uses the saved inventory and agreement IDs. The IDS keeps its verified direct bytes as well. Inline records need no Archive. Choose `tn start --supplier GUID` for an independent Archive. Give the IDS and each intended buyer circuit access there. The IDS will refuse a priced quote. Neither the IDS nor a download advertises holdings.

For standalone operation use a separate owner-only home for each command. PIN is the absolute path to a public network attachment such as the participant home's `networks/home`. Approve service enrollment at the network console. Keep standard input open to run each process.

```sh
tn-node --home "$supplier" archive --network "$pin" --capacity 1073741824
tn-node --home "$records" directory --network "$pin"
tn-node --home "$supplier" advertise --hash "$hash" --directory "$directory_guid" --ttl 3600
tn-node --home "$supplier" advertise --hash "$hash" --directory "$directory_guid" --withdraw
```

Publishing requires a circuit from the supplier to each selected directory. Repeat `--directory` for several destinations. Add `--peer GUID` to the Directory command for [peered lookups](../services/record-directory.md).

The operator recovery archive includes verified local payloads from accepted IDS histories. An imported Archive-only backing needs an independent copy of its bytes before a complete local backup. Restoration serves the recovered bytes directly. Back up persona decryption keys separately. Keep the Archive home, credential, retained ciphertext, journals and the IDS customer's deposit receipts separately when continuing the original storage contracts. An IDS checkpoint alone supplies none of that evidence.

## Offer a cached block

The operator selects a known service hash. For a standalone Archive use the same supplier home as above. Choose one source per request. The first example buys at zero price from a selected upstream GUID. The second uses an explicitly selected installation's verified service cache. Neither opens a private workspace.

```sh
tn-node --home "$supplier" cache --hash "$hash" --source "$upstream" --max-bytes 262144 --ttl 3600
tn-node --home "$supplier" cache --hash "$hash" --host-cache "$TN_HOME/app-host" --ttl 3600
tn-node --home "$supplier" advertise --hash "$hash" --directory "$directory_guid" --ttl 3600
tn-node --home "$supplier" cache --hash "$hash" --evict
```

A per-hash lock coalesces concurrent fills. Each acquisition is limited to one block, with a default limit of 256 KiB. Upstream orders stay under the operator's home. Each downstream buyer makes its own order. The operator and Directory can correlate times, participants and hashes. Listings expire no later than the holding. Eviction withdraws recorded listings and releases opportunistic space. A live retention commitment can keep that hash available. Use the [paid household trial](../architecture/cas-swarm-walkthrough.md) for priced resale.
