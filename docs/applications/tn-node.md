# Operate a personal Trust Network

Follow the [local quickstart](../../GETTING_STARTED.md#start-a-personal-network) to run a network and save Mira's note. For a smaller build after [setup](../../GETTING_STARTED.md#build-on-linux), run `cargo build --locked --offline -p tn -p tn-agent -p tn-node`. Keep those three executables together in a trusted directory. The client starts siblings by absolute path. Use one Linux account you control and a short, private, stable home on encrypted storage. The longest control socket path, including `/operator/directory/apply`, must fit in 107 bytes.

## Who decides

Use the [administrator’s guide to identity, groups and access](../guides/administration.md) to investigate a refusal, change a class roster or handle a disputed network GUID.

1. The account operator runs `tn init --network home`. The [agent](signing-agent.md) prompts for a new vault passphrase unless a vault already exists. The operator generates independent network and storage credentials and the client pins the directory as `home`. The installation has no participant identity yet.
2. Run `tn start` in the operator terminal. The foreground process runs the [directory](../services/directory.md) and circuit authority under the same credential. A separate [identity data service](../services/identity.md) (IDS) process registers its signed profile and endpoint at the IRS and looks up assignments there. It publishes the optional detailed statement in its public collection. The operator needs no participant passphrase. `tn status` checks the directory credential and signed IDS route when the node holds the lock.
3. Run `tn-agent serve` in the participant's trusted terminal. Create a persona from a third terminal. For `tn network enroll personal --network home`, compare the network GUID and key fingerprint shown by the client with the recovery signer in the agent prompt. Approving lets the network operator authorize replacement of this persona's lost key on this network. Decline if those terms are unsuitable. The operator must separately approve the exact subject, key and circuits to the directory and IDS. These permissions let the subject reach each service. Each service still enforces access.
4. Select the [participant context](tn.md#choose-a-persona). For `tn collection create notes --schema personal/note/1`, the operator checks the subject, collection ID and destination IDS. The owner defines the assigned collection over an authenticated circuit. The operator sees IDs in the request. The IDS sees the definition, note contents and history. Other readers need separate authority.

Type `yes` for a decision you accept. Enter declines it. A console timeout also refuses the request. The `--console-stdin` switch on init and start is for a trusted supervisor using a private pipe with disposable credentials. Never pipe blanket approvals to either console.

Use `tn start --revision-limit 100` to limit the local IDS to 100 accepted revisions per collection for this run. The permitted range is 1–1,024, default 1,024. Only new submissions count against the remaining space. Existing history, including removals, counts toward the total and stays readable. Lowering a limit cannot truncate a journal. Use [verified rollover](private-collections.md#roll-over-a-collection) to start a fresh history.

## Create another network

Mira already has `personal@home` and a running `tn-agent serve`. On the machine where she wants the operator to run, choose a new local network name, an unused founder persona and a short private directory on a stable volume. For example, set `TN_HOME` in each of Mira's terminals and run

```sh
tn network create workshop --founder mira-class --at "$TN_HOME/nodes" \
    --invite jo --invite lee
tn network status workshop
tn network start workshop
```

The first command starts a temporary operator. Check the new subject and the registration's recovery signer at the agent console. At the terminal running `create`, check the enrollment and initial directory and IDS circuits. Approve each offer separately. Press Enter to refuse. Completed work remains in place. The command stops its temporary services on exit. The last command above starts the workshop in the foreground for participants. For a [private channel](channels.md), use `tn network start workshop --records` in its place. Copy the Directory GUID from the ready message.

The default parent is `$TN_HOME/nodes`. The operator gets `workshop/operator` under that parent. Include `/workshop/operator/directory/apply` in the 107-byte socket limit. Keep the entire operator directory, the participant home and the agent vault private and backed up. The network and IDS use their own credentials. The founder uses a new local GUID and key. The selected context stays at Home.

In another terminal, check both contexts or choose the workshop explicitly.

```sh
tn whoami
tn --context mira-class@workshop collections
tn persona use mira-class --network workshop
```

Give Jo and Lee their own [invitation files](invitations.md#join-a-local-workshop) and compare each fingerprint separately. The files name a local endpoint. The exercise uses three installations with IPC access under one trusted OS account. The offer labels stay local. Verify who is applying at redemption. Enrollment grants no group seat. A group administrator makes that decision separately.

After interruption, check `tn network status workshop` and repeat the original create command with the same names, labels and directory. A running operator keeps its own approval console and stays running. A completed retry shows the original offers, including used ones. A refused or uncertain publication retains its original one-hour deadline. For a new offer use `tn network invite workshop --once --out fresh.json` while the workshop runs.

Use `tn network stop workshop` to stop the workshop independently. The original `tn start`, `tn status` and `tn stop` still operate Home. To run a second personal network for one person, omit invitations, for example `tn network create solo --founder only` followed by `tn network start solo`. See [what each installation costs](../experiments/workshop-setup.md).

## Suspend a local identity

Suppose Jo already has a direct reading grant as well as a class seat. Removing the seat leaves his own grant in force. To stop Jo acting anywhere in this network, set `TN_HOME` to this installation and `JO` to his local subject GUID. With the node running, inspect the current revision from another operator terminal. The example assumes a first change from revision zero.

```sh
tn-node --home "$TN_HOME/operator" subject "$JO"
tn-node --home "$TN_HOME/operator" subject "$JO" suspend 1
```

Check the network, subject, requested state and revision on the running operator console before approving. Jo’s next ordinary operation or introduction will fail under the [admission cutoff](../services/directory.md#freshness-and-history). His signatures and assignments stay available. Neither a new enrollment attempt nor a key rotation can restore access.

Before reinstatement, inspect `local_ids_grants` in the status output. It lists unexpired direct grants in local IDS collections, including contributions. Each row shows owner, collection, grant digest, profile, scope, permissions and expiry. This review reads one collection at a time. Check group membership, other providers and circuit permissions separately. Rights that survive their own checks can resume. Withdraw unwanted grants before restoring access.

Use `tn-node --home "$TN_HOME/operator" subject "$JO" reinstate 2` to lift that suspension. For permanent exclusion instead, use `expel 2`. An expelled GUID stays reserved. A different GUID requires a separate application. Consider who is applying before approving it.

Use the next status revision for each new instruction. If a reply goes missing, retry the original command and revision. The signed `receipt` reports that particular decision. The separate `status` and `revision` fields describe the latest local observation. The operator protects the network authority and its own primary IDS from this control.

## Use a stable IDS destination

For a fresh installation use `tn init --network home --routed` to put a `tn-route/1` GUID in IDS placements and service registration. The trusted local attachment maps it to the private data FIFO for exactly that IDS credential and profile. Use the same enrollment, context, note and restart commands as above. After saving the IDS as `desk`, `tn service show desk --refresh` shows the published destination. Changing an existing assignment requires the normal handoff.

This switch affects placement only. It opens no IP sockets. The ordinary operator console, health check, agent and recovery remain local. Keep the installation's `local_routes` entries private. A local invitation with only the directory path cannot supply this mapping to a new installation. The [offline exercise](../../experiments/network/local.py) creates both kinds of operator, restarts each and verifies the original note with its signature and receipt.

## Serve one reader on a private LAN

Use a fresh routed installation with the [reader's verified peer file](invitations.md#prepare-the-laptop). The example assumes `TN_HOME` is set in all operator terminals. Choose a private directory for the files and replace the addresses and device if necessary. While the node is stopped run

```sh
umask 077
tn init --network home --routed
python3 - <<'PY'
import json
with open("peer.json") as peer, open("link.json", "x") as policy:
    json.dump({"device": "alt0", "bind": {"directory": "10.77.3.2:44443",
                                          "storage": "10.77.3.2:44444"},
               "peer": json.load(peer)}, policy)
PY
tn-node --home "$TN_HOME/operator" contacts --link-policy link.json --seconds 3600 > contact.json
tn start --link-policy link.json
```

Keep `link.json` private with mode 0600. It authorizes one neighbor by address, port and certificate. The directory and IDS each create a hop key and a service key in their own private `transport.json`. The signed publication contains the host's two addresses and public bindings. The default lifetime is one hour. [Invite the reader](invitations.md#prepare-the-host) from a second terminal. Verify the applicant's key and recovery terms before approving a claim. Enrollment gives no service permissions.

Use the same policy on restart. To renew a contact stop the operator, repeat `contacts`, restart and issue a new invitation. Plain `tn start` leaves both UDP ports closed. The stop socket, health checks, agent, service registration, provider callbacks and all operator decisions remain local. Remote access covers selected [reader operations](../architecture/transport.md#reader-attachment) on this operator's IRS and IDS. Standalone providers still use their local endpoints.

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

## Run a community desk

Use [a separate home and roster authority](communities.md#start-a-desk) for each club. The desk requires an online network and access to the current IDS for each program it opens. Its private journal contains the roster and program keys.

## Run a record directory

Use [tn-node directory](../services/record-directory.md#run-a-provider) to host signed records in a separate home. The service has its own credential and accepts optional peer GUIDs. The network console approves enrollment and circuit admission separately.

## Optional local services

Run `tn start --archive --records` to start a zero-price Archive and a general record Directory alongside the IRS and IDS. Each child has its own identity, home and endpoint. The readiness line includes their GUIDs. Enrolling a persona on this run offers circuit access to these local services on the operator console. Existing participants can ask for access through the [local operator interface](../../crates/trust-client/src/local_operator.rs). Use the same flags on restart. Plain `tn start` streams new IDS submissions directly. Existing links continue to name their supplier.

The local Archive reserves up to 1 GiB of distinct retained ciphertext. For an ordinary streamed submission the IDS operator packs a 256 KiB indexed layout, buys a year of retention, saves the receipts separately and selects a link before accepting the item. The IDS keeps its verified direct bytes as well. Inline records need no Archive. Choose `tn start --supplier GUID` for an independent Archive. Give the IDS and each intended buyer circuit access there. The IDS will refuse a priced quote. Neither the IDS nor a download advertises holdings.

If the Archive confirms retention but the IDS stops before accepting the item, [retry the same signed submission](../../features/services/item_data.feature) with the same supplier and layout. The [IDS operator](../../tools/tn-node/src/placement.rs) saves the deposit ID, inventory and deadline before requesting retention. The [Archive client](../../crates/trust-archive-client/src/lib.rs) checks each batch by its original agreement ID and verifies existing receipts. An expired plan stops the retry. Selecting another supplier or layout starts a separate deposit and leaves any earlier commitment in force.

For standalone operation use a separate owner-only home for each command. PIN is the absolute path to a public network attachment such as the participant home's `networks/home`. Approve service enrollment at the network console. Keep standard input open to run each process.

```sh
tn-node --home "$supplier" archive --network "$pin" --capacity 1073741824
tn-node --home "$records" directory --network "$pin"
tn-node --home "$supplier" advertise --hash "$hash" --directory "$directory_guid" --ttl 3600
tn-node --home "$supplier" advertise --hash "$hash" --directory "$directory_guid" --withdraw
```

Publishing requires a circuit from the supplier to each selected directory. Repeat `--directory` for several destinations. Add `--peer GUID` to the Directory command for [peered lookups](../services/record-directory.md).

The operator recovery archive includes verified local payloads from accepted IDS histories. An imported Archive-only backing needs an independent copy of its bytes before a complete local backup. Restoration serves the recovered bytes directly. Back up persona decryption keys separately. Keep the Archive home, credential, retained ciphertext, journals and the IDS customer's deposit receipts separately when continuing the original storage contracts. An IDS checkpoint alone supplies none of that evidence.

## Buy missing blocks

A standalone Archive serves local stock by default. To let X buy from Y, grant X circuit access to Y and the readers access to X. Start X with a policy file. Here `$upstream` is Y's registered GUID.

```sh
printf '{"upstreams":["%s"],"ttl":3600,"max_block_bytes":262144,"concurrency":4}\n' "$upstream" > distribution.json
tn-node --home "$supplier" archive --network "$pin" --distribution distribution.json
```

X can ask up to eight named suppliers about a requested hash. By default it accepts zero-price stock only. A reader who accepts [on-demand delivery](../services/archive.md#wire-contract) causes X to buy as itself and retain verified ciphertext for the configured number of seconds. Choose a lifetime of 1 to 31,536,000 seconds, a block limit of 1 to 262,144 bytes and 1 to 32 concurrent upstream operations. The physical Archive capacity still applies. If a block will not fit, release an optional holding first.

The operator admits up to 128 simultaneous circuits. A miss can wait up to 25 seconds for a concurrent fill, 10 seconds for an upstream slot and 45 seconds for upstream pipe operations per lookup or fill. The delivery quote must still be live at dispatch. Restart with the same home and policy to retry an interrupted purchase under the original upstream order while its quote remains live.

## Discover and advertise holdings

Give X access to the chosen [record Directory](../services/record-directory.md) and to suppliers it may use. Include the Directory GUID in `lookup` to disclose requested lookup keys there and allow X to approach the suppliers it finds. Include it in `publish` to offer automatically acquired holdings there. Each list accepts up to four GUIDs and defaults to empty. The two choices are independent. For example, use this policy for X, then set `upstreams` to `[]` on Z to rely entirely on discovery.

```sh
cat > distribution.json <<EOF
{
  "upstreams": ["$upstream"],
  "lookup": ["$directory_guid"],
  "publish": ["$directory_guid"],
  "cache_bytes": 67108864,
  "upstream_bytes_per_hour": 268435456,
  "upload_bytes_per_second": 2097152,
  "ttl": 3600,
  "max_block_bytes": 262144,
  "concurrency": 4
}
EOF
tn-node --home "$supplier" archive --network "$pin" --distribution distribution.json
```

The three optional byte limits apply to different decisions.

| Setting | What consumes the allowance |
| --- | --- |
| `cache_bytes` | Distinct live automatic holdings. Defaults to the physical capacity. Retention and manual cache entries still count toward physical capacity. |
| `upstream_bytes_per_hour` | Each automatic fetch attempt reserves its full block length before dispatch. An interrupted attempt counts even if the reply was lost. The allowance resets at the next UTC hour and survives restart. |
| `upload_bytes_per_second` | Delivery fragments across buyers in the current Unix second. The counter is local to the process. Set at least 131,072 bytes so a full fragment fits. Excess requests fail and can retry. |

Omitting a transfer or upload limit leaves that allowance uncapped. X checks at most four pages per Directory and considers up to sixteen distinct suppliers including the known ones. A partial answer can identify usable suppliers. Every candidate still needs a recognized credential and a matching stock quote. X chooses the cheapest eligible stock quote for each requested hash. For equal prices it favors successful deliveries, then lower delivery times, using up to 256 recent attempts in this process. If the Directory goes offline, known suppliers remain eligible.

While distribution is enabled the operator checks inventory and pending publications on each sweep. It pauses for one second between sweeps with tracker contexts and two seconds otherwise. An ordinary per-hash listing expires by the earlier of the automatic holding deadline and one day. The operator renews long holdings, retries unconfirmed records and withdraws unavailable or damaged inventory. Explicit eviction releases the cache entry even if withdrawal needs a retry. Omitting `--distribution` stops automatic purchasing and publication. Previously signed listings can still circulate until they expire. Use an explicit withdrawal to remove one sooner.

To opt in to [grouped discovery](../services/archive.md#grouped-discovery), add `"group_width": 32` or `"group_width": 64` to the policy object. A reader chooses the same width on its supplier pool. Omit this setting to refuse descriptions. Ordinary hash requests still work. The Archive accepts up to 256 descriptions per buyer, eight distinct group IDs per hash and 4,096 descriptions in total per UTC minute within one operator process. The quotas span circuits.

The Archive combines changes in each publication sweep. A grouped acquisition contributes only the verified positions it supplies. A group listing expires within 60 seconds and by the earliest advertised holding. The Archive withdraws empty masks. Buyers at one Archive reuse a lookup in the same disclosure context for at most 15 seconds, less for incomplete results and expiring records. When no mask covers an address they can still consult its individual listings. A plain reader needs a known supplier or a per-hash advertisement.

## Trade with independent credits

The [paid scenarios](../../tests/acceptance/archive_trade.rs) run the complete setup on local pipes. Use separate homes for the [custodian and clearer](../decisions/0041-archive-payment-evidence.md), each Archive and each customer. Prepare the service credentials before allocating credits.

```sh
tn-node --home bank service-key payment
tn-node --home claims service-key clearer
tn-node --home origin service-key archive
tn-node --home reseller service-key archive
```

Each output gives a `service` credential with byte arrays for `id` and `key`, and a printable `guid`. Use the public values to prepare the following JSON files. Keep the wallets private.

- In `opening.json`, set `clearer` to the clearer's credential. Set `credits` to an array of pairs, each containing one payer's ID byte array and a positive whole number of cooperative credits. Include the reseller and both readers. Opening credits issue once. Keep the file unchanged on restart.
- In each trading file set `pins` to an object with `custodian` and `clearer` credentials. Set `sale_price` to the seller's price per block. Only the seller's own credential can receive the payout. Use 3 for the origin and 2 for the reseller.
- Set `max_price` and `budget` to 0 on the origin and 3 on the reseller. Use an exclusive Unix second for `expires`, the last boundary for initiating purchases. The home pins the credit services and lifetime budget. Changing the time or earning income cannot reset that budget. Existing signed claims can still settle.

Run these services in separate terminals. Use the public network attachment for `$pin` and the bank's printable GUID for `$bank`. Configure `policy.json` as in [Buy missing blocks](#buy-missing-blocks), using the origin GUID.

```sh
tn-node --home bank ledger --network "$pin" --opening opening.json
tn-node --home claims clear --network "$pin" --custodian "$bank"
tn-node --home origin archive --network "$pin" --trade origin.json
tn-node --home reseller archive --network "$pin" --trade reseller.json --distribution policy.json
```

Admit each buyer to its seller and bank, each seller to the clearer and the clearer to the bank. For these [paid purchases](../services/archive.md#pay-for-delivery), the buyer selects the same credit services as the seller. Individual orders charge for each data block or manifest node. [Grouped orders](../services/archive.md#buy-a-range-a-whole-graph-or-a-seed-term) charge for distinct data blocks and include paths. A paid seed requires its own price and maximum term. Without `--distribution` a seller never buys missing stock. Without `--trade` an operator accepts only free upstream offers and charges zero.

Each `upstream/HASH/orders` journal records the selection, approval, verified claim and posting for a paid purchase. The operator stages the verified ciphertext beside it until installation. Retry the same hash after an interruption. The operator resumes the claim or checks the spending statement before replacing an expired order. An unpaid reservation remains unavailable until the claim window closes and the payer releases it. A missing seller can delay confirmation of a posting. Keep the original home for retries.

## Buy a seed term from the publishing IDS

Give the seller a trading file with `seed_price` in whole test credits and `max_term` in seconds. For example set them to 2 and 31536000 for a two-credit term of up to 365 days. Set `sale_price` to zero to serve the retained objects for free. A seller with a positive seed price limits ordinary new free storage agreements to 3,600 seconds. Renewal needs another explicit order. Advertising a retained root requires the [separate tracker policy](#run-a-local-tracker).

Admit the IDS service GUID to the seller and bank. Fund that GUID at the bank. Admit the seller to the clearer and the clearer to the bank. Use the [credit setup](#trade-with-independent-credits). The IDS operator pays from this service account. Submitting an item grants no spending authority.

Save the exact encrypted objects produced by `merkle::pack` or `merkle::join` in a private directory. Each filename is the lowercase hex digest of its stored bytes. Keep the publisher's reader material elsewhere. Prepare a private JSON order file with the following fields.

| Field | Value |
| --- | --- |
| `pin` | Exact IDS revision returned by `submit_data`, including item, schema, revision and signed record digest |
| `operation` | Fresh GUID encoded as an array of 16 octets |
| `seller` | Chosen Archive credential with `id` and `key` arrays |
| `pins` | Independently recognized `custodian` and `clearer` credentials |
| `ceiling` | Maximum test credits for this order |
| `deadline` | Exclusive Unix second for the order, at most 300 seconds from now |
| `through` | Exclusive end of retention, later than the deadline and within the seller's maximum term |

```sh
tn-node --home "$operator" seed --order order.json --objects "$objects"
```

The [command](../../tools/tn-node/src/seed.rs) verifies the accepted revision in the local IDS history, traverses the supplied graph and stages the distinct objects with the seller until the deadline. It checks the seller's signed inventory commitment before funding the term. It prints the pin, root, seller, exclusive end, inventory, credits and posting digest. Give the publisher the signed evidence in `$operator/seed-orders/<operation-guid>/verified` and `posted` through an approved channel. A signed order can disclose the buyer's credential, root, price and credit providers.

Repeat the identical command to recover a lost reply. Keep the order directory and credit records with the operator's private material. Reconcile pending reservations before issuing another order. A new term or seller needs a new operation. Restore direct IDS data with the [operator backup](../decisions/0038-operator-payload-recovery.md). Save a separate copy of the original encrypted objects for repair. Repacking the IDS bytes changes their root. Verify the new seller's inventory and term before retiring the old seller.

## Offer a cached block

The operator selects a known service hash. For a standalone Archive use the same supplier home as above. Choose one source per request. The first example buys at zero price from a selected upstream GUID. The second uses an explicitly selected installation's verified service cache. Neither opens a private workspace.

```sh
tn-node --home "$supplier" cache --hash "$hash" --source "$upstream" --max-bytes 262144 --ttl 3600
tn-node --home "$supplier" cache --hash "$hash" --host-cache "$TN_HOME/app-host" --ttl 3600
tn-node --home "$supplier" advertise --hash "$hash" --directory "$directory_guid" --ttl 3600
tn-node --home "$supplier" cache --hash "$hash" --evict
```

A per-hash lock coalesces concurrent fills. Each acquisition is limited to one block, with a default limit of 256 KiB. Upstream orders stay under the operator's home. Each downstream buyer makes its own order. The operator and Directory can correlate times, participants and hashes. Listings expire no later than the holding. Eviction withdraws recorded listings and releases opportunistic space. A live retention commitment can keep that hash available. Use the [trading policy](#trade-with-independent-credits) to price automatic resale.

## Run a local tracker

Use a separate home for each [tracker](../services/record-directory.md#local-tracking). Obtain the Archive GUIDs with `tn-node --home "$supplier" service-key archive`. Here X reads and publishes while Y publishes only. Both need network permission to connect to this service.

```sh
printf '{"readers":["%s"],"publishers":["%s","%s"],"concurrency":8,"retry_seconds":5}\n' "$x" "$x" "$y" > admission.json
tn-node --home "$tracker" tracker --network "$pin" --policy admission.json
```

The ready reply gives the tracker GUID. Set `concurrency` from 0 to 128 and `retry_seconds` from 1 to 60. Zero capacity declines all admitted work. An optional `busy_keys` array of scoped hex keys limits the refusal to those keys when other capacity remains. Tracker work has its own circuit limit and no waiting queue. It consumes no IDS worker.

Put the GUID as a quoted JSON string in the private IDS installation, alongside its wallet. For example, run `printf '"%s"\n' "$tracker_guid" > "$operator/ids/tracker.json"`. Removing that file stops hints on fresh reads. A busy tracker can supply a signed notice for `tracker-busy.json` in that directory. A fresh read never waits for tracker traffic.

Give X a distribution policy such as the following. The Archive needs permission to contact each seller as well as the tracker.

```sh
printf '{"upstreams":[],"trackers":[{"primary":"%s","lookup":true,"publish":true,"lease":60}],"group_width":32,"ttl":3600,"max_block_bytes":262144,"concurrency":4}\n' "$tracker_guid" > distribution.json
tn-node --home "$supplier" archive --network "$pin" --distribution distribution.json
```

Configure up to four contexts. Each entry approves lookup, publication or both. Use `lease` between 4 and 60 seconds. The default is 60 seconds. The operator renews when one third of the lease remains plus an offset of up to one eighth, derived from the key and supplier GUID. A short lease speeds up discovery after overload at the [cost of more idle traffic](../experiments/archive-trackers.md#renewal-cost-and-gaps). A verified purchase belongs to at most one context. A different hint on a later hit cannot add a listing. To provision Y's original stock, set `publish` and supply `hashes` as hex strings for the index and any individually advertised blocks. Use `groups` for ordered [Group](../../crates/trust-archive-contracts/src/group.rs) objects of the configured width. Only live, verified retention inventory qualifies. The operator can provision the same retained bytes explicitly in more than one context.

Set `"merkle":true` on a tracker entry to allow [root offers](../services/archive.md#discover-a-pinned-root). A cache needs `lookup` to discover sellers and `publish` to advertise its own tracked purchases. To advertise a retained seed, also set `roots` to an array of up to 64 lowercase hex root addresses in that entry. The supplier must hold the root itself. Leave child addresses out of `hashes` to avoid individually advertising them. A verified root can disclose the whole graph to a peer with access to the nodes.

### Choose a fallback

Add a `fallbacks` array of up to three distinct tracker GUID strings to a tracker entry. Each operator explicitly admits callers. Each Archive needs circuit access and the applicable lookup or publication permission at each destination. Distance alone gives no permission.

The Archive tries the preferred tracker first. It orders the fallbacks by XOR distance between the scoped lookup key and SHA-256 of the provider's lowercase hyphenated GUID, breaking ties by GUID. A lookup missing stock can revisit the previous working fallback first. A busy notice or bounded transport failure can advance the search. An admission denial, invalid signature or full key stops that route. A lookup at one destination reads up to four pages of 16 records with a 512 KiB limit on their serialized contents. Each tracker attempt has a three-second IPC deadline. Health probes from an Archive have two seconds. The outer 45-second acquisition deadline also applies. At most 16 distinct sellers enter stock selection. The same operator shares overload state between lookups and publications.

A signed busy reply opens the circuit immediately. Two consecutive transport failures open it for this operator alone. Service-wide overload suppresses every key. A scoped notice applies only to that key. At the retry deadline, one operator probe checks recovery. Further failures increase the wait up to 32 seconds plus jitter, respecting longer signed deadlines. A successful probe gradually restores normal traffic over five seconds. A mirror with an optional `predecessor` GUID can query that provider's health under its own identity while handling local requests. No timer generates idle probes.

The supplier commits each signed attempt before sending it. A lost acknowledgment leaves that revision available for retry. Coverage changes supersede older listings. Only live, verified holdings can renew and each listing ends by its earliest holding deadline. The mirrors start empty. A working supplier can be undiscoverable until it renews. Old tiers empty by expiry as normal service resumes.

### Choose a resource mask

Set the top-level distribution field `"resource": [32, true]` to accept [linked fragments](../services/archive.md#link-a-ciphertext-stream) with 32 presence bits and 32 complete bits. Use 64 for wider masks or false for presence alone. This setting is independent of `group_width`. To provision original data stock, add `segments` in that tracker entry with the same validated fragments used by the reader. Keep the root and all continuation hashes in `hashes`. A buyer and publisher must agree on the layout. The default omits linked descriptions.
