# Use tn as a participant

[Start locally](../../GETTING_STARTED.md#start-a-personal-network) to create `personal@home` and verify a signed note. Run `tn init --network home` once, then keep the [operator](tn-node.md) and signing agent in separate terminals. Use `tn network enroll personal --network home` for operator approval. After selecting the persona, `tn collection create notes --schema personal/note/1` requests placement and defines the collection. Run `tn collections` to refresh names.

To host another network on the same machine, [create a workshop](tn-node.md#create-another-network). For a guest installation, [join with a fresh persona](invitations.md#join-a-local-workshop).

Use the [publication guide](publications.md) to introduce a work, release a public selection and follow other people’s journals privately.

On a new installation, [routed placement](tn-node.md#use-a-stable-ids-destination) makes the published storage endpoint a stable GUID. The operator keeps the local path in the installation. The same participant commands work with either form of placement.

## Read IDs and fingerprints

`tn init` and `tn status` show the network authority and its storage service (IDS) separately. Each ID is a full lowercase UUID. Use the **IDS ID** when a command asks for the storage service GUID. The endpoint belongs to the network directory.

The indented `Key SHA-256` line is the fingerprint of the public key for the ID immediately above it. Compare all 64 lowercase hexadecimal digits with a trusted source. The same convention applies to persona, enrollment, key, context and service summaries. A persona can keep its ID when its key changes. A descriptor digest identifies the signed service statement and can change independently of the key.

Use `tn -o json status` for scripts and `tn -o json identity show NAME` for a complete public credential. JSON preserves the original ID and key byte arrays. A fingerprint alone cannot verify a signature. Commands that produce exchange files, such as `tn network register`, `tn sign-schema` and `tn context export`, emit JSON even in text mode.

## Remember services and programs

`tn program` manages native client choices and signing access. Use [tn app](application-releases.md) for participant installations and [operator controls](portable-guest.md#install-another-editor) for starter packages.

Continue from [Mira's note](../../GETTING_STARTED.md#start-a-personal-network) with both consoles running. To choose the local IDS, [save it as desk](../../GETTING_STARTED.md#remember-your-storage-service). For any other provider, use `tn service add NAME GUID --profile PROFILE` with the specific service and versioned profile you intend to trust. The client verifies the signed [IRS registration](../services/directory.md#look-up-a-key-or-a-route) and saves the credential and profile. Add `--pin-descriptor` to also verify and save the digest of a detailed service statement in a public IDS collection. Refreshing that pin needs both services. An ordinary refresh verifies the current registration even when the provider is offline.

```sh
tn service list
tn service show desk --refresh
tn program remember tn
tn program default tn --schema personal/note/1
tn context show
tn service preview notes --schema personal/note/1
tn service preview notes --schema personal/note/1 --execute
```

The preview checks the default IDS against the current private assignment. It discloses the assignment request to the directory. The result identifies the persona, service, collection, required authority and cost. Only `--execute` opens the pinned collection and runs the built-in unmetered definition query. A different assigned provider, credential conflict or missing preferred program stops dispatch. The service checks actual permissions. The client never launches a favorite. Ordinary reads and writes continue to follow each collection's own assignment.

`tn context show` uses the local agent for policy and bindings. It shows the last explicit service refresh, if any. This observation can be stale. Use `tn service show desk` for a local view or add `--refresh` for a live check. The signed route can change while the pin remains valid. Investigate a changed credential or service statement before removing a pin. `tn service remove desk` clears its defaults. `tn program forget tn` clears the favorite and its defaults. Neither operation changes agent policy, a program's bindings or a service grant. Use `tn program list` to see installed policy.

### Export selected context preferences

`tn context export --include services,apps` emits JSON for this subject and pinned network. Treat it as private. Choose categories explicitly. The `tn/preferences/1` document has a subject GUID, issuer credential and a preferences object. It includes only the chosen categories.

| Category | Contents |
| --- | --- |
| `services` | Aliases, credentials, expected profiles, optional signed statement digests and service defaults |
| `apps` | Favorite native program names and intended schema defaults |
| `collections` | Default collection addresses by schema |
| `groups` | Named lists of collection addresses |
| `bookmarks` | Named resource addresses including any exact revision pins |

A bookmark or group can identify another participant. Review it before sharing. The export omits paths, sockets, key material, agent approvals and catalogs. It is unsigned and carries no authority to replace a trusted network. Rebuild names with `tn collections`. See [local storage changes](../architecture/migration.md#participant-agent-and-context-storage).

## Start with an existing network

For another Linux machine, follow the [private LAN invitation](invitations.md#join-over-a-private-lan). The laptop needs only `tn` and `tn-agent`. Keep `tn init` and `tn start` on the host.

Follow the [Linux setup](../../GETTING_STARTED.md#build-on-linux). Run these examples from the repository root. In the first terminal, initialize the [signing agent](signing-agent.md) once in a new private directory. Use `serve` alone on subsequent starts.

```sh
cargo build --locked --offline -p tn -p tn-agent
export TN_HOME="$HOME/.tn-example"
target/debug/tn-agent init
target/debug/tn-agent serve
```

Wait for `ready`. Use a second terminal for the client. Check each sensitive request in the first terminal and type `yes` there to approve it.

```sh
export TN_HOME="$HOME/.tn-example"
tn=target/debug/tn
"$tn" agent status
"$tn" identity create mira
"$tn" -o json identity show mira > "$TN_HOME/mira-public.json"
"$tn" identity list
"$tn" key list mira
```

If you already have a wallet, use `tn identity import mira FILE` in place of creation. The agent reads it after confirmation and leaves the original file alone. The first key is called `initial`. Import additional keys for that identity with `--key NAME` or generate one with `tn key create mira winter`. Local names use letters, digits, hyphens and underscores. You can share the exported public credential. Keep your passphrase and [vault backup](signing-agent.md#backup-and-recovery) private.

Use `--home`, `TN_HOME` or the default `~/.tn` for both processes. To end the session, run `tn agent lock`. The client needs an unlocked agent for identity and context operations.

## Attach and register

Use a [verified invitation](invitations.md) or a trusted operator file. Check the [connection method](../architecture/transport.md) and issuer with the operator. A missing adapter, offline endpoint or refusal leaves your selected context unchanged.

Obtain a trusted [operator attachment](../experiments/media-operators.md#wire-examples-for-the-operator-profile) and the agreed recovery signer's public credential. Set `ATTACHMENT` and `RECOVERY` to those files.

```sh
"$tn" network attach village "$ATTACHMENT"
"$tn" network list
"$tn" network register mira --network village --recovery "$RECOVERY" > "$TN_HOME/application.json"
"$tn" context use mira@village
"$tn" context list
```

Give the signed application to the [network operator for enrollment](../services/directory.md#enroll-one-subject). The operator decides registration and circuit access. The context list shows local combinations, including ones awaiting enrollment. After approval, `tn whoami` checks which local key the selected network recognizes. Override the selection for one command with `--context mira@village`. Use `-o json` for scripts.

## Choose a persona

A persona is a local name for one identity. A calendar can know you as one subject and a publisher as another. Creating a persona generates a fresh GUID and key. Both `tn persona` and `tn identity` use the same inventory, including imported wallets and configured external signers. A named replacement key keeps the GUID.

With the agent running and `village` attached, try the following in the client terminal.

```sh
"$tn" persona create personal
"$tn" persona create nightingale
"$tn" persona list
"$tn" persona show nightingale
"$tn" persona use nightingale --network village
"$tn" context list
"$tn" persona use personal --network village
"$tn" persona use nightingale -o json
```

The last command prints `"nightingale@village"`. Both `context use` and `persona use` remember the selected network for that persona. Use `--network` the first time, and again after checking a missing or changed pin. Restore a missing attachment first. A one-call `--context personal@village` leaves both selections alone. A browser shows its opening context in the prompt and keeps it even when a second terminal changes the default.

The client checks the subject GUID and network issuer credential before resuming. Those pins determine which catalog, bookmarks, groups and schema defaults it opens. Rotating a participant key keeps these preferences. Pointing `TN_AGENT_SOCKET` at a different vault with a different subject called `personal` cannot carry them over. See the [storage transition](../architecture/migration.md#participant-agent-and-context-storage) for existing homes.

Selecting a context does not enroll anyone. Repeat the [registration procedure](#attach-and-register) separately for each identity the network admits. Grants, balances, reputation, resources and recovery remain independent. Reusing a recovery credential can connect identities at the network. Check the recovery signer in the agent terminal before signing.

### Share a persona with a program

For a network client, include the attached network on each binding command. For example, after enrolling `personal` at Home and starting `tn-agent serve --desktop`, run `tn program --network home bind tn-app personal`. Check the result with `tn program --network home show tn-app`. Binding a different persona at Workshop leaves Home alone. The agent uses the issuer's GUID and public key, so two names for the same pin share a selection.

Omit `--network` for an SDK client that requests a selection without a network, such as the local signing exercise below. That choice has its own defaults and handles. A desktop opening a network always uses the pinned scope, even offline.

Use the [application policy example](signing-agent.md#specify-applications-and-targets) to configure a publisher. Start with an unbound publisher. If you followed the agent example through remembering Finch, run `"$tn" program unbind publisher finch` first. With the same vault and the policy running, approve each change in the agent terminal. Create a second pen name for the publisher.

```sh
"$tn" persona create lark
"$tn" program list
"$tn" program bind publisher nightingale
"$tn" program bind publisher lark
"$tn" program show publisher -o json
"$tn" program use publisher lark
"$tn" program unbind publisher lark
"$tn" program use publisher nightingale
"$tn" program use publisher --clear
"$tn" program unbind publisher nightingale
```

After the second bind, `active` is still `"nightingale"`. Removing the active persona or clearing the default yields `null`. Only an interactive program can then ask you to choose. Enter refuses. A switch or removal closes that program's earlier signing handles. It leaves the identities, your `tn` context, other programs, prior signatures and existing circuits intact. Service grants and withdrawals still follow each service's rules.

Run `"$tn" program show publisher` to [check current signing access](signing-agent.md#check-current-signing-access). A remembered persona can appear alongside zero active handles. The agent needs a new connection and key selection before it can report what the program can request. Only managers with unrestricted key inventory access see this review.

The publisher can correlate both pen names once you use them there. Two programs given the same identity see a common GUID. Even with separate identities, a shared payment source, recovery signer, network operator, transport metadata, repeated content or a public link can connect them. The agent, controlling terminal, management client and host account are trusted. Executable checks distinguish cooperating programs and cannot isolate hostile code running as you.

Run the [persona scenarios](../../features/applications/personas.feature) with disposable identities.

```sh
cargo test --locked --offline --test spec -- --input features/applications/personas.feature
```

## Manage a club roster

Use `tn community status DESK` to see your signed roles and deadline. The chair can inspect another seat and replace either or both roles with [a revision check](communities.md#start-a-desk).

## Rotate on one network

Resume the enrolled identity before rotating.

```sh
"$tn" persona use mira
"$tn" whoami
"$tn" key rotate --to winter
"$tn" whoami
"$tn" identity show mira --key winter
```

Use a fresh name to generate a replacement. An existing name selects that exact key. Approve the change first with the recognized key and then with its replacement. Keep both keys in the vault and refresh your backup. If the reply is lost, repeat the command with the same name. The client checks recognition before signing. It records the expected revision for this replacement in the private client directory, so replaying the command after a later rotation fails. Other networks still recognize their own choice until you rotate there. Use the [two-network scenario](../../features/applications/tn.feature) to exercise this with temporary operators.

```sh
cargo test --locked --offline --test spec -- --input features/applications/tn.feature
```

## Find your collections

Run `tn collections` to rediscover the selected identity's assignments. The client asks the IRS for addresses and each provider for the collection definition. Use `tn describe collection household` with a name from a successful refresh. You can always supply a collection GUID instead. For another owner use `OWNER_GUID/COLLECTION_GUID` with the required lookup, circuit and list permissions.

The reserved public collection shows as `descriptors`. A private assignment without a definition shows as `undefined`. An unresolved assignment or unavailable host produces partial output, an `incomplete` flag in JSON and exit status 2. Only a complete refresh replaces the context's name catalog. Duplicate names require explicit GUIDs. The client resolves the chosen address again before contacting its provider.

## Read and watch

Once you have collections named household and studio that accept `calendar/event/1`, try the following. Set `KEY` to a record's 64-digit key from the first listing.

```sh
"$tn" ls household
"$tn" ls household --all -o json
"$tn" get "household/$KEY" --schema calendar/event/1
"$tn" describe item "household/$KEY"
"$tn" query --schema calendar/event/1
"$tn" group scheduling household studio
"$tn" query --group scheduling --schema calendar/event/1
"$tn" default studio --schema calendar/event/1
"$tn" query --default --schema calendar/event/1
"$tn" watch household --key "$KEY" --once -o json
```

Use `ls --limit 1` through `--limit 6` and continue with `--after KEY` when the result has a next key. Each list page observes its own read snapshot. A schema query searches all pages of matching collections in the last complete catalog. Repeat `--in COLLECTION` to select sources explicitly. Groups and defaults persist per context. Only `--default` narrows a query to the default. An empty page is successful. A query reports errors by source and exits 2 for incomplete results. A failed single read exits 1. Diagnostics go to stderr.

`get` previews JSON or UTF-8 when possible. Use `--export NEW_FILE` for the exact bytes, including [streamed items](#submit-and-export-an-item-stream). `describe item` includes the signed record, original directory lookup and acceptance evidence. Use `OWNER_GUID/COLLECTION_GUID/KEY` to read a shared item directly.

A watch starts with one snapshot, then polls once a second and prints batches with changes. Use `--once` to exit after one snapshot or resumed batch. A notice-only grant returns a cursor without records. Use `--schema NAME` for a filtered collection or `--key KEY` for one item. Save the cursor after processing each JSON line and pass it to `--cursor` with the same context and target. Retrying a cursor can repeat notices. After expiry or a provider move, start without a cursor and reconcile the fresh snapshot. Access withdrawal stops the next unauthorized request.

### Limit a read to one item

Set `KEY` to the key of a plain inline note in your catalogued `notes` collection. Both commands use the same [service limits](../protocols/authorization.md#limit-a-local-read) on local and routed connections.

```sh
tn get --limited "notes/$KEY"
tn get --confined "notes/$KEY" -o json
```

The directory resolves one collection. The IDS permits only reads of the selected key on this circuit, even when you own the whole collection. The [agent task](../decisions/0078-runtime-tasks.md) can sign only those two restricted introductions. Each command releases its signing handle after opening the IDS circuit. A different key requires a fresh invocation. The commands accept collection names or GUIDs and reject file export. They fail if either service cannot confirm the limit.

`--limited` keeps the whole operation in the trusted CLI process. It could still contact the agent again. With `--confined`, the parent retains the channel and verifies the record. A [separate worker](../decisions/0076-confined-cli-read.md) receives a one-use reference, requests the read and renders the inline value. Presenting another reference ends the session before any IDS read. It receives no signing handle and cannot open a file or socket. It can send one result to the parent's stdout. Your shell controls where that output goes. A confinement failure ends the command.

You can withhold any of the three required operations by setting its field to `false` in `$TN_HOME/limited-get.json`. If present, the file must specify all three. The following policy refuses output and stops both commands before they contact the directory or signing agent.

```json
{"resolve_collection":true,"read_item":true,"write_stdout":false}
```

Without the file, choosing either mode allows all three operations for that invocation. This policy applies only to those two modes. Ordinary `tn get` and other applications retain their existing authority.

### Limit a listing, watch or save

Use `--limited` to require a [restricted opening](../protocols/authorization.md#open-a-restricted-circuit) for the collection lookup and another for the assigned IDS. Either service can refuse. The command then stops. These operations run in the trusted CLI process.

```sh
tn ls notes --limited --limit 1 --all
tn watch notes --limited --once -o json
tn watch notes --limited --key "$KEY" --bodies --once -o json
```

The listing uses the same `List` circuit across all pages. The CLI prints summaries, but the IDS sends record bodies. Schema and link filters narrow results within collection-wide authority.

The first watch requests only `CollectionChanged`. Expect a cursor and an empty `records` array even if the collection is full. With `--key`, the watch requests only `ItemChanged` for that key. Add `--bodies` to request `Read` for the item or `List` for the collection on a fresh snapshot. The CLI verifies the records and prints summaries.

Each poll opens a fresh restricted circuit for notices alone. A running limited watch keeps the original target and provider credential. To resume the collection watch in a new invocation, set `CURSOR` to its last processed cursor and run `tn watch notes --limited --cursor "$CURSOR" --once -o json`. The new invocation looks up the current assignment. A changed assignment invalidates the cursor. To request bodies again, start a new snapshot without `--cursor`.

To replace a plain note at revision 1, put the new bytes in `letter.txt` and run the following command.

```sh
tn put "notes/$KEY" letter.txt --limited --schema personal/note/1 --expected 1
```

The command requests only `Submit` for this key. That permission also covers a signed removal. Check the action, collection, key, revision, schema and content digest when the agent asks separately to sign this write.

The CLI uses the fixed inline encoding for `personal/note/1` and rejects links, streams and other schemas. A catalog name must match the GUID derived from that name. The IDS still checks the collection definition and revision. A collection requiring a portable document can refuse this plain value.

### Preview and withdraw an item grant

Use a note you own. Set `KEY` to its item key and `JO` to the GUID of a separately enrolled reader. The preview asks the network about both identities and the collection assignment. It can require agent approval for that lookup. It sends nothing to the IDS.

```sh
through=$(( $(date +%s) + 86400 ))
tn -o json access grant "notes/$KEY" "$JO" --through "$through" --preview
```

Check the network, owner, reader, provider and item. The right covers the current version at each read, including replacements through the deadline on the provider's clock. Jo can request the schema and any IDS parts of the item. He receives no collection list, further grant authority or decryption keys. Circuit admission and permission to look up the assignment remain separate operator decisions.

Set `REVIEW` to the returned `review` digest. Keep the same deadline. This checks the terms and credentials again before contacting the IDS. Check the separate grant prompt at the agent. Omitting both options requests the grant directly.

```sh
tn -o json access grant "notes/$KEY" "$JO" --through "$through" --review "$REVIEW"
tn access list
```

Keep the resulting `grant` digest as `GRANT`. A retry with identical terms reuses the signed grant. A different expiry can create another grant for that reader. To withdraw one grant, run the following commands.

```sh
tn access withdraw "$GRANT"
tn access list
```

The list checks your local context with the agent and reads saved evidence without contacting the directory or IDS. A signed grant alone cannot tell you whether the provider accepted it or Jo read Friday. A missing receipt leaves `withdrawal_pending` true after a withdrawal attempt. Retry the same command when the provider returns. The list verifies the provider signature, profile and grant digest before reporting `withdrawn`. The [provider's decision](../decisions/0007-service-revocation.md) leaves other grants intact. Jo can still keep earlier copies.

### Review one read or write

Add `--activity` to a standalone `tn get`, `tn put`, `tn access grant` or `tn access withdraw`. The command prints the usual result on stdout. After argument parsing, a single [activity report](../../crates/trust-client/src/activity.rs) in JSON takes the place of diagnostic text on stderr, including on failure. Check the exit status. The CLI keeps up to 256 observations in memory for this invocation. Redirect the reports to a private directory if you want to compare them.

A report from an item read grant includes the reader’s GUID and expiry. Treat it as private even if the item name is absent. To compare a grant and a later withdrawal offline, record each command with `--activity` and open both reports with [`--trace`](#review-saved-activity-offline). Match the same IDS and the full `link` in `ItemReadGrant` and `GrantWithdrawn`. The grant event follows the IDS acknowledgment. The withdrawal event follows verification of the signed receipt. A collection name, an item reference or the order of the commands alone cannot identify the withdrawn grant. A withdrawal report by itself has no reader name.

For a disposable inline note at revision 1, use the actual key in `KEY` and put your revised text in `letter.txt`. The second command signs and submits revision 2.

```sh
umask 077
reports=$(mktemp -d)
tn get "notes/$KEY" --confined --activity 2>"$reports/read.json"
tn put "notes/$KEY" letter.txt --schema personal/note/1 --expected 1 --activity 2>"$reports/save.json"
python3 -m json.tool "$reports/save.json"
```

Compare `Resolve` for your credential with `ResolveCollection` for the item's placement. A restricted read opens two limited circuits. With `--confined`, the parent closes the directory channel before it launches the worker. Only the parent records activity. The worker requests a `Read` over the prepared channel. A successful read can still end in an output failure. A completed stdout write says nothing about who received a redirected copy.

With `tn get --export`, look for `Exported` on the recipient’s installation. It identifies the verified revision and digest after the new file and directory have been synced. A failed export can follow a successful read. Neither report establishes that a person opened, kept or forwarded the file. The owner sees no delivery receipt for that export.

For an ordinary write, look for `Describe`, `SignRecord`, then `Submit`. With `--limited`, the write skips `Describe` because that query requires `List`. An attempt can stop before dispatch. A sent request can lose its reply. An `Accepted` result identifies the confirmed revision and digest. The report cannot resume a write. Keep your original input and expected revision for retries.

Check `gaps` and `truncated` before counting events. A missing report leaves the command's activity unknown. Recording failure does not reverse an accepted write. Reports include service and subject IDs and scope references. Keep them private. They omit note text, command lines, file paths, raw item keys, signing material and error text. Coverage focuses on inline items. It does not account for every streamed frame, Archive transfer, schema fetch or file export.

### Review saved activity offline

Keep the reports in a private directory. The files are plaintext and the reader relies on you to choose trusted local inputs. Each file must belong to you, with no group or other permissions. The combined limit is 16 MiB. You can also open one private JSON `ReviewCopy` from the [SDK synchronizer](../protocols/activity.md#build-an-offline-copy) on its own. The command never refreshes the copy or verifies the original provider receipts again.

Use the network and persona GUIDs for this work. You can get them from the `network` and `identity` fields of `tn -o json whoami` while connected. With those GUIDs in `NETWORK` and `SUBJECT`, stop the agent and operator and try the reports above.

```sh
tn review "$NETWORK" "$SUBJECT" "$reports/read.json" "$reports/save.json" | python3 -m json.tool
tn review "$NETWORK" "$SUBJECT" "$reports/save.json" --operation Submit --trace | python3 -m json.tool
```

After a successful edit the second view shows one accepted revision. A second copy of the same report adds no sends or acceptances. Open a finding in `--trace` by matching its source, session and sequence. The action number groups related steps in that session. Raw event GUIDs are 16-byte arrays. A CLI command can start before it identifies a persona. Its unassigned setup and action header stay outside this view, so an observed submission can appear with zero counted action starts.

| Selection | Which observations enter the review |
| --- | --- |
| `--from` and `--until` | Unix observation seconds, inclusive start and exclusive end |
| `--app Notes` or `--app Cli` | A host-reported guest or reporting program |
| `--provider GUID` | An observed service identity |
| `--resource DIGEST` or `--resource GUID` | An item scope digest in hex or a collection GUID |
| `--operation Submit`, `--decision Exercised` | A typed [operation](../../crates/trust-client/src/activity.rs) or [observed decision](../../crates/trust-client/src/activity/authority.rs) |

The filters must match the same row. The view includes the rest of that action within the chosen identity and time limits. Check the recipient on each step. A confirmed grant or withdrawal tells you what the service accepted. Only the reader's own activity can establish that they downloaded or opened a local copy.

Read `coverage` first. Missing or incomplete files appear by one-based input position in `unavailable_reports`. Gaps and truncation limit the available evidence. Only a synchronized copy can report a confirmed cutoff and missing device IDs. `first_seen` means the earliest dispatch in the selected history. `disclosures` shows outgoing categories by caller and recipient. A flushed frame cannot establish whether someone read it.

When [Panels](tn-app.md#inspect-this-session) queues a signed order, `terms` shows the price in simulated credits, the spending ceiling and the deadline. A queued purchase can stay in `unresolved` even if you see a price of 49 credits. A verified receipt for the same desk and order settles that request. `charges` counts the confirmed amount once per order.

`continuing_subscriptions` lists [SDK subscriptions](../../crates/trust-client/src/launch/subscription.rs) last observed running locally in the selected interval. An observed start or successful poll records that state. A local stop or dropping the subscription ends it. The report cannot tell whether delivery continued after the last observation. A standalone poll or a saved Reader follow establishes no continuing subscription. If there are no observations for subscriptions or order terms, the corresponding coverage reads `Unobserved`.

With `--from`, `changes` compares permission decisions, simulated desk terms and trust evidence with earlier matching observations. For example, the price for a purchase can change between two orders at the same desk. Older reports with only a general host decision can establish a switch between allowing and refusing, but cannot distinguish a one-time approval from remembered access. A missing period, different reporting programs or synchronized devices, known gap or truncation suppresses comparison. The [March replay](../../crates/trust-client/src/activity/offline/tests.rs) includes a lost reply, a retry and a new recipient.

## Define a collection

Ask the operator for [an assignment](../services/directory.md#route-two-private-calendars) named `events`. The owner chooses the definition once. Use a signed [portable schema](../services/identity.md#portable-value-schemas) from a publisher you trust or sign one yourself. A definition can also accept application-defined names with `--schema NAME`.

```sh
cd "$TN_HOME"
cat > event-schema.json <<'JSON'
{"name":"calendar/event/1","encoding":{"Json":{"type":"object","properties":{"title":{"type":"string","description":"Event name"}},"required":["title"]}}}
JSON
cd -
"$tn" sign-schema "$TN_HOME/event-schema.json" > "$TN_HOME/event-signed.json"
"$tn" define events --description 'My events' --document "$TN_HOME/event-signed.json"
"$tn" collections
"$tn" describe schema calendar/event/1 --in events
KEY=$(printf 'Friday' | sha256sum | cut -d' ' -f1)
printf '{"title":"Friday"}' > "$TN_HOME/event.json"
"$tn" put "events/$KEY" "$TN_HOME/event.json" --schema calendar/event/1 --expected 0
"$tn" get "events/$KEY"
```

With no `--in`, schema descriptions use the local catalog and reject conflicting documents for a single name. Both the value and the schema digest are signed. To replace a value use its current revision as `--expected`. To retire the key, use `tn remove ADDRESS --schema NAME --expected REVISION`. Removal is permanent. After an uncertain result, retry the same signed contents at the original expected revision.

## Navigate between providers

Run `tn address COLLECTION/KEY` for a stable reference or add `--pin` for an exact one. Quote references in a shell. A qualified address requires the selected context's network. Store local names with `tn bookmark @mira/photos/sunset "$PHOTO"`. Set `PHOTO` to a shared reference and `ENTRY` to a new 64-digit key in a collection named ratings accepting `reviews/rating/1`.

```sh
"$tn" bookmark @sunset "$PHOTO"
printf '5' > "$TN_HOME/rating"
"$tn" put "ratings/$ENTRY" "$TN_HOME/rating" --expected 0 --schema reviews/rating/1 --link photo=@sunset
"$tn" links "ratings/$ENTRY"
"$tn" follow "ratings/$ENTRY" --rel photo
"$tn" backlinks @sunset --in ratings
"$tn" watch ratings --schema reviews/rating/1 --linked-to @sunset --once
```

A rating is the signer's independent statement. To assert a relationship between two other resources, give a separate record both `--link source=REFERENCE` and a second named link. For a journal entry include each link in the entry itself. Repeat all desired links when replacing a record. A removed link leaves the target untouched. [Link rules](../protocols/service-profiles.md#resource-references-and-named-links) describe stable and exact references. A pin mismatch stops navigation. Check the signing persona, each relation and its destination in the agent terminal. A private warning identifies another locally controlled subject. A published link can associate the parties without proving common ownership. Listing outgoing links opens no targets. Following a link uses the current reader for the directory lookup and sends the item address to the target provider. A refusal never borrows the target owner's keys. Backlinks reveal the address to each explicitly selected source. Repeat `--in` to search several.

## Browse a working network

The [walkthrough](../../experiments/identity/tn.py) creates a network, two separate IDS processes and an archive with its own attachment. It files a signed inventory, switches to an empty client directory and imports only Mira's wallet and network attachment. Mira rediscovers her receipts and reports, starts a watch and selects an inventory. An auditor uses a separate wallet and block orders. Mira files its signed report and links it to the exact inventory. The launcher builds two copies of the outside SDK client offline. A calendar uses Mira's identity and a publisher selects Nightingale's rotated key. Each signs for its own provider and receives a refusal for a different target. Nightingale declines and then signs a rating that links to Mira's exact report. The browser starts back in Mira's context. The launcher discards all temporary identities on exit.

Run from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux).

```sh
cargo build --locked --offline -p tn -p tn-agent -p trust-tests --features trust-tests/service-fixtures -p trust-cli
python3 experiments/identity/tn.py --browse
```

Expect a matched sample and a creation notice. At the prompt try the following commands.

```text
collections
cd reports
ls
open @report
links
follow inventory
actions
back
backlinks @inventory --in reports
quit
```

Use `open KEY` inside a collection. `links` and `actions` on the open record use the loaded copy. `follow NAME` opens exactly one target. `back` returns to the locally retained view, which can be stale. History holds up to 64 locations in memory and disappears when you quit. Start a new browser to change context. Use single or double quotes around arguments containing spaces. There is no shell expansion. `help` lists commands. In a script use `tn -o json browse` with commands on stdin. A failed command stops the script. Use `watch --once` inside the browser.

Omit `--browse` from the launcher to run the checks unattended. The archive and independent provider fixtures share a machine. The client needs no access to their private directories. The launcher runs an agent per temporary client, scripts a refusal and the needed approvals, then closes the decision pipe before interactive browsing. It starts the provider transport and discards the temporary keys at exit.

## Inspect and run an action

`tn actions --schema archive/inventory/1` shows local matches without opening a circuit. `tn actions ADDRESS` first reads the signed item. The menu shows required and optional schemas, output types, permissions and the installed command, if any. Matching a profile grants no authority. The photo editor is an external application. The built-in `audit` command runs `audit/1`'s `SampleInventory`.

For the [archive lab](../../tools/trust-share/README.md#audit-without-the-private-ticket), use the inventory file, trusted attachment and auditor's wallet from the preparation step. Keep the same shell variables. Use a running agent as above, with the same `TN_HOME` as the client. Run the preview first.

```sh
tn=target/debug/tn
"$tn" identity import auditor "$v/wallets/auditor.json"
deadline=$(( $(date +%s) + 60 ))
"$tn" audit --file "$work/inventory.json" --attachment "$v/attachment.json" \
    --identity auditor --deadline "$deadline"
"$tn" audit --file "$work/inventory.json" --attachment "$v/attachment.json" \
    --identity auditor --deadline "$deadline" --execute -- "$bin" serve "$v" > "$work/report.json"
```

The preview verifies the inventory and identifies the provider, auditor, sample count and inventory size. Use `--provider ROLE` to select the pin in the archive attachment. Use `--item ADDRESS` instead of `--file FILE` to read through the selected IDS context. The archive circuit uses the specified auditor identity and local key (`--key`, default `initial`). Supply a trusted executable and arguments after `--` for the provider transport. The preview shows the reader GUID (null for a file), auditor GUID, destination network and provider. Check `cross_persona`. When the reader and auditor differ, execution requires both `--execute` and `--allow-cross-persona`. Without this consent the client stops before opening the delivery channel. For a file or a single identity, `--execute` suffices. The auditor buys samples by hash at zero price. The Archive records each dispatch. The agent asks to sign the observation after delivery. Declining that signature leaves the dispatch in place.

The result is a signed `cas/audit-sample/1` statement. Check each observation. A report can record a mismatch, a late delivery or no reply, including refusal. A signed report alone does not mean all samples matched. It can be filed with `tn put` in a collection accepting that schema.

## Private records

[Keep selected preferences and notes private](private-collections.md) with `tn private`. Each encrypted collection uses its current assignment and a separate agent key. A generic IDS read returns ciphertext.

## Bring a selected persona to another installation

Mira keeps `personal` and `nightingale` on her laptop. She wants only `personal` on a phone. In this local exercise the phone is another private participant directory and a second agent on the same Linux host. Keep the original node running. Use short absolute paths. Share only the public attachment at `$TN_HOME/operator/network/attachment.json` as `home.json` and check it independently.

In a separate terminal set a fresh `TN_HOME` and run the following.

```sh
export TN_HOME="$HOME/.tn-phone"
tn-agent init
tn-agent serve
```

Use that new home in another terminal. Attachment discloses no source inventory and imports no personas. The receiving agent generates a one-time recipient. Compare the request fingerprint between the trusted terminals.

```sh
export TN_HOME="$HOME/.tn-phone"
tn network attach home home.json
tn persona list
tn persona receive "$TN_HOME/request"
```

In the **source** context, use the recipient's request file and verified fingerprint. Save the response to a new file in a private directory.

```sh
tn persona send REQUEST "$TN_HOME/parcel" --fingerprint REQUEST_DIGEST
```

The source agent presents a private chooser. Type comma-separated names, or press Enter to leave that choice empty. Check each prompt.

1. Select `personal`. For a second exercise select `personal,nightingale` and review each separately.
2. Choose each software key by name. For the [first note](../../GETTING_STARTED.md#start-a-personal-network) use `initial` if that is still the recognized key. A copied key can sign wherever it is recognized, including networks omitted from this exchange. Every attached network is listed for review. Rotate at every affected network to retire a lost copy. Use [reader pairing](private-collections.md#pair-a-reader-for-one-collection-key) for individual revocation.
3. Choose contexts, such as `home`. Each destination needs its own matching network pin. For each context choose categories such as `services,apps`, then any specific collection keys, such as `orchard/1`. An empty answer copies none. Current collection versions are offered individually. A version opens **all** its records, including historical ones. Split or withhold a collection if that would include excluded information.
4. Read the exact choices before approving. References to excluded local subjects in collection defaults, groups and bookmarks are omitted. Inspect free text and aliases for other associations. Approve release only to the matching recipient.

Give the phone the encrypted parcel and compare its fingerprint on both agent terminals. Use the **phone** home for these commands.

```sh
tn persona accept PARCEL --fingerprint PACKAGE_DIGEST
tn persona list
tn persona use personal --network home
tn whoami
tn persona review
tn persona review --apply REVIEW_DIGEST
```

The agent checks package integrity, credentials, pinned issuers, recipient, expiry and local conflicts. It shows the selection before import. The agent saves keys and transaction consumption together. The participant installs local context data afterward. Retry the same file and digest after an interruption. Choose `--package PACKAGE_DIGEST` for review when several proposals exist. A missing or unavailable service can prevent restoring a pinned preference. No application is installed or approved. Imported signing keys require fresh application bindings for their subject. The destination can keep an inactive persona without a signer. `tn whoami` and signed operations require a locally held key recognized by the selected network.

To add another key later, repeat the request and choose only the new material. Unrelated local identities remain intact. A duplicate name with a different subject, an existing key version or conflicting key label stops installation. The source never exports an external signer, operator key, remembered application approval or future rotation. Network admission, enrollment and service permissions remain separate. For expiry, cancellation and the local trust boundary see [recipient checks](signing-agent.md#recipient-checks).

[Store a disposable login](passwords.md) using separate agent permissions and an independent vault passphrase. The CLI sees only opaque references and revisions.

A selected collection key can arrive before its signer. Accepting the package stores the alias without contacting its provider. `tn private show NAME` reports no provider until the first successful sync or online read. Use `tn private sync NAME` after separately importing a recognized signer. Receiving a later key never changes the network's recognition decision.

## Read a family note and return home

After [joining family](invitations.md#attach-to-another-network), check that `tn whoami` still reports `personal@home`. Choose whether family should know the same identity. Direct enrollment of a fresh pen name avoids presenting the home credential. No federation agreement is required.

```sh
tn network enroll personal --network family
tn whoami
tn context use personal@family
tn whoami
tn get FAMILY_ADDRESS
tn context use personal@home
tn service show desk --refresh
tn get notes/FRIDAY_KEY
```

Direct enrollment with this operator proposes the network as recovery signer and requests initial directory and IDS introductions. Use the [restricted enrollment flow](invitations.md#offer-one-enrollment) instead when given a one-use reference. Before the family read, give the family host the chosen subject GUID and request [access to the specific item](invitations.md#share-fridays-note-with-a-separate-reader). Use the address the host supplies. A family outage leaves home usable. Explicitly return to the home context. A failed family request cannot silently read a home record with the same local name.

To disclose a home credential for review, [exchange signed evidence](federation.md). This reveals the issuing network. Each placement requires separate disclosure. Only a local registration supplies a credential for access.

## Recover on a trusted installation

Use [the recovery ceremony](recovery.md) to select credentials, protect the card and verify independent backups. The [loss exercise](recovery-drill.md) checks the original note and a family relationship after losing all participant files. Keep recovery separate from [selective transfer](#bring-a-selected-persona-to-another-installation).

## Submit and export an item stream

For an ordinary file without portable document fields, select a collection with an application-defined schema. This example signs the exact file bytes. The IDS can read them. For encryption and a private library use [Files](files.md).

```sh
tn collection create recordings --schema personal/recording/1
tn collections
key=$(printf 'spring' | sha256sum | cut -d' ' -f1)
tn put "recordings/$key" recording.webm --stream --schema personal/recording/1 --expected 0
tn get "recordings/$key"
tn get "recordings/$key" --export restored.webm
cmp recording.webm restored.webm
```

Use a fresh export filename. If the IDS offers an Archive link, include `--archive SUPPLIER_GUID` with `--export` to approve that zero-price source. Reading the metadata alone fetches no stream. The CLI computes a commitment, rewinds the selected regular file and checks it again during submission. Only the matching complete stream can commit. Use inline records for outgoing links and portable document validation.
