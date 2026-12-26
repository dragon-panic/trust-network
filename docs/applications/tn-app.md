# Use the Application Host

The Linux desktop opens Home, where you can choose an application. Start with a private draft or [open a release link and take Notes offline](application-releases.md). You can also [save a note on a network](#save-a-note-on-a-network), [open Files and Viewer](files.md), [publish or follow an edition](#publish-and-read-an-edition), [play a local recording](#play-a-trusted-local-film) or [watch a cached film](#play-a-saved-recording-offline).

For private conversations, [open a workshop channel](channels.md) in Publisher, Reader or Chat through Resources.

To write a post as Mira and read it as Jo or Lee, run `tests/netlab/desktops --gtk` for [three GTK windows](../../tests/netlab/README.md#open-three-gtk-windows) or `tests/netlab/desktops` for [a private tmux session](../../tests/netlab/README.md#use-the-terminal-desktops). Each run starts with fresh keys and empty collections.

The [native programs](../../runtime/) and [reference applications](../../applications/) build independently. The installer below includes the reviewed starter set. To choose every package yourself, [start with no applications](../../runtime/tn-app/linux/README.md#start-without-applications).

## Try all the apps

From the repository root on Linux, run

```sh
./desktop
```

The command builds offline using the [Linux installer prerequisites and Cargo caches](../../runtime/tn-app/linux/README.md), including the [playback dependencies](../../tests/application-runtime/media/README.md). The first build can take several minutes. Subsequent launches reuse the build. Use `./desktop --build-only` to prepare the binaries and check the packages ahead of time.

**Applications** opens first. Choose one of the 17 guest applications or open a host tool. Use **Back** to return to the list and free the worker slot. If you keep several pages open, use **F10 → App limits** to [manage them](#give-an-application-more-room).

The GTK sidebar has three sections.

- **Networks** shows the current place. **Home** has Mira's network, a private channel, a sample image and a four-second test recording. **Personal** offers apps that can run without a network. Switching closes open pages and starts a fresh activity log.
- **Running** lists open apps in order of recent use. Choose one to return to it or use **Ctrl+Tab** to switch to the previous app, even with the sidebar hidden. The active entry is highlighted. With System Manager open, choose Notes to bring your draft forward. Choose System Manager again to pick up where you left off. Its **×** closes only the workspace. The compact Inspector follows app switches and keeps the current tab. **All activity** stays global. Use **×** to review and close an app. A suspended app keeps its place and resumes when selected.
- **System** contains Applications, Resources when connected, and [System Manager](managers.md). Try **Resources → List private channels** and [open the channel with Chat](channels.md#read-and-reply). Some actions need setup, such as [creating a Files library](files.md).

The desktop keeps one instance of each app open at a time. Try typing in Notes, opening Reader, then choosing Notes again from Applications. You return to the same draft. If an app needs a fresh instance to handle a request, close its open copy first. Finish or cancel an active handoff before switching between the caller and handler.

In the GTK window the sidebar stays beside the app, even in a narrow window. **Hide sidebar** gives the app the whole width. **Show sidebar** brings it back. The window remembers your choice as you switch apps or networks. **F2** moves focus between the open sidebar and the app. During a confirmation or Files question, the shortcuts are dimmed until you finish or cancel. You can still hide or show the sidebar without answering the question.

Use `./desktop --tui` for keyboard controls or `./desktop --line` for trusted line input. In the terminal use **Tab**, **Enter**, **Esc** and **Ctrl-D** to move, open, go back and quit.

**Use test data only.** This [temporary session](../decisions/0106-disposable-desktop.md) grants routine app permissions automatically. Its operator and signing agent also use scripted answers. Try **Applications → Notes**, write a sentence and save it. Open **System Manager → Activity**. The latest 64 automatic approvals identify the app, action and release. Check the observed outcomes below them to see whether a save reached the service and was accepted. A permission alone cannot tell you that. Choices such as picking a recipient, approving a purchase, changing a trusted release or closing pages when switching networks remain yours.

Closing the desktop removes this installation, its keys, drafts and network. For work you want to keep, [install your own desktop](#take-a-seat). A regular installation keeps its permission prompts.

## Take a seat

Follow the [Linux setup](../../GETTING_STARTED.md#build-on-linux). You need Python 3.11 or newer, a C compiler and libseccomp headers. Cache the worker dependencies once with network access. Then build the [installation](../../runtime/tn-app/linux/) offline from the repository root.

```sh
cargo fetch --locked --manifest-path runtime/tn-app/linux/worker/Cargo.toml
work=$(mktemp -d)
bin="$work/bin"
python3 -B runtime/tn-app/linux/install.py "$bin"
"$bin/tn-app" --profile "$work/profile" --shortcut Notes --tui
```

Press Enter to open Notes, type a line and press Ctrl-D. Run the last command again and reopen Notes. Your [draft](#reopen-a-private-draft) survives the restart. Use a separate profile for these developer packages. For a quick keyboard exercise without installing packages, [try the demo](#try-the-desktop).

For the public composer, [switch languages or install a translation](languages.md).

## Open a window

The same installation can open the signed applications in a GTK 4 window. Use a Linux graphical session with GTK 4 and the PyGObject bindings available to the system Python. From the terminal where you built the host, try

```sh
/usr/bin/python3 -I -B -c 'import gi; gi.require_version("Gtk", "4.0"); from gi.repository import Gtk'
"$bin/tn-app" --profile "$work/profile" --shortcut Notes --gui
```

Open Notes. Type a sentence, select some text and choose **Try Compact**. **Save** keeps this look for every application in the profile. **Discard** returns to the saved look. Try the [local theme example](themes.md#make-a-local-theme). **Ctrl** with **+**, **−** or **0** changes or restores the window’s text size.

Once you open an application, a wide window shows Home beside it. Narrow the window and the focused page takes the full width. Widen it again to bring the other page back. Resizing keeps your draft and selection.

Use **Home** or **F2** to move to Home and **Return** or **F2** to resume the app. You can also choose a shortcut directly in the sidebar. Opening another app replaces the current page in the same window. **Back** returns to the previous page. Use **Host** or **F10** for settings. **Esc** cancels a review or goes back. A host review always occupies the window on its own.

In a host review, press **F6** to focus the first term. **Tab** and **Shift+Tab** move through the terms one at a time. Moving past either end returns to **Cancel**. You can also scroll with **Page Down**. Once the end is visible, choose **Allow** to proceed or **Cancel** to stop. The signing agent can still ask its own question. You can change themes in a publication review. Finish or cancel a private Files question before changing appearance.

After [setting up the participant installation and publication collections](#publish-and-read-an-edition), start the host in your participant terminal with

```sh
tn-app --network home --shortcut Publisher --shortcut Reader --shortcut Files --gui
```

Follow [the personal feed exercise](#post-to-your-personal-feed). Choose **Copy address** under the link. Use your usual paste command in Reader or choose **Paste copied address** within the same session. **More reading options** contains private follow and refresh. For [Files](files.md), open the library, choose **Private IDS**, select an item, inspect **Details** and close the details. Choose **Open with** and go back to cancel the handoff. Choose **Refresh** to return to the list. Continue to use the terminal for the specialist media and image exercises.

## Line mode

With no mode flag, the desktop uses keyboard input when both input and output are terminals. Redirecting either selects line mode. Use trusted input. A pipe can answer approvals in local exercises.

```sh
printf '%s\n' enter 'change 7 Friday at six' quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Notes --line
```

## Controls

In an application, look for the page title and field or action number at the top. Plain text is for reading. Type directly between the bars in a field like `| Friday_ |`. The underscore shows where the next character goes. Long addresses show the end while you type and the beginning after you leave the field. Buttons look like `[ Save ]`. The arrow `>` marks the current control.

Use arrows or Tab to move, Enter to open, Ctrl-U to clear a focused text field, Esc to go back, F2 for navigation and Ctrl-O or F10 for host settings. Use **y** or **n** on a host question. Ctrl-D exits. The [demo](#try-the-desktop) includes line commands and narrow layouts. See [playback controls](#check-what-keeps-running) for pause, resume, seek and stop.

Under **Networks**, **Personal** keeps drafts on this device without connecting to a service. **Home** opens the network configured as `home`. Other attached networks appear by name. The actions below the list follow your selection. A star marks the active place and open application. The arrow and highlight follow keyboard focus. Press **Ctrl-N** (`networks` in line mode) to refresh the list and focus the current place. Move with the arrows and press Enter to switch. Esc cancels. The host contacts the selected network to check your persona only when you switch online. A network listed here may be unreachable or may not recognize your persona.

Press **F2** to reach the sidebar. Under **Review**, open **System Manager → Activity** to see what happened on this desktop or **Permissions** to manage local rules and inspect access by app or service. Both are built into the host. You can also open either from **Applications**. The heading appears when the two shortcuts sit together and there is room.

Press **Ctrl-E** (`organize` in line mode) or open **Applications → Organize sidebar**. Choose a numbered shortcut and press Enter to move or remove it. Choose a **+** entry to add it. **Applications** always stays on the sidebar. Changes take effect immediately and stay with this network and persona. **Personal** has its own order. Visitors use the starting layout.

**Restore default sidebar** returns to the starting layout, including any `--shortcut` choices. You can specify `--shortcut Permissions` or `--shortcut "System Manager"` to put either app earlier in that order. A saved layout takes precedence until you restore the default.

Opening Networks cancels any pending host approval. Even if you return to the same draft, save again to request a fresh signature. Switching closes open applications and playback and starts a fresh activity view. Drafts and remembered rules stay with their network and persona. Offline mode stays offline. Visitor sessions stay on their original network. Launch again with any supplier, private link, community or import and export options needed on the other network.

If you see **Package or restricted worker unavailable**, check that you are running the host, worker, read-only approval list and packages from the same installation. Replacing the running executable can invalidate its path. Reopen the desktop from a complete installation. The [three-machine lab](../../tests/netlab/README.md#check-the-desktop-lab) takes a private copy of the installation at startup.

## Try to reuse an approval

The [acceptance examples](../../features/applications/local_applications.feature) show a refused read followed by a late answer. Approval belongs to the pending question in the current context. Changing persona or losing the responsible worker cancels the question. Reopening the application requires a new decision.

## Run the trusted Wasm fixture

The installed Notes example already uses a restricted Wasm worker. The [worker checks](../../tests/application-runtime/README.md#test-a-restricted-worker) exercise process limits. The [guest kit](portable-guest.md) lets you build another editor independently and [install your own build offline](portable-guest.md#install-a-local-development-build).

## Open a signed developer fixture

Use the [installation above](#take-a-seat). Inspect the applications with `"$bin/tn-app" releases list`. The desktop and worker independently check the exact signed package against their [approval records](../../runtime/tn-app/linux/#release-admission). The test key is public. Use only reviewed developer packages. Signing grants no permission to read, spend or play.

The host gives the worker two seconds to start and compile and 250 ms per interaction. Losing a worker invalidates its references and stops its playback. Open the application again to start a fresh instance. See the [refusal tests](../../applications/releases.md#check-the-signed-fixture) and [authority boundary](../decisions/0030-local-application-authority.md).

## Play a trusted local film

Follow the [media setup](../../tests/application-runtime/media/README.md) and [Player walkthrough](#play-a-selection-in-the-desktop). Supply trusted, stable regular files in the [test profile](../../tests/application-runtime/media/README.md#private-process-interface) with their exact durations in whole seconds from 1 to 40. The host checks metadata again at open. Relaunch after replacing a film. Concurrent changes in place can escape these checks.

The guest sees generic labels, durations and scoped references. An approved seek restarts the presenter and decoder and discards the prefix before the requested time. The device clock drives both interfaces. Closing the window ends the session. A device or decoder failure leaves the selection available for a fresh request.

## Play a saved recording offline

As the selected reader, open [a private program](files.md#share-a-private-playlist) in Viewer and use **Download**. After saving, quit and reopen the same application and persona with the local cache.

```sh
"$bin/tn-app" --network home --shortcut Viewer --offline --tui
```

Select the verified copy, choose **Play** and approve opening the saved revision. Playback uses the original author's signed recording. No supplier request or current membership check occurs. Public selections also support [offline replay](#publish-a-post-and-a-recording-together).

## Check the behavior

Run `cargo test --locked --offline -p tn-app` from the repository root. The [pseudo-terminal test](../../runtime/tn-app/tests/terminal.py) uses Python 3.11 or newer. The [acceptance scenarios](../../features/applications/local_applications.feature) run the binary with an empty environment in a fresh directory. With the [offline launcher](../../tests/sandbox/README.md) installed, use `~/.local/bin/tn-ipc-test spec features/applications/local_applications.feature`.

Use `cargo test --locked --offline -p tn-app --all-features` for the [worker failure tests](../../runtime/tn-app/tests/failure.py). The [restricted trial](../../tests/application-runtime/README.md#test-a-restricted-worker) checks the actual worker separately. The [offline screening test](../../tests/application-runtime/README.md#check-the-offline-screening) runs both guests on both sources with a locked agent and virtual devices.

## Inspect and install the Crop trial

Use the [installation above](#take-a-seat). It includes [Crop](../../applications/crop/src/lib.rs) 1.4 and [Square](../../applications/square/src/lib.rs) 1.0. Check a signed release with `"$bin/tn-app" releases inspect "$bin/packages/crop.tnapp"`. Follow the [release procedure](portable-guest.md#install-another-editor) for a new installation. The [standalone editor kit](../../applications/releases.md#export-a-standalone-editor-kit) reproduces both editors and the earlier Crop release.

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

The [catalog reader](../../runtime/tn-app/src/garden.rs) opens an ordinary [publication](publications.md). The curator signs the selection and each reviewer signs a separate review of one exact edition on a particular network. Two entries with the same review digest carry one endorsement. An entry can also link to an editor without a review.

In the [two-curator example](../../features/applications/knowledge_gardens.feature), the photographer reviewed Crop 1.3. A stable link later opens 1.4. Check the publisher's signature on the selected edition separately. The photographer's review still belongs to 1.3. Reading the listing leaves the choice of supplier and installation open.

`tn actions --schema media/photo/1` lists local possibilities without opening a photo. The [trial host](../../runtime/tn-app/src/studio.rs) matches the recognized profile definition, the Develop command and the input and output schemas to the approved handler. Selecting an installed app alone opens no item. A preference remembers a handler for one persona. Each new session requires a fresh selection. The picker takes an IDS item, so another application's sandbox files cannot be selected.

The [IDS exercise](../../tests/acceptance/resource_actions/studio.rs) drives the picker and save prompts programmatically. The trusted adapter supplies the selected photo and prior recipe as a private input to the installed desktop. Only dimensions and the previous rectangle reach the component. The user may also edit Crop's coordinate field. The host checks bounds and renders the crop. Changing personas or applications, cancelling and closing invalidate the selection.

A recipe links to the exact source revision. Saving requires approval and a fresh read. If the original changes, select and review again. To share just the result, approve a new private rendition. It contains the cropped pixels, dimensions and an empty metadata map. Give the composer read access to that one IDS item. Recipients can keep delivered copies even after access is withdrawn. See the [measurements](../experiments/merkle-archives.md#compare-recommendations-and-switch-editors).

## Estimate with a downloaded price catalog

Open [Panels](../../applications/panels/src/lib.rs) on the [installed desktop](#take-a-seat). Enter part 7, quantity 3 and unit price 41. The total is 123 credits. No supplier sees these edits.

```sh
printf '%s\n' enter 'change 100 7' 'change 101 3' 'change 102 41' quit |
  "$bin/tn-app" --profile "$work/profile" --shortcut Panels --line
```

To apply a signed price, add `--import FILE` and use **Apply signed price**. The [catalog exercise](../../tests/acceptance/estimator.rs) prepares this JSON input with the supplier credential, signed link and pairs of block addresses and bytes. The host verifies the publication locally and displays the signer, revision, price and validity window before applying it. Confirm a historical price separately. The saved draft includes the catalog digest, revision and effective dates. Recheck the date when reopening. Editing the part or unit price removes the pin.

For the [local parts desk](../../tests/application-runtime/orders.py) use a network persona and [enable order signatures](signing-agent.md#files-and-viewer). The operator supplies `parts.json` in a private profile. Its fields are the provider credential, stock, reserve and purchase prices, a per-operation limit and a through time in Unix seconds. A cancellation costs zero. Each reservation covers one unit. The host writes signed requests to `parts/<account>/<operation>.outgoing`. The trial broker returns the signed receipt beside it with suffix `.incoming`. Choose **Check order status** to reconcile. Keep the exchange directory private. The supplier and balance are simulated.

Open **Permissions → By application → Panels** to review this session. The estimate above produces local edits. An approved stock check shows the agent signature and the fields written to the outbox for the simulated supplier. The host cannot see when the broker picks up the file. An order stays pending until a matching signed receipt arrives and you check its status. Only a verified receipt contributes to the simulated credit total. Checking the same purchase again adds no charge. After a restart the review shows the reconciliation in the new session.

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

Use **Tab** or the arrow keys to select Jazz Club and press **Enter** twice to open Resources. Choose the recording. Try denying the read with **n**, then approve once with **y**. **Esc** takes you back to the same row. **F2** moves focus between navigation and the open page. Below 72 columns the terminal shows one surface at a time. Enlarge the window to at least 60 columns and 7 rows for a question or cancel with **Esc**. **F10** opens host settings even if Home fails. **Ctrl-D** exits. Changing persona clears the history.

Try the same loop with a script. Each line supplies one event. A pipe may answer simulated questions. This transcript refuses the overview and opens Resources.

```sh
printf '%s\n' previous enter no next enter enter quit |
  (cd "$work" && "$app" --demo --line)
```

Pass `--home none` or `--home failed` after `--demo` to try recovery. Open **Host settings → Switch Home** and choose Shortcuts. In line mode use `host`, four `next` commands, `enter`, `next`, `enter`. The other commands are `previous`, `tab`, `back`, `nav`, `yes`, `no` and `quit`.

### Install the restricted desktop fixtures

On Linux with the [worker prerequisites](#take-a-seat), run the following from the repository root. Choose a new directory for the [installation](../../runtime/tn-app/linux/). Keep the installed host and its helpers together. The default installation works without playback libraries.

```sh
trial="$PWD/tests/application-runtime"
bin="$PWD/target/tn-text"
python3 -B runtime/tn-app/linux/install.py "$bin"
python3 -B "$trial/desktop_check.py" "$bin"
work=$(mktemp -d)
(cd "$work" && "$bin/tn-app" --demo --packages "$bin/packages" --tui)
```

In Personal select Applications, open Notes and type **Friday at six**. Tab to Save and press Enter. With only navigation enabled, the editor reports that the draft is retained. Reopen it during this session to recover the text. F10 lets you switch to Shortcuts. Both Homes run under the same worker policy. The simulation label covers the invented places and service data.

```sh
printf '%s\n' enter next enter enter 'change 7 Friday at six' 'activate 9' quit |
  (cd "$work" && "$bin/tn-app" --demo --packages "$bin/packages" --line)
```

Line mode prints the focused instance and frame number. For a delayed activation use `button INSTANCE FRAME ID`. The shorter `activate ID` selects a button on the current frame. Host prompts never accept guest control IDs. Keep these developer packages separate from private data. Anyone can use the test signing key. See the [inspected declarations and rebuild instructions](../../applications/releases.md#reproduce-the-portable-guests).

Use the [Letter exercise](portable-guest.md#install-another-editor) to inspect, approve and update an editor without changing the installed host or worker.

### Give an application more room

Use [System Manager](managers.md) to inspect a running page, follow its network activity or suspend and resume it.

**F10 → App limits** lets you [choose one release](managers.md#change-one-apps-limits). Check its worker count, CPU ceiling and background playback. Opening Host settings cancels a pending approval. Changing a limit grants no file access, signing rights or spending permission.

**F10 → Desktop budget** sets the pool that Home and every application in this desktop share. Automatic, Economical and Performance are profiles. The Custom controls change one part of the shared budget at a time.

Suppose Notes is open and Quill won't start. The display says **2/2 workers**. Home uses one and Notes uses the other. Choose **Desktop budget → Custom · allow one more worker**, go Back twice and open Quill again. Return to Notes with Back. The draft and selection are still there. If the host reports low available memory, wait for space or use **Close this page** after checking your work. Lowering the limit leaves open pages alone. At 3/2 you need two more slots to start a fourth worker.

| Setting | Live workers including Home | Target CPU time per 100 ms |
| --- | ---: | ---: |
| Automatic | 10 | 80 ms |
| Economical | 3 | 40 ms |
| Performance | 18 | 90 ms |
| Custom | 1–18 | 20–90 ms |

Under **Running → Notes → Overview**, choose **Favor this release for one minute** to give Notes twice the weight for spare CPU time within its ceiling. Another window of the same release shares the allowance. Changing focus doesn't transfer the preference. Suspended pages still need memory. Idle pages lend their CPU time. A sleeping computer earns no extra time. **Automatic** clears the temporary preference and restores the shared defaults. Individual app limits remain in effect. Each desktop process starts on Automatic and manages its own budget.

**Background playback** controls whether a local player can keep going when you open another page. Economical switches it off. Automatic and Performance allow it unless the app has its own restriction. An observed discharging battery at 20% or below also stops background playback and limits the worker target to 40 ms. Return to the app to start playback again. A job already accepted by a provider needs a separate status check or cancellation in [Activity](#check-what-keeps-running).

Read the figures together. The host takes a snapshot when you open the menu or select a row. Scroll with the arrow keys in the terminal.

- **Demand** estimates a full interval for a release that took a turn. **Reserved** is its first 1,000 microseconds when busy. **Grant** includes its share of spare time. **Used** includes worker startup. A single turn can run past the target. The host delays new work until the next interval when the allowance is used up.
- **CPU limit delay** measures the desktop holding work back. **Wait** measures the worker ready to run while Linux scheduled something else. These totals cover the current allocation. Missing CPU samples use elapsed time and carry an estimate label. An idle interval can show zero even after a slow launch.
- **Resident** shows RAM currently mapped into a worker. Processes can share pages. **Mapped** includes virtual space that may never occupy RAM. Each worker has a 256 MiB address limit. **Pipe** counts the last encoded request and reply with their length headers. The host reports unavailable observations separately. These limits give no machine-wide or real-time guarantee.

A validated edit can leave a [private recovery draft](#reopen-a-private-draft). Live references and temporary work can disappear on a stop. A draft cannot confirm a service write. If a save reply went missing, choose **F10 → Reconcile save** before trying again.

With the [restricted fixtures](#install-the-restricted-desktop-fixtures), inspect the desktop budget in line mode. Look for two workers including Home and a separate CPU row for each.

```sh
printf '%s\n' enter next enter enter host previous previous enter quit |
  "$bin/tn-app" --demo --packages "$bin/packages" --line
```

The optional [game and film exercise](../../experiments/graphics/media/README.md#share-the-map-texture) lets you lend the space used by a picture while keeping a settlement open. The installed forms use the [worker policy](../decisions/0104-desktop-budgets.md).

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
python3 -B runtime/tn-app/linux/install.py "$bin" --participant
```

Follow [Start a personal network](../../GETTING_STARTED.md#start-a-personal-network) through creation and discovery of the notes collection (`tn collections`). In each terminal put `$PWD/target/tn-personal` first on PATH. In terminal 2 run `tn-agent serve --desktop` when starting the agent. In the participant terminal run the following.

```sh
tn-app --network home --tui
```

Select `once personal` or `remember personal` on the agent console. The [agent policy](signing-agent.md) binds the installed executable to that persona under the selected network's issuer key and GUID. To switch, exit and reopen with `--network home --different`. The host verifies the selected credential on this network. When you open another network for the first time, choose the persona enrolled there. Returning to Home restores its remembered selection and its own drafts.

Open **Notes** on Home. Type a first line you’ll recognize and choose **Save note**. Review the host prompt and check the signature request on the agent console. This creates an item in the active persona’s `notes` collection on Home. **The IDS operator can read this inline note.** Saving it does not publish it.

Choose **New note** in **Navigation** to start another. To revise a saved note, choose **Open saved notes**. While **My notes** is visible you can **Refresh notes** or select a row to read it. Opening a note or typing in **Editor** hides the list. Edit the saved note and choose **Save changes**. For a choice of editors, use **Resources → List my notes**.

If you [remember listing and reading](#make-a-local-permission-rule), opening Notes directly on Home brings up **My notes** whenever the editor starts empty. Press Enter to open the first item or Tab to move through the list. A recovered draft takes priority.

The desktop shows up to 32 entries without opening each note. It keeps a private record of the first lines of revisions you open or save with this release in this profile. Those entries come first, in order of most recent use. Other entries follow in provider order and show a text number and revision until you open them.

A draft in **Personal** stays on this device. If Notes recovers unsaved text on Home, **Save note** creates a separate item. Reopen the saved note to edit the original.

Before approval you can inspect the editor and the host's service requests with `tn-app releases inspect "$bin/packages/notes.tnapp"`. The [text adapter](../decisions/0078-runtime-tasks.md) uses a separate signing task for each operation. The host resolves the notes collection through the IRS. Listing opens a collection list circuit. Reading opens a circuit for one item. A revision lets the host check the previous record and submit the approved text for that same item. Creation only needs submission. The agent can check the mode and destination of each introduction and the exact record it signs. The IDS enforces the private list of allowed operations.

An unresolved save blocks another write in the same context. Use **F10 → Reconcile save** to check for the exact signed record. A match confirms it without sending again. A later or competing revision stays in place. Use **F10 → Review competing saves** to see a private copy of the earlier submission. An unavailable result leaves the request pending. A pending proposal alone cannot tell you whether the edit reached the provider. Even if a quota refusal leaves the proposal unresolved, making space and running reconciliation will only inspect the record. The [restart exercise](../../tests/application-runtime/notes.py) uses two local networks, an interrupted host and the participant CLI to check the result independently.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps notes
```

### Make a local permission rule

On the first **Save note** or **Open saved notes** approval, press **c** to let this release list, read, create and revise notes across restarts. In the graphical desktop, use **Notes access**. The choice covers existing and future notes. It lets the editor submit changes without another desktop review of the text.

Scroll through **Host approval** with **Down** to see the choices. **a** appears on a list or read and **w** on a create or revision. The item choices **s**, **r**, **b**, **p** and **x** appear when reading or revising an existing note.

| Key | Line mode | Effect |
| --- | --- | --- |
| **y** or **n** | `yes` or `no` | Allow or deny just this request. |
| **a** | `notes-read` | Always allow listing and reading notes. |
| **w** | `notes-write` | Always allow creating and revising notes. |
| **c** | `notes-both` | Remember both permissions together. |
| **d** | `notes-block` | Block both groups for this app across providers of this notes collection. |
| **s** | `session` | Allow this operation on this item until you change context or exit. |
| **r** | `remember` | Save the same permission in the private desktop profile. |
| **b** | `block` | Deny this operation on this item, including later attempts. |
| **p** | `block-provider` | Block this release's text operations at this IDS across items. |
| **x** | `block-app` | Block this release's text operations across items and providers. |

A collection allow belongs to this desktop profile, network, persona, exact signed release and the assigned IDS credential. On first use the host learns the credential from the verified request. A different release or provider needs new consent for collection access. An item permission follows one item across revisions at the same IDS and can [follow a verified update](../decisions/0086-application-releases.md). The agent still checks signing requests.

Open **Permissions → Manage local rules**, select a rule and press **y** to remove it. **c** saves two rules so you can remove write access and keep reading. Check for separate item rules too. The default editor and remote grants stay in place. A block wins over a question, and a question wins over an allow. Remove a saved **Ask** or expired rule before relying on a session allow for the same operation. The desktop stores persistent rules separately from exported preferences. In the simulation, blocks last only for the session.

On a Directory lookup or simulated purchase prompt that offers **b**, the block covers that operation for the release across directories or desks. A purchase block still lets you check stock. None of these controls shuts off all network access. A listing by Resources and a read by Notes belong to separate releases.

#### Narrow a saved rule from another terminal

Use the same profile directory you gave `--profile`, or the default shown here. The command lists saved rules across the profile, including private identifiers. Session choices live only in the running host.

```sh
profile="${TN_HOME:-$HOME/.tn}/app-host/desktop"
tn-app rules "$profile" | python3 -m json.tool
```

Set `RULE` to the `id` of a remembered read. To check it against a [saved session](#review-a-saved-desktop-session), run `tn-app rules "$profile" preview "$RULE" "$reports/desktop.json"`. The result lists possible outbound matches and gaps. The report omits provider keys, so a matching ID alone cannot establish that the credential matched.

Choose one change. Every saved change invalidates all the listed IDs. List the rules again before another edit.

| Command | Effect |
| --- | --- |
| `tn-app rules "$profile" ask "$RULE"` | Require another host question. |
| `tn-app rules "$profile" until "$RULE" "$(( $(date +%s) + 3600 ))"` | Limit the allow through that Unix second, then ask. An existing deadline can only move earlier. |
| `tn-app rules "$profile" block-provider "$RULE"` | Replace the item rule with a block on this release's text operations at that IDS. |

If you block the provider while a read is waiting, the host rechecks the saved rules before delivering the result. The IDS may already have seen the request. Earlier copies survive. For an interrupted write, **Reconcile save** remains available to check what the IDS accepted.

### Inspect this session

Choose **F10 → All activity** or **System Manager → Activity** for this network and persona. Select an observation to see the action, requests and outcomes. Esc retraces your selections. In Permissions, select an app, service or item and press Enter on a total to inspect the contributing actions. Use **F12** inside an editor to [inspect its release](managers.md#inspect-a-save). Each desktop sees its own activity. Jo can see that Reader received the text of Mira’s post. Mira cannot tell who saved a copy.

If you opened Notes from Resources, you can inspect **Permissions** and **System Manager** while editing. Press Esc to return to the same editor. Opening a different installed app ends that editing task.

A one-time approval lets the desktop perform that particular operation for Notes. To give Jo access to a private item, use a [reader grant](tn.md#preview-and-withdraw-an-item-grant). Jo can keep a copy after withdrawal. A [public feed](#post-to-your-personal-feed) needs no individual grant. Following a feed saves its address for manual refresh.

Open **Permissions** from the sidebar. Under **On this device**, choose **Manage local rules** to review or remove a rule, or **Active now** to check playback and jobs.

Under **Review this session**, choose the question you have in mind.

| Question | Open |
| --- | --- |
| What did Publisher do? | **By application → Publisher** |
| What reached the Directory? | **By service → Directory** |
| Which apps worked on the same item? | **By item**, then the item reference |
| What evidence supports a claim? | [Inspect Trust](inspect-trust.md) |

Esc returns to the same choice. You can still reach the combined review menu through **Ctrl-O → Permissions**.

After answering a text read or save, choose **Permissions → Last text request**. **Could** checks the signed installation against this desktop. **May** evaluates the current local rule for the selection and shows a known approval deadline. **Has** reports what the host recorded for this request. **Active** checks the original editor instance, including pages in history. Scroll down for the owner, provider and recorded steps. A one-use read can show both “text handed to Notes” and “host asks again.” Opening this screen sends nothing to the agent or the IDS.

To review the session for Notes, open **Permissions → By application → Notes**. Start with the newest save. The review identifies one-use, session and remembered permissions and distinguishes a blocked operation, provider or release. Older reports can show only a general host decision. The number at the left groups the host's decision, the collection lookup, any previous revision read, the agent request, the pending journal and the submission. An acknowledgment from the agent means the client checked a signature. **Accepted revision** appears only after the client verifies an IDS response. Seeing the same signed revision during reconciliation adds a read. It cannot tell you how many times a previous process tried to send it.

Follow **Setup**, **Work** and **Cleanup** within an action. A read-only Notes release can request `ReadText` and have it admitted at launch. If it tries to create a note, the review shows the undeclared `CreateText` refusal before any approval dialog. A live read still needs your permission. The IDS accepts a limit for the selected item and checks the read itself separately. [The counts](../../crates/trust-client/src/activity/authority.rs) include each observed decision and use across these steps. **Unobserved** means the review has no evidence for that state. Closing the local circuit says nothing about expiry or withdrawal at the provider.

Select **By service → Identity data services** to see the actions that contacted an IDS and the host's attribution of each step. A listing from Resources belongs to Resources even if you next choose Notes. A list that only the host's picker sees belongs to the host. **By item** lists references using the profile's item scope digest. Select one to review all matching actions. These views include the related local steps. The recipient on each row tells you who participated in that step.

**Active now** reads the host's player state and last job observation. An offline provider leaves the status uncertain. Use Activity to request a refresh or cancellation. Stopping a player here does nothing to cancel a provider job.

The trusted desktop keeps up to 512 [typed observations](../decisions/0077-local-activity.md) for this session in memory. Starting another persona clears the session review. Home and editor components cannot request the history. The timestamps, GUIDs, revision digests and release references can still identify relationships. Use `--no-activity` to disable the optional history. This leaves confirmation, the signing agent's mandatory audit, the pending write journal and the live controls in force.

The review works from the local buffer and adds no network request or agent prompt. A new session cannot inspect the previous buffer. Check the start time, gaps and dropped event count. The desktop does not collect startup traffic, external programs' work or the agent's independent decisions. Use the [manager review](signing-agent.md#review-signing-decisions-offline) for the agent and [command reports](tn.md#review-one-read-or-write) for `tn`.

| Adapter | Evidence in this review | Coverage limit |
| --- | --- | --- |
| Notes and Resources | Host decisions, local drafts, list, read, signed submission, inspection | A crash can leave only the pending journal. |
| Reader and Gazette | Follow, refresh, historical verification and observed supplier calls | A saved follow opens no subscription. Extraction and opening a separate reference have their own boundaries. |
| Publisher | Saving, checking, releasing and suspending editions, placement disclosures and local handoffs | A verified publication cannot tell the publisher who read it. |
| Channels | Listing, signed reads, sends and text deliveries | Private follows need manual refresh. SDK watches expose their own start, poll and stop observations where attached. |
| Panels | Local estimate edits, confirmed fields, writes to the simulated desk's outbox, verified receipts | Writing the file cannot establish when the desk collected it. Charges are simulated. |
| Files and Viewer | Caller, approved file work, IDS calls, verified supplier bytes and local block hits | Byte totals describe the verified blocks at this client. Failed deliveries, helper operations and metered screenings can have missing evidence. |
| Sessions | Local player and simulated provider status | The provider can change its state between observations. |

### Review a saved desktop session

To keep the current buffer when you quit, choose a new file in a private directory. The desktop writes plaintext JSON with mode 0600. Changing persona clears the earlier buffer. An interrupted host can lose the whole report. A failed export leaves the result of a save intact.

```sh
reports=$(mktemp -d)
tn-app --network home --activity-report "$reports/desktop.json" --tui
```

Save a note in Notes, then quit. Use the selected network and subject GUIDs in `NETWORK` and `SUBJECT`. The [same offline filters and counts](tn.md#review-saved-activity-offline) work with either program. The review opens no desktop profile, application, agent or provider connection.

```sh
tn-app review "$NETWORK" "$SUBJECT" "$reports/desktop.json" --app Notes --trace | python3 -m json.tool
```

If you also have a protected daily summary, [inspect or clear a retained copy](../protocols/activity.md#inspect-and-clear-a-retained-copy) with `tn-app retained`. Clearing one installation leaves other copies in place.

Look for a `Submit` attempt under the save action. A verified acceptance identifies the revision and signed digest. A later inspection of the same revision can settle a lost reply without adding a second edit. The [Observe exercise](../architecture/host-interface.md#offline-snapshot-fixture) shares only saved Notes outcomes with a separately approved viewer.

### Publish and read an edition

Start with the [participant installation](#save-a-note-on-a-network) and a selected persona. Start the local node with `tn start --records` for Directory access. Include `--archive` to store recordings. With the participant CLI create any missing collections once.

```sh
tn collection create tn-publications --schema tn/publication/1
tn collection create tn-works \
  --schema tn/work/post/1 --schema tn/work/markdown/1 \
  --schema tn/work/jpeg/1 --schema tn/work/png/1 \
  --schema tn/work/webm/1 --schema tn/work/file/1
tn collections
tn private create reading
tn publication home
```

Keep the GUID of the dedicated reading collection as `READING`. In the agent terminal restart the agent with the options you need. The desktop gets no manager access.

```sh
tn-agent serve --desktop --publications --reading-collection "$READING" --files
```

In the participant terminal open `tn-app --network home --shortcut Publisher --shortcut Reader --tui`. To use the library, first [set up Files](files.md). For an existing public edition, skip to Reader.

#### Post to your personal feed

Open **Publisher**. Choose **Personal feed** to use your home address. For a separate feed, type `Orchard` in **New feed name** and choose **Create public feed**. Check the name, audience and what your server will do. If you see **Make your publications discoverable?**, review which server locations will be public. Setup sends no post. The first post creates the public list.

Write in **Post**. Choose **Post publicly to Orchard** or the corresponding button for your feed. Anyone can read and keep that text. **Posted to your feed** confirms that both the post and its listing are public. Write again in the same place. With unchanged terms the desktop needs only that one action per post. Your signing agent can still ask independently.

Use **Switch feed** to change destinations. Each feed keeps its own draft, including across restarts. In the terminal Enter adds a line and Tab moves to the button. The terminal preserves UTF-8 input. It expects narrow Latin letters and displays unsupported characters as escapes. If a letter or emoji pushes text out of its column, start the desktop with `TN_TERMINAL_ASCII=1` to [show non-ASCII field values as escapes](../experiments/presentation-unicode.md). The window supports native text selection.

Choose **Show my feed link**. Approving lets Publisher see your permanent address. It gives Jo no private access. When **Feed link** has focus, **Ctrl-Y** copies the whole value, including parts wrapped onto other rows. **Page Up** and **Page Down** scroll a long form. If the focus marker moves off the screen, press Tab once to bring it back.

The host keeps a copy until this desktop exits. It also asks the terminal to update the clipboard using OSC 52. Some terminals ignore that request. To paste within this desktop, open **Reader**, focus the empty **Address** field and press **Ctrl-V**. To share across desktops use your terminal's paste command, the [lab's private paste buffer](../../tests/netlab/README.md#send-your-first-post) or the line-mode copy below. The command `tn publication home` gives only the personal feed address. Pasting only edits the field. Choose **Read public edition or work** to request the feed, then open a post.

In line mode start with `activate 25` for the personal feed, or `change 118 Orchard` and `activate 26` for the new feed. Review the setup and any location request. After setup, `change 116 Plums are ripe.` edits the draft and `activate 20` posts publicly. Use `activate 21` in Publisher and review the address question. After approval, `copy 24` prints one `Copied ADDRESS` record. Use `paste-address` in Reader's empty field in the same process. Neither guest can read the clipboard.

To keep the feed, enter your private reading collection GUID and choose **Follow privately**. Save the returned follow key. After reopening Reader, use that key and **Refresh public follow** to check for new posts. The host asks separately to open the private reading record and look up the public feed. Updates require a manual refresh.

If the feed changed on another desktop, check the new terms before continuing. If the post is already public by link, cancelling the list update leaves it readable at that address. Choose **Post publicly** with the same draft in the same feed to resume. After a missing reply, choose **Check last submission** first.

Publisher keeps a personal feed and up to seven named feeds per profile. Each small feed holds eight links. Names use up to 40 English letters, digits, spaces, periods, hyphens or underscores and start with a letter or digit. A name like `Orchard` selects the same address for this persona on another desktop. Capitalization matters. The composer leaves unpublished changes, private lists and mixed programs alone. Choose **Advanced publishing** for larger selections with Archive storage or for individual works. **Back to my feed** returns to your separate post draft.

#### Publish a selection

1. In **Publisher** choose **Advanced publishing**. Keep `home` or enter your stable publication address. Enter its current revision, initially zero. Choose `single`, `set`, `ordered_list` or `feed`. Enter a title and stable entry ID. Give each reference in the same entry a distinct name. The first row supplies the entry title and summary.
2. Choose **Write text**, save in the editor and return the item. **Read selected text** needs its own approval. For a recording choose **Choose from Files**, open the library, select its row and use **Return selected file**. You can also enter a canonical IDS address and choose **Add target address**. Use `follow` to drop a revision pin. To attach a review, enter an exact target and review text, approve a public or direct review, then set **Attach signed review** to `yes` before adding it.
3. Choose **Preview edition**. Review the relationships and the full signed content before approving. References to private files carry no tickets. If the reply is lost, use **Reconcile submission** in the same profile. After reopening a draft remove expired selections and pick them again. The editor allows nine references within the draft size limit. Larger documents and selections with more than eight links use IDS streams. To make a streamed selection releasable, start Publisher with `--supplier ARCHIVE_GUID` before signing it. Approve preparation, then check the exact Merkle root and selection before signing. Keep this profile and its local release material.
4. Put the accepted exact URI in **Public decision address** and enter the previous release sequence, initially zero. Choose **Release or restore exact edition for everyone**. Approve inspection at the IDS. If asked **Make your publications discoverable?**, review the server location for this edition. Sharing it lets people find the server. The edition still needs your approval before anyone can read it publicly. For a Merkle edition approve one year of zero-price storage at the first selected Archive. Stopping here leaves encrypted blocks with the supplier. At **Publish Version** check the assignment, previous sequence and complete selection. Anyone who obtains the release can keep a copy. To seed, specify the public address and a Directory GUID. [Public release](publications.md#release-an-inline-selection) and the [Files link](files.md) need separate decisions.
5. In **Reader** or **Gazette** enter the stable address. Choose **Open directly** with access to the IDS or **Read public edition or work**. For a streamed public selection, start the reader with `--supplier ARCHIVE_GUID`. Reading or refreshing can request the list's blocks at zero price. Opening the list fetches none of its targets. Leave Directory empty for a fresh lookup. For a mirror enter its GUID and the permitted age in seconds. Use **Show page** for additional text. **Group open editions** compares references locally.
6. Enter the dedicated private collection GUID to follow. Save the returned key. Paste that key in either reader, choose a refresh and review the destination. For a reading mark, open the entry, supply its ID and leave the state key blank the first time. Use the returned state key to update or read that list later.
7. To keep a public copy enter the exact address and, for a streamed work, the approved Archive GUID. **Save public copy** verifies the proof and bytes. Restart with `tn-app --network home --offline --shortcut Reader --export NEW_FILE` to verify a historical copy and approve plaintext extraction separately. The path must be unused. Historical verification cannot check current withdrawal.

To suspend a release, enter its exact or stable address and latest public sequence. Choose **Suspend release** and approve inspection. At **Unpublish Version**, check the current exact URI and provider. If a replacement wins while the prompt is open, the desktop shows the newer choice when it can verify it. A later race can still leave an uncertain outcome. **Reconcile submission** checks the latest pending decision once any outstanding IDS submission is resolved. Only the same assignment, next sequence and matching release or suspension confirm the decision. This check sends no new change and makes no storage order. Disclosed keys, mirrors and saved copies may survive.

For a picture you already released, [Inspect Trust](inspect-trust.md#compare-the-two-photo-fixtures) illustrates the difference between a promise to delete a working copy and a recipient's later statement about it. Those examples send nothing.

Open **Permissions → By application → Publisher** to review saves, shared server locations and public decisions. **Server location shared** means people can find the server. Each location has its own confirmation in the activity list. An IDS acknowledgment confirms a saved revision. A verified public sequence shows the release or suspension the service signed. The same observation can recur without a new edit. This desktop cannot establish who read or retained a copy.

Open **Permissions → By application → Reader and Gazette** to review public lookups, opening references, saved follows, refreshes and historical reads in this session. A text handoff means the local worker accepted a page of text. Saving a follow writes a private record. It starts no subscription. A refresh first opens that record through your IDS and the signing agent. Decline the second prompt to stop there. Approval lets the host recheck the record, disclose the target to the selected service and save any change. A mirrored lookup can return a valid signature and still fail the local history check. See [separate controls for change notices](publications.md#send-and-receive-change-notices) for an arrangement where each side can stop independently.

For streamed editions the review separates Archive quotes, fetch requests and verified bytes. An unchanged edition needs no more blocks. **Historical** checks a saved copy locally and asks the agent to confirm the selected persona. It contacts no publisher, Directory or Archive. Saving a public copy and extracting plaintext are outside this view.

The [service exercises](../../tests/application-runtime/README.md#verify-publications-and-reader-replacement) use fresh installations. See the [independent participant commands](publications.md) for inspection, private sync and reader moves.

### Publish a post and a recording together

Use the [publication setup](#publish-and-read-an-edition) above and choose **Advanced publishing**. Keep both collections with providers you trust to read their contents.

For recordings or files, run a node with `--archive`, import the originals in [Files](files.md) and set `ARCHIVE` to a zero-price supplier GUID. Use a [playback installation](#install-the-restricted-desktop-fixtures) for photo display, flattening or playback. A short post needs neither the supplier nor the playback helpers.

```sh
tn-app --network home --shortcut Publisher --shortcut Reader --supplier "$ARCHIVE" --tui
```

In Publisher, `home` in **Destination** means your own home publication on the selected network. With `feed` selected, this is your personal feed. The audience shown here describes a public release. Anyone who can reach the service can read it. Saving alone leaves the public version unchanged. The provider can read a saved post. This form has no community or group audience control.

1. In **Publisher** keep `home` and `feed`. Enter a title, entry ID `friday` and reference name `notice`. Type “The north door is locked. Use the garden entrance.” in **Post**.
2. Choose **Publish post for everyone**. Approve saving the post. The first time you see **Make your publications discoverable?**, review the servers for your feed and works. Declining here keeps your draft local. Approving shares the listed locations and saves the post. Decide separately whether everyone can read it. **Save post without releasing** skips both public decisions. Once saved, the draft cites the exact post and **Public decision address** holds its link. The feed has yet to change.
3. Keep `friday`, set the reference name to `concert`, and choose **Choose from Files**. Unlock, select the recording and return it. Choose **Make a separate work from selection**. Check the original, byte count, digest and new root before signing. This copies the bytes, including embedded metadata. The original's file name and read keys stay private. Existing permissions stay the same. For a post from a chosen text editor, use **Write text** or **Choose text** and the same copy action.
4. Keep the new exact address. Enter its own previous release sequence, initially zero. Choose **Release or restore exact edition for everyone**. Approve the storage term, then the public key release. Add a UTF-8 `.md` or `.markdown` article, photograph or arbitrary attachment by repeating steps 3 and 4 with distinct reference names. For a JPEG or PNG you can instead choose **Make a flattened photo from selection** before signing. Check the grayscale preview. This creates a color PNG on white up to 960 × 720, omitting original metadata. The pixels themselves can still reveal personal details.
5. Choose **Preview edition**. Review the list, including any private addresses it mentions. Approve the list and release its own exact address using its own counter. Share the stable feed address for updates, or an exact work address for one cut. To correct the post reuse `friday` and `notice`, enter its current **Expected work revision** and **Expected release sequence**, then publish again. Update the list at its current **Expected revision**. The existing entry ID keeps the correction from triggering another new-entry alert.
6. In **Reader** enter the feed address, choose **Read public edition or work**, then **Open friday / concert**. Review the author's current public decision and the separate delivery prompt. **Return to last list** recalls the previously opened edition. Use **Next page** for more text or references. You can also paste a work address directly. Reading or following a list fetches no work blocks.

Markdown appears as plain source with line breaks. Links, images and HTML in the text stay inert. The desktop accepts work copies up to 128 MiB. It displays JPEG and PNG inputs up to 32 MiB, 16,384 pixels per side and 16 megapixels, and plays [supported WebM](#play-a-selection-in-the-desktop) up to 64 MiB. Other files require `--export NEW_FILE`. With that option the reader offers verified original bytes for any work. Use a new path for each export. To replay a **Save public copy** recording, reopen the same profile with `--offline`, enter its exact URI and choose **Verify saved copy**. Approve historical playback. No new order or withdrawal check occurs.

To include a protected recording instead, [make a named Files share](files.md#give-jo-a-link) and cite its ordinary share address. Keep its link file private. Reader accepts that file separately through `--private-link PATH` and checks the current grant.

Publisher checks which server locations are already public. If a server changes or only one location was shared, it asks about the remaining locations. Sharing a location leaves drafts private, and the location stays public even if you decline to publish. You can share them individually under **Advanced settings** using **Share publication location** or **Share works location**. If sharing stops halfway through, retry publishing to check which locations still need approval.

If you see **Post saved. No release sent**, use **Release or restore exact edition for everyone** with the post’s exact address already in **Public decision address**. This releases the saved revision without signing another edit.

After a lost reply, choose **Reconcile submission**. Resolve outstanding work and list submissions first, then public decisions. With nothing pending, the host offers to put the most recent accepted work back into the draft. Check the entry and reference name before replacing an existing row. This local recovery cannot tell you whether the work is currently public.

Use [a community desk](communities.md) for changing membership. Give Reader `--community DESK` and the ordinary program address. The host asks before disclosing interest and again before requesting the key. Choose one of community access, a named private link or a guest identity per launch.

### Remember an editor

Add `--library --profile "$work/profile"` to the restricted `--demo --packages "$bin/packages"` command to try a disposable library. The host creates the private profile if absent. Use one desktop process per profile. Without a profile, choices last until exit. Home belongs to this installation. Handler choices include the network pin, subject, verb and representation. The menu identifies the fixture publisher and the inspected release by version and digest prefix.

Open Resources, choose List my notes and allow one listing. Choose Edit text 1 r1. Select **Remember** for Notes. Choose **Read original**, decline, then try again and allow once. Go back and select another note. The host opens the remembered editor. It asks again before reading. Press **F3** on an edit action (`open-with` in line mode) to override the default. In **F10 → Default applications** choose Always ask to clear one choice. **Ctrl-O → Permissions** shows the last request in this demo and where the host consumed it. A provider grant would have to be withdrawn at the provider.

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

Run the [service exercises](../../tests/application-runtime/README.md#verify-publications-and-reader-replacement) through the installed IPC launcher. `apps publications` follows Mira's edition through interruption and a stale mirror. `apps story` uses Sidebar and Notes. Use `apps matrix` to repeat the invitation with a fresh network and separate vaults for each of the four Home and editor pairs. Nightingale changes Home with the invitation open, declines a reference to Dragon's photo and approves her own. The agent permits the host to use a selected persona. Jo verifies the public invitation independently after the host exits.

Jo needs the private Files link to obtain the recording. He downloads a copy in Viewer. Stopping the share prevents another opening. Viewer can still play its authorized local copy offline. A separate suspension withdraws the announcement.

### Play a selection in the desktop

Use a [playback installation](../../runtime/tn-app/linux/) with its sibling helpers and inspected packages. Start with a trusted four-second film in a fresh directory. Use the same path for `bin` as in the installer.

```sh
work=$(mktemp -d)
bin="$work/bin"
python3 -B runtime/tn-app/linux/install.py "$bin" --playback
sh tests/media/short.sh "$work/film"
"$bin/tn-app" --profile "$work/profile" --shortcut Player \
  --film "$work/film/film.webm" 4 --tui
```

Press Enter on Player and choose **Browse recordings**. Allow one list of labels and durations. Select a recording and choose **Play selected**. The host asks before opening the file. You can repeat `--film PATH SECONDS` for up to nine trusted inputs. To replay an authorized copy, [open the saved recording](#play-a-saved-recording-offline). The [keyboard controls](#check-what-keeps-running) remain available during playback.

For a line transcript replace `--tui` with `--line`. Send `enter`, `activate 1`, `yes`, `activate 100`, `activate 2`, `yes`, `wait` and `quit` on separate lines. Button 100 selects the first recording. Button 101 selects the second.

### Check metered delivery in the service lab

Use [the live service exercise](../../tests/application-runtime/README.md#check-a-live-screening) to test paid delivery with disposable wallets and virtual devices. The lab supplies the operator and cache adapters. In a metered session **Play selected** opens a host menu. Choose **Quote**, **Request admission**, **Play**, **Delivery status** or **Reconcile receipts**. Only a host approval releases the selected summary to the player. Admission, purchase, supplier disclosure and spending are separate decisions. The desktop asks again before a paid seek.

### Check what keeps running

Use the [restricted host](#install-the-restricted-desktop-fixtures), [media build prerequisites](#play-a-trusted-local-film) and FFmpeg. Build the presenter with virtual outputs for this unattended exercise.

```sh
python3 -B runtime/tn-app/linux/install.py "$PWD/target/tn-virtual" --test-devices
python3 -B tests/application-runtime/activity_check.py target/tn-virtual
python3 -B tests/application-runtime/installed.py "$bin" target/tn-virtual
```

For a visible window install the playback helpers with real devices. Supply one trusted local WebM file in the supported format and its duration.

```sh
bin="$PWD/target/tn-display"
python3 -B runtime/tn-app/linux/install.py "$bin" --playback
sh tests/media/short.sh "$work/film"
"$bin/tn-app" --demo --packages "$bin/packages" --library \
  --film "$work/film/film.webm" 4 --test-provider --tui
```

Open **Applications → Sessions**, choose the film, then select Play and approve. Open another section with F2. The footer keeps the original persona. **F6** stops, **F7** pauses or resumes, and **F8** and **F9** seek two seconds back and forward. In line mode use `pause`, `resume`, `seek 2` for an absolute position, `stop` or `wait` to let the session run to completion. The same controls work in [Viewer](files.md#open-a-recording-after-files-closes). Closing the responsible instance, switching persona or losing that worker ends the session. Keep the terminal focused to control the session.

Choose **Start test job** and approve a separate operation. Open Activity, leave it and return. The in-memory test provider reports its own status and cancellation result. Each job expires after 60 seconds. In line mode `disconnect`, `reconnect` and `expire` exercise the test provider. Refresh to see its answer. A different persona has no access to the original job. No paid work takes place.
