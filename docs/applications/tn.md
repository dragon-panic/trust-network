# Use tn as a participant

Follow the [Linux setup](../../README.md#build-and-test-on-linux). Run these examples from the repository root. Use a private directory. The wallet files contain plaintext signing seeds. Back them up privately. A public credential can be shared.

```sh
cargo build --locked --offline -p tn
tn=target/debug/tn
export TN_HOME=$(mktemp -d)
"$tn" identity create mira
"$tn" identity show mira > "$TN_HOME/mira-public.json"
"$tn" identity list
"$tn" key list mira
```

Use `tn identity import mira FILE` instead of creating a new identity to copy your existing wallet. For additional wallets of the same identity use `--key NAME`. The first key is called `initial`. Private files use mode 0600. Choose the directory with `--home`, `TN_HOME` or the default `~/.tn`. Local aliases use letters, digits, hyphens and underscores.

## Attach and register

Obtain a trusted [operator attachment](kerux-operators.md#wire-examples-for-the-operator-profile) and the agreed recovery signer's public credential. Set `ATTACHMENT` and `RECOVERY` to those files.

```sh
"$tn" network attach village "$ATTACHMENT"
"$tn" network list
"$tn" network register mira --network village --recovery "$RECOVERY" > "$TN_HOME/application.json"
"$tn" context use mira@village
"$tn" context list
```

Give the signed application to the [network operator for enrollment](../services/directory.md#enroll-one-subject). The operator decides registration and circuit access. The context list shows local combinations, including ones awaiting enrollment. After approval, `tn whoami` checks which local key the selected network recognizes. Override the selection for one command with `--context mira@village`. Use `-o json` for scripts.

## Rotate on one network

```sh
"$tn" whoami
"$tn" key rotate --to winter
"$tn" whoami
"$tn" identity show mira --key winter
```

Use a fresh name to generate a replacement. An existing name selects that exact wallet. Keep both files. If the reply is lost, repeat the command with the same name. The client checks recognition before signing. It records the expected revision for this replacement in the private client directory, so replaying the command after a later rotation fails. Other networks still recognize their own choice until you rotate there. Use the [two-network scenario](../../features/applications/tn.feature) to exercise this with temporary operators.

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

`get` previews JSON or UTF-8 when possible. Use `--export NEW_FILE` for the exact inline bytes. `describe item` includes the signed record, original directory lookup and acceptance evidence. Use `OWNER_GUID/COLLECTION_GUID/KEY` to read a shared item directly.

A watch starts with one snapshot, then polls once a second and prints batches with changes. Use `--once` to exit after one snapshot or resumed batch. A notice-only grant returns a cursor without records. Use `--schema NAME` for a filtered collection or `--key KEY` for one item. Save the cursor after processing each JSON line and pass it to `--cursor` with the same context and target. Retrying a cursor can repeat notices. After expiry or a provider move, start without a cursor and reconcile the fresh snapshot. Access withdrawal stops the next unauthorized request.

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

A rating is the signer's independent statement. To assert a relationship between two other resources, give a separate record both `--link source=REFERENCE` and a second named link. For a journal entry include each link in the entry itself. Repeat all desired links when replacing a record. A removed link leaves the target untouched. [Link rules](../protocols/service-profiles.md#resource-references-and-named-links) describe stable and exact references. A pin mismatch stops navigation. Listing outgoing links opens no targets. Backlinks reveal the address to each explicitly selected source. Repeat `--in` to search several.

## Browse a working network

The [walkthrough](../../experiments/identity/tn.py) creates a network, two separate IDS processes and an archive with its own attachment. It files a signed inventory, switches to an empty client directory and imports only Mira's wallet and network attachment. Mira rediscovers her receipts and reports, starts a watch and selects an inventory. An auditor uses a separate wallet and allowance. Mira files its signed report and links it to the exact inventory. Everything runs in a temporary directory, which the launcher discards on exit.

Run from the repository root after [setup](../../README.md#build-and-test-on-linux).

```sh
cargo build --locked --offline -p tn -p kerux -p trust-cli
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

Omit `--browse` from the launcher to run the checks unattended. The archive and independent provider fixtures share a machine. The client needs no access to their private directories. The launcher manages the test credentials and starts the provider transport.

## Inspect and run an action

`tn actions --schema cas/retention/1` shows local matches without opening a circuit. `tn actions ADDRESS` first reads the signed item. The menu shows required and optional schemas, output types, permissions and the installed command, if any. Matching a profile grants no authority. The photo editor is an external application. The built-in `audit` command runs `audit/1`'s `SampleInventory`.

For the [archive lab](../../applications/trust-share/README.md#audit-without-the-private-ticket), use the inventory file, trusted attachment and auditor's wallet from the preparation step. Keep the same shell variables. Run the preview first.

```sh
export TN_HOME=$(mktemp -d)
tn=target/debug/tn
"$tn" identity import auditor "$v/wallets/auditor.json"
deadline=$(( $(date +%s) + 60 ))
"$tn" audit --file "$work/inventory.json" --attachment "$v/attachment.json" \
    --identity auditor --deadline "$deadline"
"$tn" audit --file "$work/inventory.json" --attachment "$v/attachment.json" \
    --identity auditor --deadline "$deadline" --execute -- "$bin" serve "$v" > "$work/report.json"
```

The preview verifies the inventory and identifies the provider, auditor, sample count and inventory size. Use `--provider ROLE` to select the pin in the archive attachment. Use `--item ADDRESS` instead of `--file FILE` to read through the selected IDS context. The archive circuit uses the specified auditor identity and local key (`--key`, default `initial`). Supply a trusted executable and arguments after `--` for the provider transport. Only `--execute` authorizes delivery. The archive checks the auditor's separate grant and debits the actual ciphertext bytes dispatched. The sample size varies. A retry can spend more.

The result is a signed `cas/audit-sample/1` statement. Check each observation. A report can record a mismatch, a late delivery or no reply, including refusal. A signed report alone does not mean all samples matched. It can be filed with `tn put` in a collection accepting that schema.
