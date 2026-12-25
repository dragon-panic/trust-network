# Take Notes offline

Mira sends Jo a link to Notes. Jo wants to finish a letter on the train. Lee wants to see which edition a photographer reviewed before installing it. Both can keep working if the photographer changes the listing or the Archive goes away.

Use a [participant installation](../../runtime/tn-app/linux/README.md#start-without-applications) on Linux. Add `--participant` to the installer command. Add `--empty` to try this without Home, Reader or a starter editor. Put that directory first on `PATH`. Set `TN_HOME` to your participant home and keep that path and profile across runs. The CLI starts the sibling `tn-app`, so its agent binding applies. Use [tn program](tn.md#remember-services-and-programs) for native programs and [tn app](../../runtime/tn-app/src/desktop/management.rs) for participant installations.

Building your own component? [Install a development build offline](portable-guest.md#install-a-local-development-build) in a host you control. The following steps cover releases published for participants.

## Prepare an editor

For a disposable exercise, have the publisher [enroll Notes and publish release 1](publish-application.md). Ask for the exact link, latest link, feed address, Archive GUID and the bundle SHA-256. Join the same network and [start the signing agent](tn-app.md#save-a-note-on-a-network). These examples use the attached name `home` and persona `personal`.

The Linux worker still admits only [reviewed inputs](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles). For **each** version, the installation operator reviews the code, build and declaration, obtains the exact package independently and compares its complete digest. In the operator's terminal, set `bundle` to that file and `digest` to the reviewed value.

```sh
tn-app releases inspect "$bundle"
tn-app releases review "$bundle" "$digest"
```

This makes the bytes eligible for a participant decision. Several signers can use the same title. The operator can withdraw a digest with `tn-app releases unreview "$digest"`, which prevents future starts, including offline starts. The separate [starter workflow](portable-guest.md#install-another-editor) still uses `approve` and `install`. Never give a publisher write access to either policy file or the native executables.

## Open a link

In the participant's terminal, set up a Bash array so every command uses the same context. The agent can ask you to choose a persona. Use `--different` before the command to change it.

```sh
tn program --network home bind tn-app personal
profile="$TN_HOME/notes-desktop"
read -r -p 'Exact release link? ' exact
read -r -p 'Archive GUID? ' archive
desk=(--profile "$profile" --network home --supplier "$archive")
tn-app "${desk[@]}" --open-release "$exact" --tui
```

Confirm the online lookup. The IRS and the assigned IDS can learn what you looked up. Select an action to see the trusted review. Compare the application GUID, record publisher, signer, version, digest, size, compatibility and requests. Cancel to leave the selection unchanged. The host displays the author's description as text. It follows no links in it.

The equivalent terminal command prints JSON. You can inspect an exact address, a stable address, or a content digest accompanied by its exact release evidence. A stable link resolves once for the review. A later change to the name cannot substitute different bytes.

```sh
tn app "${desk[@]}" inspect "$exact"
```

Read the report and copy its `token`. It lasts five minutes and authorizes one decision in this profile with this persona and supplier. Another inspection replaces it. A changed installation or draft requires a fresh review. For a content link use `inspect "sha256:$digest" "$exact"`. A detached file alone cannot authorize a first run.

```sh
read -r -p 'Review token? ' token
tn app "${desk[@]}" run-once "$token"
```

Both **Run once** and **Install** repeat online verification and use the selected Archive at zero price. Type a line in Notes and exit with Ctrl-D. A temporary run discards its draft. An approved write to a service survives exit. Inspect again for a new token before installing.

```sh
tn app "${desk[@]}" inspect "$exact"
read -r -p 'New review token? ' token
tn app "${desk[@]}" install "$token"
tn app "${desk[@]}" list
read -r -p 'Installed digest? ' digest
tn app "${desk[@]}" launch "$digest"
```

Write a private draft and exit. Evict the unpinned cache and disconnect. Keep the local agent available to select the same persona.

```sh
tn app "${desk[@]}" evict
tn app --profile "$profile" --network home --offline launch "$digest"
```

The draft reopens. Another persona can launch the same release and has its own drafts, handles and permissions. Opening the host without a network uses a separate local workspace. A second participant profile makes its own installation choice.

## Use Applications

Open the **Applications** shortcut to choose an installed application or organize the sidebar. With [Application Manager](managers.md) installed, launch it from the chooser or pass its full digest to `--shortcut`. Use the digest when titles collide. The optional guest is separate from the starter set. Publish it like Notes using its declaration and component under its own identity.

**Installed**, **Updates**, **Permissions** and **Storage** each require permission to show the guest a list. Select a row to see the host's details. The guest gets a temporary row reference. **More** continues the authorized list. The starter rows cover operator packages and show component size or requested operations. The CLI reports participant installations. The host retains the underlying decision and asks you to confirm any change. With no working manager, use **Host → Manage applications** or the CLI. Use `--open-release` for a new address.

`list`, `permissions` and `storage` return the same complete local report. Compare `requests` with `rules` for the current persona and check `private_bytes`, `bundle_bytes`, `offline` and `previous`. Use [Permissions](tn-app.md#make-a-local-permission-rule) to review or withdraw a rule. The separate trusted command `tn-app rules "$profile"` lists rules across the profile for administration. Installing a package gives it no access to a letter. A remembered permission for Friday stays limited to Friday and its provider after a verified correction.

## Follow the photographer and Notes

Following, checking and installing are separate choices. Use the application subject from inspection to discover its feed. `subscribe` records a local choice. A check contacts the IRS and assigned providers. Before a check, review `sources` in `updates` for the selected publications, approved publishers and previously observed contacts. Assignments can change. GUIDs in those fields use [JSON byte arrays](tn.md#read-ids-and-fingerprints).

```sh
read -r -p 'Notes subject GUID? ' notes
tn app "${desk[@]}" feed "$notes"
read -r -p 'Notes feed address? ' feed
read -r -p 'Photographer publication address? ' catalog
tn app "${desk[@]}" browse "$catalog"
tn app "${desk[@]}" subscribe "$feed"
tn app "${desk[@]}" subscribe "$catalog" "$notes"
tn app "${desk[@]}" updates
tn app "${desk[@]}" check
```

Use `browse` or open the publication with `tn-app --open-release` to read a listing without following it. This checks the signed publication and reviewer with the IRS and IDS. It leaves the recommended targets closed. Compare the review’s exact address with the target before opening either one.

Omit the extra GUID to allow only the source's own records. Other target publishers appear under `pending`. Repeat `subscribe` with the complete list of additional approved publishers to change that choice. The checker reads inline publications. It leaves streamed listings that require an Archive order for a separate decision. Inspect each announcement's `exact` address independently. Multiple recommendations can name the same digest. Check whether the reviewer cited this edition.

Enable checks during ordinary desktop startup with `startup on`. The default is manual. Use `startup off` to stop them, or `unsubscribe "$catalog"` to drop one source. A failed check can leave stale announcements. It leaves installed bytes available.

## Change versions or recover storage

Close running instances before switching. Compare the offered release with your current one. Inspect the signing history, sequence and added, removed or changed requests. An updated listing can still point to older code. Decline by cancelling or leaving the token unused.

| Command after `tn app "${desk[@]}"` | Consequence |
| --- | --- |
| `install "$token" --copy-drafts` | Copy compatible drafts for all personas. Omit the flag for a fresh start. The previous release retains its own drafts. |
| `automatic "$digest" on` | Let this persona's checks install newer compatible releases from the selected supplier and copy drafts. This requires verified continuity and no broader requests. Use `off` to stop. |
| `rollback "$digest"` | Swap the current and previous retained versions with their respective drafts. Automatic activation stops. |
| `offload "$digest"` | Release both local content pins and stop automatic activation. Keep the selection, drafts and local rules. |
| `restore "$digest"` | Verify the selected release online and pin it again. You can select another supplier of the same bytes. |
| `delete "$digest" --all-personas` | Remove the installation, private drafts, local rules and defaults across this profile. Service documents, independent subscriptions and evidence for dispatched work survive. |

Use the **current** digest after each switch. The host keeps one previous version. Choose handlers again for a changed package. Review outstanding work before retrying it. If the Archive has dropped an offloaded editor, look for another supplier or explicitly install a verified successor with the same state format and copy the drafts. Without either, keep the profile intact. Deleting it loses the last local draft.
