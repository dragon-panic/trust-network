# Try the local application runner

The Linux desktop opens Home, where you can choose an application. Start with a private draft. You can also [save a note on a network](#save-a-note-on-a-network), [open Files and Viewer](files.md), [publish or follow an edition](#publish-and-read-an-edition), [play a local recording](#play-a-trusted-local-film) or [watch a cached film](#play-cached-kerux-films-offline).

## Take a seat

Follow the [Linux setup](../../GETTING_STARTED.md#build-on-linux). You need Python 3.11 or newer, a C compiler and libseccomp headers. Cache the worker dependencies once with network access. Then build the [installation](../../applications/tn-app/linux/) offline from the repository root.

```sh
cargo fetch --locked --manifest-path applications/tn-app/linux/worker/Cargo.toml
work=$(mktemp -d)
bin="$work/bin"
python3 -B applications/tn-app/linux/install.py "$bin"
"$bin/tn-app" --profile "$work/profile" --shortcut Notes --tui
```

Press Enter to open Notes, type a line and press Ctrl-D. Run the last command again and reopen Notes. Your [draft](#reopen-a-private-draft) survives the restart. Use a separate profile for these developer packages. For a quick keyboard exercise without installing packages, [try the demo](#try-the-desktop).

## Line mode

With no mode flag, the desktop uses keyboard input when both input and output are terminals. Redirecting either selects line mode. Use trusted input. A pipe can answer approvals in local exercises.

```sh
printf '%s\n' enter 'change 7 Friday at six' quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Notes --line
```

## Controls

Use arrows or Tab to move, Enter to open, Esc to go back, F2 for navigation and F10 for host settings. Use **y** or **n** on a host question. Ctrl-D exits. The [demo](#try-the-desktop) includes line commands and narrow layouts. See [playback controls](#check-what-keeps-running) for pause, resume, seek and stop.

## Try to reuse an approval

The [acceptance examples](../../features/applications/local_applications.feature) show a refused read followed by a late answer. Approval belongs to the pending question in the current context. Changing persona or losing the responsible worker cancels the question. Reopening the application requires a new decision.

## Run the trusted Wasm fixture

The installed Notes example already uses a restricted Wasm worker. The [worker checks](../../experiments/local-applications/README.md#test-a-restricted-worker) exercise process limits. The [guest kit](portable-guest.md) lets you build another editor independently.

## Open a signed developer fixture

Use the [installation above](#take-a-seat). Inspect the applications with `"$bin/tn-app" releases list`. The desktop and worker independently check the exact signed package against their [approval records](../../applications/tn-app/linux/#release-admission). The test key is public. Use only reviewed developer packages. Signing grants no permission to read, spend or play.

The host gives the worker two seconds to start and compile and 250 ms per interaction. Losing a worker invalidates its references and stops its playback. Open the application again to start a fresh instance. See the [refusal tests](../../experiments/local-applications/README.md#check-the-signed-fixture) and [authority boundary](../decisions/0030-local-application-authority.md).

## Play a trusted local film

Follow the [media setup](../../experiments/local-applications/media/README.md) and [Player walkthrough](#play-a-selection-in-the-desktop). Supply trusted, stable regular files in the [test profile](../../experiments/local-applications/media/README.md#private-process-interface) with their exact durations in whole seconds from 1 to 40. The host checks metadata again at open. Relaunch after replacing a film. Concurrent changes in place can escape these checks.

The guest sees generic labels, durations and scoped references. An approved seek restarts the presenter and decoder and discards the prefix before the requested time. The device clock drives both interfaces. Closing the window ends the session. A device or decoder failure leaves the selection available for a fresh request.

## Play cached Kerux films offline

Use the [worker prerequisites](#take-a-seat) and [media prerequisites](../../experiments/local-applications/media/README.md). Choose `--test-devices` in place of `--playback` for virtual outputs.

```sh
work=$(mktemp -d)
bin="$work/bin"
python3 -B applications/tn-app/linux/install.py "$bin" --playback
cargo build --locked --offline -p kerux -p trust-cli
python3 -B experiments/local-applications/prepare.py "$work/library"
"$bin/tn-app" --profile "$work/profile" --shortcut Screenings --screenings "$work/library" --tui
```

Open Screenings, choose **Browse screenings** and allow one listing. Select *Night screening* (40 seconds) or *The ferry* (4 seconds). Try refusing **Play selected**. Ask again and approve. Use [the session controls](#check-what-keeps-running) in the terminal. To watch the second film in line mode, run

```sh
printf '%s\n' enter 'activate 1' yes 'activate 101' 'activate 2' yes wait quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Screenings --screenings "$work/library" --line
```

[Preparation](../../experiments/local-applications/prepare.py) funds three households and buys two memberships for Jo at 100 test credits each. It copies encrypted blocks and previously issued shares. The lab and signing keys go away before playback. Keep the library private. **The shares can decrypt the films without the signing agent.**

The [source](../../applications/kerux/examples/tn-source.rs) verifies the viewer, signed pass, expiry and edition on listing and again on open. Only approved playback reads the share. A seek to 11 seconds starts at the 10-second cut and skips one second. Expiry stops playback. A missing block or changed edition cannot trigger a purchase or a remote read. Repeat preparation in a fresh directory when the grants expire.

## Check the behavior

Run `cargo test --locked --offline -p tn-app` from the repository root. The [pseudo-terminal test](../../applications/tn-app/tests/terminal.py) uses Python 3.11 or newer. The [acceptance scenarios](../../features/applications/local_applications.feature) run the binary with an empty environment in a fresh directory. With the [offline launcher](../../tests/sandbox/README.md) installed, use `~/.local/bin/tn-ipc-test spec features/applications/local_applications.feature`.

Use `cargo test --locked --offline -p tn-app --all-features` for the [worker failure tests](../../applications/tn-app/tests/failure.py). The [restricted trial](../../experiments/local-applications/README.md#test-a-restricted-worker) checks the actual worker separately. The [offline screening test](../../experiments/local-applications/README.md#check-the-offline-screening) runs both guests on both sources with a locked agent and virtual devices.

## Inspect and install the Crop trial

Use the [installation above](#take-a-seat). It includes [Crop](../../applications/guest-kit/crop/src/lib.rs) 1.4 and [Square](../../applications/guest-kit/square/src/lib.rs) 1.0. Check a signed release with `"$bin/tn-app" releases inspect "$bin/packages/crop.tnapp"`. Follow the [release procedure](portable-guest.md#install-another-editor) for a new installation. The [standalone editor kit](../../experiments/local-applications/README.md#export-a-standalone-editor-kit) reproduces both editors and the earlier Crop release.

Try a grayscale ramp with a private metadata field. The JSON file holds a positive width and height, one byte per pixel in row order and an inline map. The desktop accepts a regular file up to the release input limit. Use a new output path.

```sh
python3 -c 'import json; print(json.dumps(dict(width=128, height=96, pixels=list(range(128))*96, inline={"location":[1]})))' > "$work/source"
printf '%s\n' enter 'activate 1' yes 'change 10 12 14 60 70' 'activate 2' yes 'activate 3' yes 'activate 4' yes quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Crop --line --import "$work/source" --export "$work/result"
```

The answers approve selection, a 60 × 70 preview, a private recipe and a separate rendition. The output contains an empty metadata map. Repeating the last command cannot overwrite it. The host keeps the pixels and checks the input digest before saving. Reopen the same bytes to recover the recipe. Changing even the metadata selects a different source. Try `120 91 20 20`. Crop 1.4 clips to 8 × 5. Version 1.3 refuses and offers no recipe write.

The [Archive exercise](../../tests/acceptance/archive_trackers/releases.rs) receives a public distribution with `tn-app releases fetch PUBLISHER LINK TRACKER CACHE NEW_BUNDLE`. Pin the publisher credential independently. Choose the broker and tracker GUID outside the guest. Each stdout line requests a missing SHA-256 address. The broker writes a four-byte big-endian length and up to 4 KiB of data to stdin. Zero reports pending delivery. Keep the link and cache to repeat verification offline. Anyone with the public link can read a copy they obtain.

Use `tn-app releases unpack PUBLISHER BUNDLE NEW_FILE` to verify the distribution and extract the signed portable release. Inspect the extracted file before approving it. Neither command starts the worker.

## Choose an editor and share a result

Square offers a centered crop without a manual field. Try the same source and inspect its 96 × 96 preview.

```sh
printf '%s\n' enter 'activate 1' yes 'activate 2' yes quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Square --line --import "$work/source"
```

The [directory reader](../../applications/tn-app/src/garden.rs) checks the curator signature on an IDS document and the reviewer's signature on each review. A directory contains notes and links. It holds no application data. Two entries with the same review digest point to one signed review. A stable recommendation can lead to a release its reviewer has never used. Check the exact reviewed edition and verify the new publisher signature independently. Choosing a supplier and approving installation remain separate actions.

`tn actions --schema media/photo/1` lists local possibilities without opening a photo. The [trial host](../../applications/tn-app/src/studio.rs) matches the recognized profile definition, the Develop command and the input and output schemas to the approved handler. Selecting an installed app alone opens no item. A preference remembers a handler for one persona. Each new session requires a fresh selection. The picker takes an IDS item, so another application's sandbox files cannot be selected.

The [IDS exercise](../../tests/acceptance/resource_actions/studio.rs) drives the picker and save prompts programmatically. The trusted adapter supplies the selected photo and prior recipe as a private input to the installed desktop. Only dimensions and the previous rectangle reach the component. The user may also edit Crop's coordinate field. The host checks bounds and renders the crop. Changing personas or applications, cancelling and closing invalidate the selection.

A recipe links to the exact source revision. Saving requires approval and a fresh read. If the original changes, select and review again. To share just the result, approve a new private rendition. It contains the cropped pixels, dimensions and an empty metadata map. Give the composer read access to that one IDS item. Recipients can keep delivered copies even after access is withdrawn. See the [measurements](../experiments/merkle-archives.md#compare-recommendations-and-switch-editors).

## Estimate with a downloaded price catalog

Open [Panels](../../applications/guest-kit/panels/src/lib.rs) on the [installed desktop](#take-a-seat). Enter part 7, quantity 3 and unit price 41. The total is 123 credits. No supplier sees these edits.

```sh
printf '%s\n' enter 'change 100 7' 'change 101 3' 'change 102 41' quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Panels --line
```

To apply a signed price, add `--import FILE` and use **Apply signed price**. The [catalog exercise](../../tests/acceptance/estimator.rs) prepares this JSON input with the supplier credential, signed link and pairs of block addresses and bytes. The host verifies the publication locally and displays the signer, revision, price and validity window before applying it. Confirm a historical price separately. The saved draft includes the catalog digest, revision and effective dates. Recheck the date when reopening. Editing the part or unit price removes the pin.

For the [local parts desk](../../experiments/local-applications/orders.py) use a network persona and [enable order signatures](signing-agent.md#files-and-viewer). The operator supplies `parts.json` in a private profile. Its fields are the provider credential, stock, reserve and purchase prices, a per-operation limit and a through time in Unix seconds. A cancellation costs zero. Each reservation covers one unit. The host writes signed requests to `parts/<account>/<operation>.outgoing`. The trial broker returns the signed receipt beside it with suffix `.incoming`. Choose **Check order status** to reconcile. Keep the exchange directory private. The supplier and balance are simulated.

The [host order trial](../../tests/acceptance/estimator/live.rs) uses an independently selected supplier and a test-credit balance. Checking stock discloses the part number and the payer, provider, operation, session and fee terms. The supplier sees no customer name, draft quantity or alternate parts. The guest can request a check and receive a count. Only the host can confirm a reservation, cancellation or purchase. Each request needs a fresh review. A newer live price requires a new decision.

The buyer writes the operation before asking the participant agent to sign. A missing reply leaves a pending operation. Recover the supplier's signed receipt by request digest. Without a conclusive status, stop and show uncertainty. Reopening the project and redrawing the estimate never dispatch an order. See the [measurements and service rules](../experiments/merkle-archives.md#price-a-project-offline).

## Try the desktop

[Trial results and isolation limits](../experiments/local-applications.md#portable-desktop-trial) · [Guest interface](../architecture/host-interface.md) · [Guest tutorial](portable-guest.md)

From the repository root, run the simulated desktop in an empty directory. The sample places and library rows are invented. The native exercise uses no credentials or installed Home packages.

```sh
cargo build --locked --offline -p tn-app --features desktop
app="$PWD/target/debug/tn-app"
work=$(mktemp -d)
(cd "$work" && "$app" --demo --tui)
```

The mint highlight and **>** mark the row that receives your next keystroke. An amber **Host approval** heading means the host is asking for a decision. The desktop uses true color or 256 colors when the terminal advertises support. Set `NO_COLOR=1` to use monochrome highlighting. Line mode stays plain.

Use **Tab** or the arrow keys to select Jazz Club and press **Enter** twice to open Resources. Choose the recording. Try denying the read with **n**, then approve once with **y**. **Esc** takes you back to the same row. **F2** opens or closes navigation. Below 72 columns the terminal shows one surface at a time. Enlarge the window to at least 60 columns and 7 rows for a question or cancel with **Esc**. **F10** opens host settings even if Home fails. **Ctrl-D** exits. Changing persona clears the history.

Try the same loop with a script. Each line supplies one event. A pipe may answer simulated questions. This transcript refuses the overview and opens Resources.

```sh
printf '%s\n' previous enter no next enter enter quit |
  (cd "$work" && "$app" --demo --line)
```

Pass `--home none` or `--home failed` after `--demo` to try recovery. Open **Host settings → Switch Home** and choose Shortcuts. In line mode use `host`, four `next` commands, `enter`, `next`, `enter`. The other commands are `previous`, `tab`, `back`, `nav`, `yes`, `no` and `quit`.

### Install the restricted desktop fixtures

On Linux with the [worker prerequisites](#take-a-seat), run the following from the repository root. Choose a new directory for the [installation](../../applications/tn-app/linux/). Keep the installed host and its helpers together. The default installation works without playback libraries.

```sh
trial="$PWD/experiments/local-applications"
bin="$PWD/target/tn-text"
python3 -B applications/tn-app/linux/install.py "$bin"
python3 -B "$trial/desktop_check.py" "$bin"
work=$(mktemp -d)
(cd "$work" && "$bin/tn-app" --demo --packages "$bin/packages" --tui)
```

In Personal select Applications, open Notes and type **Friday at six**. Tab to Save and press Enter. With only navigation enabled, the editor reports that the draft is retained. Reopen it during this session to recover the text. F10 lets you switch to Shortcuts. Both Homes run under the same worker policy. The simulation label covers the invented places and service data.

```sh
printf '%s\n' enter next enter enter 'change 7 Friday at six' 'activate 9' quit |
  (cd "$work" && "$bin/tn-app" --demo --packages "$bin/packages" --line)
```

Line mode prints the focused instance and frame number. For a delayed activation use `button INSTANCE FRAME ID`. The shorter `activate ID` selects a button on the current frame. Host prompts never accept guest control IDs. Keep these developer packages separate from private data. Anyone can use the test signing key. See the [inspected declarations and rebuild instructions](../../experiments/local-applications/README.md#reproduce-the-portable-guests).

Use the [Letter exercise](portable-guest.md#install-another-editor) to inspect, approve and update an editor without changing the installed host or worker.

### Reopen a private draft

The installed host finds packages beside its executable. Leave off `--demo` to start with Applications and your chosen shortcuts. Neither an agent nor a service is needed for a local draft.

```sh
profile=$(mktemp -d)
printf '%s\n' enter 'change 7 Meet at the orchard' quit |
  "$bin/tn-app" --profile "$profile" --shortcut Notes --line
printf '%s\n' enter quit |
  "$bin/tn-app" --profile "$profile" --shortcut Notes --home shortcuts --line
```

Both Homes open the same draft. Quill gets its own space. The host saves private state after each validated turn under the exact package, context and input revision. A local draft has no service revision. The default profile lives in `$TN_HOME/app-host/desktop` or `~/.tn/app-host/desktop`. Keep the whole directory private. Its installation key sits beside the encrypted data and a process with access to both can read it. Losing that key loses access to drafts. Preferences live separately in `desktop-v1.json`. Restoring a draft gives the guest no active references or permissions.

### Save a note on a network

Install the participant programs alongside the host in a new directory.

```sh
bin="$PWD/target/tn-personal"
python3 -B applications/tn-app/linux/install.py "$bin" --participant
```

Follow [Start a personal network](../../GETTING_STARTED.md#start-a-personal-network) through creation and discovery of the notes collection (`tn collections`). In each terminal put `$PWD/target/tn-personal` first on PATH. In terminal 2 run `tn-agent serve --desktop` when starting the agent. In the participant terminal run the following.

```sh
tn-app --network home --tui
```

Select `once personal` or `remember personal` on the agent console. The [agent policy](signing-agent.md) binds the installed executable to that persona. To switch, exit and reopen with `--network home --different`. The host verifies the selected credential on this network. A different network or subject opens a separate workspace.

Open **Applications → Notes**, enter text and choose Save. Review the host prompt and check the signature request on the agent console. **The IDS operator can read this inline note.** For a later edit choose **Resources → List my notes**, approve the listing, pick a revision and select an editor. Approve **Read original** separately. The menu shows up to 32 references. A new blank editor creates a new item on approval.

An unresolved save blocks another write in the same context. Use **F10 → Reconcile save** to check for the exact signed record. A match confirms it without sending again. A later or competing revision stays in place. Use **F10 → Review competing saves** to see a private copy of the earlier submission. An unavailable result leaves the request pending. The [restart exercise](../../experiments/local-applications/restart.py) uses two local networks, an interrupted host and the participant CLI to check the result independently.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps notes
```

### Publish and read an edition

Start with the [participant installation](#save-a-note-on-a-network) and a selected persona. Start the local node with `tn start --records` for Directory access. Include `--archive` to store recordings. With the participant CLI create any missing collections once.

```sh
tn collection create tn-publications --schema tn/publication/1
tn collections
tn private create reading
tn publication home
```

Keep the GUID of the dedicated reading collection as `READING`. In the agent terminal restart the agent with the options you need. The desktop gets no manager access.

```sh
tn-agent serve --desktop --publications --reading-collection "$READING" --files
```

In the participant terminal open `tn-app --network home --shortcut Publisher --shortcut Reader --tui`. To use the library, first [set up Files](files.md). For an existing public edition, skip to Reader.

1. In **Publisher** keep `home` or enter your stable publication address. Enter its current revision, initially zero. Choose `single`, `set`, `ordered_list` or `feed`. Enter a title and stable entry ID. Give each reference in the same entry a distinct name. The first row supplies the entry title and summary.
2. Choose **Write text**, save in the editor and return the item. **Read selected text** needs its own approval. For a recording choose **Choose from Files**, open the library, select its row and use **Return selected file**. You can also enter a canonical IDS address and choose **Add target address**. Use `follow` to drop a revision pin. To attach a review, enter an exact target and review text, approve a public or direct review, then set **Attach signed review** to `yes` before adding it.
3. Choose **Preview edition**. Review the relationships and the full signed content before approving. References to private files carry no tickets. If the reply is lost, use **Reconcile submission** in the same profile. After reopening a draft remove expired selections and pick them again. The editor allows nine references within the draft size limit. Larger documents and selections with more than eight links use IDS streams.
4. For an inline edition, choose **Disclose placement** and review the exact locator. Put the accepted exact URI in **Public decision address** and enter the previous release sequence, initially zero. Choose **Release or restore exact edition**. Approve inspection at the IDS, then review the complete selection before making that cut public. Use the stable URI and latest sequence for **Suspend release**. To seed, specify the public address and a Directory GUID. Existing copies can outlive suspension. [Public release](publications.md#release-an-inline-selection) and the [Files link](files.md) need separate decisions.
5. In **Reader** or **Gazette** enter the stable address. Choose **Open directly** with access to the IDS or **Read public edition**. Leave Directory empty for a fresh lookup. For a mirror enter its GUID and the permitted age in seconds. Use **Show page** for additional text. **Group open editions** compares references locally.
6. Enter the dedicated private collection GUID to follow. Save the returned key. Paste that key in either reader, choose a refresh and review the destination. For a reading mark, open the entry, supply its ID and leave the state key blank the first time. Use the returned state key to update or read that list later.
7. To keep a public copy enter the exact address and, for a streamed work, the approved Archive GUID. **Save public copy** verifies the proof and bytes. Restart with `tn-app --network home --offline --shortcut Reader --export NEW_FILE` to verify a historical copy and approve plaintext extraction separately. The path must be unused. Historical verification cannot check current withdrawal.

The [service exercises](../../experiments/local-applications/README.md#verify-publications-and-reader-replacement) use fresh installations. See the [independent participant commands](publications.md) for inspection, private sync and reader moves.

### Remember an editor

Add `--library --profile "$work/profile"` to the restricted `--demo --packages "$bin/packages"` command to try a disposable library. The host creates the private profile if absent. Use one desktop process per profile. Without a profile, choices last until exit. Home belongs to this installation. Handler choices include the network pin, subject, verb and representation. The menu identifies the fixture publisher and the inspected release by version and digest prefix.

Open Resources, choose List my notes and allow one listing. Choose Edit text 1 r1. Select **Remember** for Notes. Choose **Read original**, decline, then try again and allow once. Go back and select another note. The host opens the remembered editor. It asks again before reading. Press **F3** on an edit action (`open-with` in line mode) to override the default. In **F10 → Default applications** choose Always ask to clear one choice. **F10 → Permissions** shows the last request in this context and where the host consumed it. A provider grant would have to be withdrawn at the provider.

Run `python3 -B "$trial/preferences_check.py" "$bin"` to replay the context changes and a replacement under the same name. The demo profile contains choices only. The library and drafts are in memory.

### Return an invitation to Publisher

With the [installed binaries](#install-the-restricted-desktop-fixtures), use a disposable library. This transcript chooses Personal, Applications and Publisher. It writes the invitation with Notes, approves one save and one return, then permits Publisher to read the result. Each chooser for recording and picture returns a reference.

```sh
printf '%s\n' enter next enter next enter 'activate 1' enter \
  'change 7 Friday at six' 'activate 9' yes 'activate 10' yes \
  'activate 5' yes 'activate 2' enter 'activate 3' enter quit |
  "$bin/tn-app" --demo --packages "$bin/packages" --library --line
```

Look for **Reference returned**, **Friday at six** in Publisher, and `list=0 read=1 write=1`. The editor holds its own reference to text 3 revision 1. Refusing Publisher a read leaves the revision available in **Resources → List my notes**. Choose a row there to edit an exact revision. Refresh the list before another edit to see the latest version. A stale save leaves a private draft. The host asks before listing text references. Home sees neither the list nor text typed in the editor.

Repeat interactively with **Quill** and **Shortcuts**, or run `python3 -B "$trial/roundtrip.py" "$bin"`. The test also kills either worker during approval. Use Down to review long prompts before accepting. Pass `--lose-reply` with `--library` to drop the first save reply. Inspect **F10 → Reconcile save** before trying again. The simulated service keeps the accepted revision for this session.

### Verify the signed invitation

Run the [service exercises](../../experiments/local-applications/README.md#verify-publications-and-reader-replacement) through the installed IPC launcher. `apps publications` follows Mira's edition through interruption and a stale mirror. `apps story` uses Sidebar and Notes. Use `apps matrix` to repeat the invitation with a fresh network and separate vaults for each of the four Home and editor pairs. Nightingale changes Home with the invitation open, declines a reference to Dragon's photo and approves her own. The agent permits the host to use a selected persona. Jo verifies the public invitation independently after the host exits.

Jo needs the private Files link to obtain the recording. He downloads a copy in Viewer. Stopping the share prevents another opening. Viewer can still play its authorized local copy offline. A separate suspension withdraws the announcement.

### Play a selection in the desktop

Use a [playback installation](../../applications/tn-app/linux/) with its sibling helpers and inspected packages. Start with a trusted four-second film in a fresh directory. Use the same path for `bin` as in the installer.

```sh
work=$(mktemp -d)
bin="$work/bin"
python3 -B applications/tn-app/linux/install.py "$bin" --playback
sh experiments/kerux/kerux-fixture.sh "$work/film"
"$bin/tn-app" --profile "$work/profile" --shortcut Player \
  --film "$work/film/film.webm" 4 --tui
```

Press Enter on Player and choose **Browse recordings**. Allow one list of labels and durations. Select a recording and choose **Play selected**. The host asks before opening the file. You can repeat `--film PATH SECONDS` for up to nine trusted inputs. For a [prepared Kerux cache](#play-cached-kerux-films-offline) use `--screenings DIR` in place of the film arguments. The installed source verifies membership and each selected edition. Both Player and Screenings can open either selection. The [keyboard controls](#check-what-keeps-running) remain available during playback.

For a line transcript replace `--tui` with `--line`. Send `enter`, `activate 1`, `yes`, `activate 100`, `activate 2`, `yes`, `wait` and `quit` on separate lines. Button 100 selects the first recording. Button 101 selects the second.

### Use a local screening service

Use only a disposable full Kerux lab. This adapter has access to the local operator wallets, including the publisher and viewer. It uses the viewer in the service configuration, independently of your desktop profile. The host displays the network and identities for review. Keep the configuration and the resulting passes and receipts private.

Continue from [the four-second film](#play-a-selection-in-the-desktop) in the same shell. For virtual devices install with `--test-devices` instead of `--playback`.

```sh
cargo build --locked --offline -p kerux -p trust-cli
target/debug/trust-share init "$work/village"
target/debug/kerux publish "$work/village" "$work/film/film.m3u8" Lanterns "$work/edition"
target/debug/kerux list "$work/village" catalog-b "$work/edition"
mkdir -m 700 "$work/screen"
cat > "$work/screen/service.json" <<EOF
{"network":"$work/village","viewer":"jo","publisher":"mira",
 "delivery":{"Archive":{"catalog":"catalog-b","archive":"archive","bytes":4000000,"rate":10}}}
EOF
"$bin/tn-app" --profile "$work/profile" --shortcut Screenings \
  --screening-service "$work/screen" --tui
```

Open Screenings and choose **Browse screenings**. This identifies Jo to catalog-b. Select Lanterns, inspect **Quote** and choose **Request admission**. The archive quote now uses the signed pass. **Play selected** asks first about disclosure to suppliers, then about delivery charges. This allowance covers at most 4,000,000 ciphertext bytes at 10 picodollars per byte. A seek or a fresh play can debit it again. **Delivery status** compares dispatched and acknowledged bytes. **Reconcile receipts** sends the saved reports for matching. Retry the same filing if the response is lost.

For `--line` use `enter`, then `activate 1` to browse, `activate 100` to select the first film, `activate 3` for a quote, `activate 4` for admission, `activate 2` to play, `wait`, `activate 5` for status, `activate 6` to reconcile and `quit`. Answer each approval separately with `yes` or `no`.

The [household exercise](../../experiments/local-applications/README.md#check-a-live-screening) uses `"delivery":{"Households":{"max_credits":100,"cap":2000}}` with a signed indexed `edition`, membership `offer` and list of signed `suppliers` beside `service.json`. The first ceiling covers membership. The second covers delivery across all sessions for this edition. To approve another attempt after an uncertain order, include its exact `replace_order` address under `Households`. The previous allocation remains. Restart and review the terms again whenever you change suppliers or limits. Keep the directory to recover receipts and paid blocks.

The desktop can list up to nine compatible editions from the first catalog page for one publisher, or one indexed offer. Use the [Kerux WebM profile](kerux-streaming.md#webm-cut-format) with identical whole-second cut durations, 320×180 video at 25 fps, mono sound and a total duration of at most 40 seconds. For offline use select a [prepared cache](#play-cached-kerux-films-offline) explicitly.

### Check what keeps running

Use the [restricted host](#install-the-restricted-desktop-fixtures), [media build prerequisites](#play-a-trusted-local-film) and FFmpeg. Build the presenter with virtual outputs for this unattended exercise.

```sh
python3 -B applications/tn-app/linux/install.py "$PWD/target/tn-virtual" --test-devices
python3 -B experiments/local-applications/activity_check.py target/tn-virtual
python3 -B tests/application-runtime/installed.py "$bin" target/tn-virtual
```

For a visible window install the playback helpers with real devices. Supply one trusted local WebM file in the supported format and its duration.

```sh
bin="$PWD/target/tn-display"
python3 -B applications/tn-app/linux/install.py "$bin" --playback
sh experiments/kerux/kerux-fixture.sh "$work/film"
"$bin/tn-app" --demo --packages "$bin/packages" --library \
  --film "$work/film/film.webm" 4 --test-provider --tui
```

Open **Applications → Sessions**, choose the film, then select Play and approve. Open another section with F2. The footer keeps the original persona. **F6** stops, **F7** pauses or resumes, and **F8** and **F9** seek two seconds back and forward. In line mode use `pause`, `resume`, `seek 2` for an absolute position, `stop` or `wait` to let the session run to completion. The same controls work in [Viewer](files.md#open-a-recording-after-files-closes). Closing the responsible instance, switching persona or losing that worker ends the session. Keep the terminal focused to control the session.

Choose **Start test job** and approve a separate operation. Open Activity, leave it and return. The in-memory test provider reports its own status and cancellation result. Each job expires after 60 seconds. In line mode `disconnect`, `reconnect` and `expire` exercise the test provider. Refresh to see its answer. A different persona has no access to the original job. No paid work takes place.
