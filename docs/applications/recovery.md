# Recover a personal network

Mira wants to reach family after losing the laptop, even if her home operator and password vault are gone. She needs **two pieces kept apart**. Random words stay offline. An authenticated card tells a clean installation which providers to contact, what keys to trust and which generation is the oldest she will accept. For a complete return to her old operator she also needs a deliberately retired writer, its selected keys and a separate encrypted archive.

Use disposable credentials for the [loss drill](recovery-drill.md). This implementation has cross-language test vectors and no independent security audit. Anyone controlling the trusted machine during recovery can obtain everything selected. Use a trusted Linux account with encrypted storage. Keep a full kit away from a less trusted phone. Use [selective transfer](tn.md#bring-a-selected-persona-to-another-installation) there.

## Choose what survives

Start with the [local note](../../GETTING_STARTED.md#start-a-personal-network). Verify that `tn whoami` reports `personal@home`. Check `tn key list personal`, `tn private list`, `tn vault list` and `tn access list`. Resolve pending edits and outstanding withdrawals first. Check the operator credentials with `tn status`. Record the original absolute home location. Schedule a quiet interval for backup.

| Choice at setup | Consequence of leaving it out |
| --- | --- |
| `--key personal/initial` | The public inventory survives. Signing needs a surviving key, separate approved import or a replacement decision at each network |
| `--operator-key network` | The old directory and circuit authority stay suspended |
| `--operator-key ids` | The local storage identity cannot resume or attest to a replacement |
| `--collection GUID` | Private values and passwords remain encrypted even with their histories. Select each GUID separately. A password vault also needs its independent unlock at setup |
| `--preferences` | Leave out service names, app favorites, defaults, groups and bookmarks |
| `--archive FILE` | There is no independent data copy for this generation. The provider snapshot alone cannot reopen local histories |

No signing or collection key is selected by default. Repeat an option for each additional selection. Use `--policy FILE` at setup to inventory public references to external signers. Reconnect those signers locally. An external executable, its authority and previous application approvals are never installed from the backup. A copied software key can sign anywhere that credential is recognized. Key replacement at an external directory is always a separate [recognition decision](../services/directory.md).

## Create the kit

Ask each friend to [start a provider](../services/recovery.md) using their own directory and give you the signed attachment. Use short distinct file stems such as `friend.route` and `cooperative.route`. Compare the compact attachment fingerprint with the provider independently. The current unattended client requires the free possession method. It refuses additional review, incompatible terms and unknown adapters. The actual local connection needs access to the provider's named pipes on this host.

Use a private working directory outside `TN_HOME`. Put the two route files there, choose unused filenames and substitute the selected collection GUID. Run the following from the trusted terminal. The ordinary node and agent must be stopped. Recovery commands start the trusted sibling agent directly and print JSON results. Keep the operator and participant binaries together.

```sh
tn stop
tn agent lock
umask 077
tn recovery setup --provider friend.route --provider cooperative.route \
  --card home.card --archive home-1.data --preferences \
  --key personal/initial --collection COLLECTION_GUID \
  --operator-key network --operator-key ids
tn recovery status
tn recovery test --card home.card --archive home-1.data
```

Copy all 26 generated words in order from the controlling terminal. Confirm them there. The last two check transcription. Never supply words, passwords or approval through command arguments, environment variables or a log. Verify the recipient fingerprint and each participant and operator key separately. The two role exports require their own operator decisions. The backup signer, upload keys and administrative credentials are independent of these keys. The owner-only `recovery-policy` file contains those operating credentials in cleartext as well as sealed packages and delivery evidence. Protect that file like the operator wallets. It contains neither words nor the offline recipient secret.

The card is printable UTF-8 JSON. Preserve the complete file or print all of it, including the tag. Keep durable machine-readable copies as well. A card reveals provider affiliations and permits offline checks of guesses. **Do not keep it with the words.** Store encrypted data archives independently, labeled by generation. The service cannot reconstruct an omitted archive. A provider may infer timing, size and common activity even though each upload is encrypted independently.

Test retrieval again with `tn recovery test --card home.card --archive home-1.data` in a separate empty private home using the same absolute card and archive paths. This operation needs no local policy or running network. It checks all providers on the card without creating a live writer. They must return the same verified manifest. If the snapshot names an archive, supply it for the test. In a home with an active policy, the card must cover the current provider agreements and the copies must match the latest local generation. The status in the original home records the date and generation of its own successful test. Also perform a disposable full loss drill before relying on the procedure.

## Make routine copies

Keep both local services stopped while exporting. Use a fresh file per backup. Set a new minimum deliberately, only after checking every active provider.

```sh
tn recovery backup --archive home-2.data
tn recovery status
tn recovery retry
tn recovery checkpoint --card updated.card
tn recovery test --card updated.card --archive home-2.data
```

No words are needed for backup, status or retry. A local scheduler can run the backup command during a stopped maintenance window with a unique archive path. Run it under the owner account and check each provider's JSON result. It reuses only approved key packages. `vault_changed` means the vault bytes changed since selection. Review the inventory after any rotation. A new key requires fresh selection. A changed selected collection version requires a new policy. Never assume an older key opens newer records.

Compare `generation` with every `confirmed` value. A pending request can have committed despite a lost response. Retry sends the exact saved command. A lagging destination preserves its own pending version. Once it catches up, back up again if necessary. Keep old archives, receipts and cards until all destinations confirm and a new test succeeds. Missing commitments, errors or expired receipts need attention even if another provider succeeded. Capacity counts every retained copy. An older card authenticates a lower floor. A sole surviving provider can withhold later copies.

## Change providers or replace a kit

```sh
tn recovery enroll neighbor.route
tn recovery backup --archive home-3.data
tn recovery checkpoint --card expanded.card
tn recovery test --card expanded.card --archive home-3.data
tn recovery revoke friend
tn recovery terminate friend
tn recovery status
```

Check `withdrawal_pending` and the signed decision per provider. Retry outstanding deliveries. Revocation stops future releases under that authority, including pending attempts. Termination closes all new activity there. Check the retention obligation. Neither action can erase copies. Issue another card for the remaining providers. For a changed endpoint of the same service use `tn recovery checkpoint --replace updated.route --card moved.card` with independent fingerprint verification. Changed pins require a separate enrollment. Never edit a signed location.

If only the card is lost, use checkpoint with the original words on the surviving installation. If words are lost or either piece may have been stolen, run `tn recovery retire`. Keep the returned policy GUID. This saves the old delivery evidence locally. Create a new kit under a fresh setup, select the intended keys, verify the new backups and test the new card. Then run `tn recovery revoke friend --retired GUID` and `tn recovery terminate friend --retired GUID` for each old agreement. Use `status --retired GUID` and `retry --retired GUID` under `tn recovery` to track delivery. Old copies remain readable with the old kit. Rotate exposed keys and passwords separately. If no installation survives and either sole component is lost, this recovery path is blocked.

## Stage a restore

On a trusted clean installation choose an empty, private `TN_HOME`. The operator and agent remain stopped. Use absolute paths to the independent artifacts.

```sh
tn recover --card /private/updated.card --archive /private/home-2.data
tn recover inspect
```

Supply the words at the terminal and choose a fresh local passphrase. The encrypted staging file contains the complete recovered selection. Inspect the manifest, unavailable providers, credentials without keys, external signers, selected collections, prior relationships and whether a final cutoff exists. Each entry in `copies` identifies the service and agreement, receipt version and retention deadline, verified generation and manifest. A provider marked `behind` returned a verified prefix of the selected history. A provider can have a lower receipt version even when its generation is current if it joined later. Check `missing_roles` for absent operator keys. Review `context_choices` for remembered service aliases, apps, defaults and the names of bookmark and collection entries. Check `peer_review` for agreement direction, revision, expiry and receipt history. Recheck the current decision with each peer. These details appear only during explicit inspection. Treat the terminal and its output as private.

Freshness remains unknown even when the signed data is internally consistent. A fork, a copy below the minimum or bad contents cannot be promoted by comparing clocks. A missing method is reported separately for that provider. There is no fallback to an unlisted endpoint.

Omit the archive to inspect an incomplete recovery. Repeat staging for the same manifest with its archive to supply the missing data. No network starts during inspection. For a different restore use a separate empty home. Never stage over a working installation.

## Unplanned loss

If an old writer could still run, if a signing key could be compromised or if the latest cutoff is uncertain, keep the old operator suspended. A signed older history could lack a withdrawn grant or a password removal. Create a fresh authority. Review first, then explicitly apply.

```sh
tn recover rebuild --network rebuilt --reader reader --key personal/initial --preferences
tn recover rebuild --network rebuilt --reader reader --key personal/initial --preferences --apply
```

The new reader is independent and has no grants. Old contexts keep their own pins. Only app preferences for the chosen persona carry to the new context. Recheck service choices under the new authority. Review `recovery-report` for relationships that need peer action. Start `tn start` and `tn-agent serve` in separate terminals. Apply separately for enrollment and access.

```sh
tn network enroll personal --network rebuilt
tn persona use personal --network rebuilt
tn whoami
tn --context personal@family whoami
```

If family still recognizes the recovered credential, check a family item with `tn --context personal@family get ADDRESS`. It requires current introduction, private lookup and service permissions. Ask the peer to replace any obsolete [federation](federation.md) evidence. Use new keys for a compromised persona and the peer's own replacement procedure. Follow the [local note commands](../../GETTING_STARTED.md#start-a-personal-network) starting at collection creation. Keep earlier histories isolated. Set up and test a new kit.

## Planned retirement and continuity

**The final command permanently fences the original operator.** Use this only for a deliberate move after testing a kit with both operator keys. Complete outstanding operations, resolve compromised credentials, quiesce all installations and independently establish that no other writer survives. In the original stopped home run the following.

```sh
tn recovery backup --archive final.data --final-cutoff
tn recovery status
tn recovery checkpoint --card final.card
tn recovery test --card final.card --archive final.data
```

The agent checks selected collections for pending edits and changed key versions before asking the operator to retire. If an edit is pending, start the original services and reconcile the edit before trying again. Complete any outstanding federation offer. After the operator confirms retirement, a storage or delivery failure can still leave it fenced. Keep the original files, check `tn recovery status` and retry pending deliveries. When no new generation was recorded, retry the exact final export using a new archive filename. Never remove the fence to resume writes.

The operator and IDS sign the exact cutoff. Preserve the original home until the result is durable. A local retirement marker cannot fence a copied wallet elsewhere. If exclusivity is uncertain, rebuild. Stage the final files at the **original absolute home location** on the clean installation. Check the evidence and explicitly select what to install.

```sh
tn recover --card /private/final.card --archive /private/final.data
tn recover inspect
tn recover activate --key personal/initial --collection COLLECTION_GUID --preferences --prepare
tn recover activate --key personal/initial --collection COLLECTION_GUID --preferences
```

The optional prepare step verifies and seals the selection before publication. Repeat the same activation after interruption. A different selection or altered staged file fails. Password collections require fresh independent protection. The operator validates signed state, suspends inbound peer reliance and old reader visibility, retires service grants and removes introductions for missing identities before starting. Prior delivery receipts are historical evidence. Review fresh enrollment and the current credential of each restored signer. Review and renew peer relationships and grants individually.

Restart the node and agent, authorize programs locally, then try `tn whoami`, `tn collections`, `tn get "notes/$key"` with the Friday digest from the quickstart and `tn --context personal@family whoami`. A family outage leaves home independently usable. Verify the original signature and receipt, check the last private revision and sign a new edit. Issue a fresh kit and run its restore test.

## File libraries and supplier contracts

When setting up [Files](files.md), record the library key collection GUID. Include that GUID with `--collection` and the persona's signing key with `--key`. Keep the separate history archive and both operator key packages for continuity. The locator and a supplier receipt alone cannot restore a recording. An accepted streamed revision needs verified bytes at the IDS for export. The recovered operator serves the captured bytes directly.

The independent archive allows 320 MiB of uncompressed file maps including journals, selected private state and two hexadecimal characters per byte of streamed data. It is assembled in memory. Test a fresh backup before final retirement. Keep a consistent offline copy of larger homes. Preserve separately any external IDS data, supplier homes, their credentials, inventories, receipts and terms. Local drafts, offline app downloads, unsubmitted proposals and private link files also need separate protection.
