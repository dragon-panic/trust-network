# Try the local application runner

Running `tn-app` without arguments starts **Simulation** on Linux. It includes two trusted lists, a small Rust script and an in-memory presenter. An optional worker runs the same interaction as a trusted Wasm fixture. You can see which item would play, follow the clock and try refusing a request. The default build runs the Rust script directly. The optional [local player](#play-a-trusted-local-film) opens a video window and uses a separate decoder. The [cached Kerux walkthrough](#play-cached-kerux-films-offline) pairs a signed app with a private library. The simulation needs no network, signing agent, wallet or configured home.

The optional [Files and Viewer installation](files.md) uses a separate resource interface, an agent and the selected persona’s IDS library. The simulation and screening commands below use the standalone interface.

## Take a seat

From the repository root, with [Rust and cached dependencies](../../GETTING_STARTED.md#build-on-linux), build the binary once. Try it from an empty directory.

```sh
cargo build --locked --offline -p tn-app
app="$PWD/target/debug/tn-app"
work=$(mktemp -d)
(cd "$work" && "$app" --tui)
```

Use an ANSI terminal with at least 26 columns and 9 rows. Press **Down** to select *The ferry*. Resize the terminal. The marker stays on row 2 and the start count stays at zero. Press **Enter**. The host replaces the list with its own question about item 2, duration 04:00. Press **y** to start.

Watch the seconds advance. Press **Space** to pause, **Space** again to resume and **Esc** to stop. The list still points to *The ferry*. You should see `Stopped` and `Starts 1`. Try **Tab** for bird calls with shorter durations. **q** exits.

## Line mode

Run these commands in the same shell. The first opens an interactive prompt. Type `quit` to leave. The second replays the example without a terminal.

```sh
(cd "$work" && "$app" --line)
printf '%s\n' 'select 2' redraw play yes 'tick 12' pause 'tick 5' resume stop quit |
  (cd "$work" && "$app" --line)
```

Each command prints a complete view. In simulation the clock advances only on `tick`. These are the last four host status lines.

```text
Host  |  Paused 00:12 / 04:00    Starts 1
Host  |  Paused 00:12 / 04:00    Starts 1
Host  |  Playing 00:12 / 04:00    Starts 1
Host  |  Stopped    Starts 1
```

With no mode flag, the binary uses the keyboard interface when both input and output are terminals. Redirecting either selects line mode. Piped commands can approve playback, including real media. Use only trusted input.

## Controls

| Keyboard | Line | Effect |
| --- | --- | --- |
| Up, Down, k, j or a row number | `previous`, `next` or `select 2` | Select a row while idle |
| Enter | `play` | Ask to present the current item |
| y or n | `yes` or `no` | Approve or deny this one request |
| Space | `pause` or `resume` | Hold or continue the same session |
| Clock advances automatically | `tick 5` | Advance five simulated seconds while playing |
| Esc or s | `stop` | Stop playback or decline a pending request |
| u | `availability` | Toggle the presenter off or on |
| Tab | `switch` | Alternate between Library and Bird calls |
| r | `refresh` | Reopen the list with fresh item references |
| Ctrl-L | `redraw` | Draw the current view again |
| q, F10, Ctrl-C or Ctrl-D | `quit` or end of input | Close the app |

Below the minimum size, enlarge the window to continue. Stop and exit still work. The keyboard interface restores the saved terminal settings and leaves the alternate screen on normal exit. It also attempts restoration on I/O failure. A forced process kill can bypass cleanup. Use `stty sane` if the shell stops echoing input.

## Try to reuse an approval

```sh
printf '%s\n' play no yes availability play availability yes play refresh yes play yes switch quit |
  (cd "$work" && "$app" --line)
```

The first `yes` follows a denial. The second follows an unavailable presenter. The third follows a revision change while the question was on screen. Each leaves `Starts 0`. Only the final `play` and `yes` start a session. Switching to Bird calls cancels playback and leaves the cumulative count at one.

The [host](../../applications/tn-app/src/host.rs) issues distinct references even when the labels remain identical. It checks each [script reply](../../applications/tn-app/src/script.rs) against the ordered rows, current selection and activated control. The approval screen shows only host data. Switching, refreshing, disabling presentation or exiting cancels pending approval and active playback. A late event from an old session cannot restart it.

The [renderers](../../applications/tn-app/src/render.rs) escape controls and non-ASCII characters visibly. Long row labels can be shortened to keep the duration and selection visible. Only developer fixtures can run. A signature never grants permission to read or play an item.

## Run the trusted Wasm fixture

The optional worker embeds a fixed Wasm component. Build it beside the host in a directory you control. Use the [workspace setup](../../GETTING_STARTED.md#build-on-linux) first. The standalone worker has its own lockfile. Fetch its dependencies once with network access.

```sh
cargo fetch --locked --manifest-path experiments/local-applications/Cargo.toml
```

From the repository root the remaining commands work offline with native Rust. No Wasm compilation target is required.

```sh
trial=experiments/local-applications
out=target/tn-component
cargo build --release --locked --offline --target-dir "$out" -p tn-app --features component
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/Cargo.toml" -p tn-worker
python3 "$trial/verify.py" "$out/release"
"$out/release/tn-app" --component --tui
printf '%s\n' 'select 2' play yes 'tick 12' stop quit | "$out/release/tn-app" --component --line
```

Look for **Simulation** and **Wasm fixture** in a wide terminal. Omit `--component` to compare the same interaction with the native script. The host launches only the sibling `tn-worker` for the component trial. Treat both executables as trusted. A fresh Wasm instance receives the previous view and one event on each call. The host validates the returned list and retains ownership of the clock and approval.

These commands build the baseline worker without OS isolation. The [restricted worker test](../../experiments/local-applications/README.md#test-a-restricted-worker) exercises Linux process limits on the same trusted component. The baseline worker refuses signed files. The [guest build](../../experiments/local-applications/README.md) describes the WIT, fixture digests and interpreter comparison. See the [measurements](../experiments/local-applications.md) for costs on one machine.

## Open a signed developer fixture

Use Linux with a C compiler, libseccomp headers and the same dependency caches as above. Build the pair together in a directory you control. The host verifies the signature and holds the inspected bytes across restarts. Only the restricted worker accepts those bytes, after installing its policy. It checks them against the exact component built into the worker before compiling. There is no fallback to another worker or native script.

```sh
trial=experiments/local-applications
out=target/tn-signed
cargo build --release --locked --offline --target-dir "$out" -p tn-app --features signed
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted
app="$PWD/$out/release/tn-app"
package="$PWD/$trial/fixtures/list.tnapp"
work=$(mktemp -d)
(cd "$work" && "$app" --signed "$package" --tui)
printf '%s\n' 'select 2' play yes 'tick 12' pause resume stop quit |
  (cd "$work" && "$app" --signed "$package" --line)
```

Look for **List | Test key** in a wide terminal. The signature uses a public test seed. Anyone can reproduce it. An unknown key or bad signature yields **Unverified publisher** and stops before opening a worker. See the [fixture format and refusal tests](../../experiments/local-applications/README.md#check-the-signed-fixture) and [authority boundary](../decisions/0030-local-application-authority.md).

A worker gets two seconds to start and compile, then 250 ms for a complete interaction. A failed first open exits. After a successful open, a timeout, lost worker or invalid response leaves the last good list on screen with **Application stopped**. The host cancels approval and playback. Press **r** or enter `refresh` to restart with fresh references, or quit. The keyboard interface checks for loss while idle. The line simulation checks again when you enter a command, before acting on it.

## Play a trusted local film

Use the [media build prerequisites](../../experiments/local-applications/media/README.md) and a Linux desktop with usable SDL3 video and audio devices. The commands build four sibling programs in a separate directory. Use the supplied developer film. This build has no clearance for arbitrary downloaded files.

```sh
trial=experiments/local-applications
out=target/tn-player
cargo build --release --locked --offline --target-dir "$out" -p tn-app --features media
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/media/Cargo.toml" --features display
work=$(mktemp -d)
sh experiments/kerux/kerux-fixture.sh "$work/short"
sh experiments/kerux/kerux-indexed-film.sh "$work/long"
"$out/release/tn-app" --signed "$trial/fixtures/list.tnapp" \
  --file "$work/short/film.webm" 4 --file "$work/long/film.webm" 40 --tui
```

Choose the second film and approve Play. A separate window opens. **Space** pauses and resumes. **Left** and **Right** move two seconds. **Esc** stops. Closing the window returns to the list. Use **q** in the terminal to exit. Replace `--tui` with `--line` and enter `select 2`, `play`, `yes`, `pause`, `resume`, `seek 10`, `stop` and `quit` to try the same controls. Wait for **Playing** after startup or a seek. The device clock drives both interfaces. A seek starts a fresh pair of processes and resumes playback. A local file seek decodes and discards the prefix.

The operator supplies up to nine regular files in display order and their exact whole-second durations (1–40). The host passes only row numbers, generic labels, durations and opaque references to the script. It checks file metadata again at open. Relaunch after replacing a film. Keep the files private and stable during playback. Metadata checks cannot protect against concurrent in-place modification. Playback requires the [fixed test profile](../../experiments/local-applications/media/README.md#private-process-interface). If a device, policy or film fails, the list stays available. There is no external viewer fallback. Omit `--signed` to use the native list.

## Play cached Kerux films offline

Use a Linux desktop with real audio and video devices. Cache the [main workspace](../../GETTING_STARTED.md#build-on-linux), [component](#run-the-trusted-wasm-fixture) and [media](../../experiments/local-applications/media/README.md) dependencies first. The [build script](../../experiments/local-applications/build-player.sh) assembles the desktop programs above and adds an installed source and the lab commands. From the repository root run

```sh
trial=experiments/local-applications
"$trial/build-player.sh"
work=$(mktemp -d)
python3 "$trial/prepare.py" "$work/library"
app="$PWD/target/tn-player/release/tn-app"
package="$PWD/$trial/fixtures/screening.tnapp"
"$app" --signed "$package" --source "$work/library" --tui
```

Look for **Kerux | Test key**, *Night screening* (40 seconds) and *The ferry* (4 seconds). Press **Enter** and **n**. The list stays open at zero starts. Press **Enter** again, then **y**. Watch the heading change to **Kerux / Screening** and the counter advance. Return focus to the terminal for **Space** to pause, **Space** to resume, **Right** to skip ahead, **Esc** to stop and **q** to exit.

Try the same library with `"$app" --signed "$package" --source "$work/library" --line`. Enter `play` and `yes`, then `pause`, `resume`, `seek 11`, `stop` and `quit`, waiting for each result. The adapter starts at the 10-second cut and the presenter skips one second. Substitute `"$trial/fixtures/list.tnapp"` for the package to try the other app. Both accept the same `--file` options. With no source either app uses simulated time and synthetic rows.

[Preparation](../../experiments/local-applications/prepare.py) creates a disposable lab, funds three households and buys two memberships for Jo at 100 test credits each. It copies the encrypted blocks locally and keeps the previously issued shares. The temporary lab and signing keys go away before the player starts. Keep the library private. **The shares can decrypt the films without the signing agent.** The application signature uses a public test key. Use only the supplied developer fixtures.

The [source](../../applications/kerux/examples/tn-source.rs) checks the viewer, signed pass, expiry and edition when listing and again on each open. Only an approved playback reads the share. Set `TN_HOST_CACHE` to the trusted installation's `app-host` directory to reuse verified blocks after those checks. Expiry also stops cached reads. An expired membership, changed revision or missing block cannot trigger a purchase or a remote read. A refresh renews item references for the same pinned list. Relaunch to read changed metadata. If the lab grants have expired, repeat preparation in a new temporary directory.

## Check the behavior

Run `cargo test --locked --offline -p tn-app` from the repository root. The [pseudo-terminal test](../../applications/tn-app/tests/terminal.py) uses Python 3.11 or newer. The [acceptance scenarios](../../features/applications/local_applications.feature) run the binary with an empty environment in a fresh directory. With the [offline launcher](../../tests/sandbox/README.md) installed, use `~/.local/bin/tn-ipc-test spec features/applications/local_applications.feature`.

Use `cargo test --locked --offline -p tn-app --all-features` for the [worker failure tests](../../applications/tn-app/tests/failure.py). The [restricted trial](../../experiments/local-applications/README.md#test-a-restricted-worker) checks the actual worker separately. The [offline screening test](../../experiments/local-applications/README.md#check-the-offline-screening) runs both guests on both sources with a locked agent and virtual devices.

## Inspect and install the Crop trial

The [sample project](../../experiments/local-applications/crop/src/lib.rs) exports a private [photo interface](../../experiments/local-applications/wit-photo/photo.wit). The guest receives dimensions, an optional previous rectangle and an optional manual selection. It can return a rectangle or decline. The host retains the pixels and checks the bounds. This trial accepts only the built-in fixtures.

Build the host and its sibling restricted worker on Linux with cached dependencies, a C compiler and libseccomp headers. Run from the repository root.

```sh
trial=experiments/local-applications
out="$PWD/target/tn-photo"
cargo build --release --locked --offline -p tn-app --features files --target-dir "$out"
cargo build --release --locked --offline --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted --target-dir "$out"
app="$out/release/tn-app"
cd "$(mktemp -d)"
"$app" --photo sample dev
"$app" --photo inspect dev/publisher.json dev/crop-1.3.tnp
"$app" --photo preview dev/publisher.json dev/crop-1.3.tnp
"$app" --photo install dev/publisher.json dev/crop-1.3.tnp kept
"$app" --photo open dev/publisher.json kept private-fixture
```

For preview, enter `yes` and then `12 14 60 70` for left, top, width and height. Installation asks separately. It creates a new directory with the package and a decision for that exact publisher, package digest and permission set. Opening runs the installed release. Enter the four coordinates again. The optional `private-fixture` selects a synthetic 128 × 96 image for a local grayscale preview. Without it the host uses the 128 × 128 example. A changed package needs a new decision. Try an overflowing rectangle like `120 120 20 20` on the example. Version 1.3 declines. Version 1.4 clips to eight pixels on each axis and requests an additional `propose-save` capability. A proposal cannot write an item.

For an independent build, [export the source kit](../../experiments/local-applications/README.md#export-a-standalone-editor-kit). It includes the private WIT and import checker. The worker continues to reject unlisted components.

The sample command generates a disposable publisher and four freshly encrypted packages. Keep the credential file separate. To check someone else's release you need an independently trusted publisher credential. Accepting a key from the same untrusted attachment would let its sender choose the identity you verify. The [fixture rebuild](../../experiments/local-applications/README.md#build-the-photo-fixtures) reproduces the executable components. Package digests change with the publisher and encryption.

The [three-home driver](../../tests/acceptance/archive_trackers/releases.rs) also uses `--photo receive PUBLISHER LINK TRACKER CACHE OUTPUT`. The operator chooses a local broker and approves the tracker GUID. The reader verifies the signed application item and requests missing SHA-256 addresses as hex lines on stdout. The broker supplies a four-byte big-endian size and that many bytes on stdin. A zero size reports pending delivery. This private trial limits each object to 4 KiB. It retains verified objects under their hashes and writes a new output file only after the entire signed edition passes inspection. Receipt never starts the worker. Keep the original link and cache to repeat verification offline. Anyone with that public link can read a copy they obtain.

## Choose an editor and share a result

You can run the other handler in the same sample directory. Type `yes` to approve installation. Press Enter when Square offers a centered crop.

```sh
"$app" --photo inspect dev/publisher.json dev/square-1.0.tnp
"$app" --photo install dev/publisher.json dev/square-1.0.tnp centered
"$app" --photo open dev/publisher.json centered private-fixture
```

For an offline Crop project the host can pass `private-fixture PROJECT` after the installed directory. The project is a JSON pair containing the source SHA-256 byte array and the saved rectangle. Enter a blank line to apply the prior rectangle. This fixture project stays local. Cross-application sharing uses signed IDS resources.

The [directory reader](../../applications/tn-app/src/garden.rs) checks the curator signature on an IDS document and the reviewer's signature on each review. A directory contains notes and links. It holds no application data. Two entries with the same review digest point to one signed review. A stable recommendation can lead to a release its reviewer has never used. Check the exact reviewed edition and verify the new publisher signature independently. Choosing a supplier and approving installation remain separate actions.

`tn actions --schema media/photo/1` lists local possibilities without opening a photo. The [trial host](../../applications/tn-app/src/studio.rs) matches the recognized profile definition, the Develop command and the input and output schemas to the approved handler. Selecting an installed app alone opens no item. A preference remembers a handler for one persona. Each new session requires a fresh selection. The picker takes an IDS item, so another application's sandbox files cannot be selected.

Square accepts an empty line for automatic framing. Its manifest excludes manual selection. Supplying coordinates fails in preview and after installation.

The [executable trial](../../tests/acceptance/resource_actions/studio.rs) drives the IDS picker and save prompts programmatically. The host keeps the selected revision, pixels, metadata and credentials. It passes dimensions, a prior rectangle if present and an optional manual rectangle to the installed component through the private `--photo develop PUBLISHER DIR` adapter. This reads one bounded JSON selection from stdin and returns inspection data and the proposed rectangle. The host checks bounds and renders the crop. Changing personas or applications, cancelling and closing invalidate the selection.

A recipe links to the exact source revision. Saving requires approval and a fresh read. If the original changes, select and review again. To share just the result, approve a new private rendition. It contains the cropped pixels, dimensions and an empty metadata map. Give the composer read access to that one IDS item. Recipients can keep delivered copies even after access is withdrawn. See the [measurements](../experiments/merkle-archives.md#compare-recommendations-and-switch-editors).

## Estimate with a downloaded price catalog

The [Panels component](../../experiments/local-applications/estimator/src/lib.rs) uses the same signed package and restricted worker as the editors. The following runs from the temporary sample directory above. Type `yes` after checking the installation prompt. The final line shows the total and a proposed stock lookup. The command sends nothing to a supplier.

```sh
"$app" --package inspect dev/publisher.json dev/panels-1.0.tnp
"$app" --package install dev/publisher.json dev/panels-1.0.tnp panels
echo '[{"part":7,"quantity":3,"unit":41,"inquire":true,"available":null}]' |
    "$app" --package estimate dev/publisher.json panels
```

This command accepts a batch of 1–256 field edits and at most 64 KiB of input. The caller supplies the unit prices here. The [catalog trial](../../tests/acceptance/estimator.rs) instead follows the supplier's signed `trial/prices/1` item and selects the price from verified bytes. An estimate keeps its own exact catalog pin, effective dates, price and quantity. Check the date again when reopening a project. Prices need confirmation before the window opens and from its exclusive end. Editing another project against the current edition leaves the earlier total alone.

The [host order trial](../../tests/acceptance/estimator/live.rs) uses an independently selected supplier and a test-credit balance. Checking stock discloses the part number and the payer, provider, operation, session and fee terms. The supplier sees no customer name, draft quantity or alternate parts. The guest can request a check and receive a count. Only the host can confirm a reservation, cancellation or purchase. Each request needs a fresh review. A newer live price requires a new decision.

The buyer writes the operation before asking the participant agent to sign. A missing reply leaves a pending operation. Recover the supplier's signed receipt by request digest. Without a conclusive status, stop and show uncertainty. Reopening the project and redrawing the estimate never dispatch an order. See the [measurements and service rules](../experiments/merkle-archives.md#price-a-project-offline).

## Try the desktop

[Trial results and isolation limits](../experiments/local-applications.md#portable-desktop-trial) · [Guest interface](../research/host-interface.md)

From the repository root, run the simulated desktop in an empty directory. The sample places and library rows are invented. The native exercise uses no credentials or installed Home packages.

```sh
cargo build --locked --offline -p tn-app --features desktop
app="$PWD/target/debug/tn-app"
work=$(mktemp -d)
(cd "$work" && "$app" --desktop --tui)
```

The mint highlight and **>** mark the row that receives your next keystroke. An amber **Host approval** heading means the host is asking for a decision. The desktop uses true color or 256 colors when the terminal advertises support. Set `NO_COLOR=1` to use monochrome highlighting. Line mode stays plain.

Use **Tab** or the arrow keys to select Jazz Club and press **Enter** twice to open Resources. Choose the recording. Try denying the read with **n**, then approve once with **y**. **Esc** takes you back to the same row. **F2** opens or closes navigation. Below 72 columns the terminal shows one surface at a time. Enlarge the window to at least 60 columns and 7 rows for a question or cancel with **Esc**. **F10** opens host settings even if Home fails. **Ctrl-D** exits. Changing persona clears the history.

Try the same loop with a script. Each line supplies one event. A pipe may answer simulated questions. This transcript refuses the overview and opens Resources.

```sh
printf '%s\n' previous enter no next enter enter quit |
  (cd "$work" && "$app" --desktop --line)
```

Pass `--home none` or `--home failed` after `--desktop` to try recovery. Open **Host settings → Switch Home** and choose Shortcuts. In line mode use `host`, four `next` commands, `enter`, `next`, `enter`. The other commands are `previous`, `tab`, `back`, `nav`, `yes`, `no` and `quit`.

### Install the restricted desktop fixtures

On Linux with the [worker prerequisites](#open-a-signed-developer-fixture), run the following from the repository root. Use the two binaries produced together. The host looks for its worker beside its own executable.

```sh
trial="$PWD/experiments/local-applications"
"$trial/build-desktop.sh"
bin="$PWD/target/tn-desktop/release"
python3 -B "$trial/desktop_check.py" "$bin"
work=$(mktemp -d)
(cd "$work" && "$bin/tn-app" --desktop --packages "$trial/fixtures" --tui)
```

In Personal select Applications, open Notes and type **Friday at six**. Tab to Save and press Enter. With only navigation enabled, the editor reports that the draft is retained. Reopen it during this session to recover the text. F10 lets you switch to Shortcuts. Both Homes run under the same worker policy. The simulation label covers the invented places and service data.

```sh
printf '%s\n' enter next enter enter 'change 7 Friday at six' 'activate 9' quit |
  (cd "$work" && "$bin/tn-app" --desktop --packages "$trial/fixtures" --line)
```

Line mode prints the focused instance and frame number. For a delayed activation use `button INSTANCE FRAME ID`. The shorter `activate ID` selects a button on the current frame. Host prompts never accept guest control IDs. Keep these developer packages separate from private data. Anyone can use the test signing key. See the [inspected declarations and rebuild instructions](../../experiments/local-applications/README.md#reproduce-the-portable-guests).

### Remember an editor

Add `--library --profile "$work/profile"` to the restricted desktop command to try a disposable library. The host creates the private profile if absent. Use one desktop process per profile. Without a profile, choices last until exit. Home belongs to this installation. Handler choices include the network pin, subject, verb and representation. The menu identifies the fixture publisher and the inspected release by version and digest prefix.

Open Resources, choose List my notes and allow one listing. Choose Edit text 1 r1. Select **Remember** for Notes. Choose **Read original**, decline, then try again and allow once. Go back and select another note. The host opens the remembered editor. It asks again before reading. Press **F3** on an edit action (`open-with` in line mode) to override the default. In **F10 → Default applications** choose Always ask to clear one choice. **F10 → Permissions** shows the last request in this context and where the host consumed it. A provider grant would have to be withdrawn at the provider.

Run `python3 -B "$trial/preferences_check.py" "$bin"` to replay the context changes and a replacement under the same name. The profile contains choices only. The library and drafts are in memory.

### Return an invitation to Publisher

With the [installed binaries](#install-the-restricted-desktop-fixtures), use a disposable library. This transcript chooses Personal, Applications and Publisher. It writes the invitation with Notes, approves one save and one return, then permits Publisher to read the result. Each chooser for recording and picture returns a reference.

```sh
printf '%s\n' enter next enter next enter 'activate 1' enter \
  'change 7 Friday at six' 'activate 9' yes 'activate 10' yes \
  'activate 5' yes 'activate 2' enter 'activate 3' enter quit |
  "$bin/tn-app" --desktop --packages "$trial/fixtures" --library --line
```

Look for **Reference returned**, **Friday at six** in Publisher, and `list=0 read=1 write=1`. The editor holds its own reference to text 3 revision 1. Refusing Publisher a read leaves the revision available in **Resources → List my notes**. Choose a row there to edit an exact revision. Refresh the list before another edit to see the latest version. A stale save leaves a private draft. The host asks before listing text references. Home sees neither the list nor text typed in the editor.

Repeat interactively with **Quill** and **Shortcuts**, or run `python3 -B "$trial/roundtrip.py" "$bin"`. The test also kills either worker during approval. Use Down to review long prompts before accepting. Pass `--lose-reply` with `--library` to drop the first save reply. Inspect **F10 → Reconcile save** before trying again. The simulated service keeps the accepted revision for this session.

### Verify the signed invitation

Run the [disposable service exercise](../../experiments/local-applications/desktop_services.py) with the [installed IPC launcher](../../tests/sandbox/README.md) from the repository root. It needs the worker prerequisites, FFmpeg with its Ogg encoder and the cached Rust workspaces.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/desktop_services.py
```

The exercise starts with an empty home, a local operator, an agent trusting the installed sibling under its Files policy and three enrolled identities. It creates a notes collection and a publication collection, then stores a short tone and two colored JPEGs as test media. These use ordinary inline records with exact references. Files' sealed formats require their own library keys. The trial does no decoding or key transfer. **The IDS operator can read these inline records.**

The host opens with `--services FILE` in Personal as Nightingale. The trusted trial file pins the network ID, two subjects, the note key, the current edition number and three exact source addresses. Use this only in a fresh disposable home. The script explicitly selects `--scripted-trial --line` and supplies finite console answers for the operator, agent and host. In interactive use, select `--tui` and review each prompt. The host resolves Nightingale's credential against the selected network and agent before signing. Only this context supports the trial writes. A persona switch drops local handles.

Read the preview all the way through before accepting. The host signs a specific home edition at the displayed revision. The script first refuses the link to Dragon's photo, then chooses Nightingale's image and declines one preview before accepting. A separate participant client verifies the result after the desktop shuts down. It [discloses the placement and releases the edition](../../GETTING_STARTED.md#publish-a-friday-invitation) to public readers. Club curation remains separate. Jo can read the announcement and still needs permission for the note and recording. The final run discards the submission response and checks the original signed revision at the IDS. Pending trial state lives in this process. After a crash, inspect the current signed resource independently before retrying.

### Check what keeps running

Use the [restricted host](#install-the-restricted-desktop-fixtures), [media build prerequisites](#play-a-trusted-local-film) and FFmpeg. Build the presenter with virtual outputs for this unattended exercise.

```sh
cargo build --release --locked --offline --target-dir target/tn-desktop \
  --manifest-path experiments/local-applications/media/Cargo.toml --features headless
python3 -B experiments/local-applications/activity_check.py target/tn-desktop/release
```

For a visible window build the same media package with `--features display` instead. Supply one trusted local WebM file in the supported format and its duration. For example, after the [installation](#install-the-restricted-desktop-fixtures) run the following.

```sh
sh experiments/kerux/kerux-fixture.sh "$work/film"
"$bin/tn-app" --desktop --packages "$trial/fixtures" --library \
  --film "$work/film/film.webm" 4 --test-provider --tui
```

Open **Applications → Sessions**, choose the film, then select Play and approve. Open another section with F2. The footer keeps the original persona and **F6** stops playback. Closing the responsible instance, switching persona or losing that worker ends the session. The existing runner simulation retains its own list-switch behavior.

Choose **Start test job** and approve a separate operation. Open Activity, leave it and return. The in-memory test provider reports its own status and cancellation result. Each job expires after 60 seconds. In line mode `disconnect`, `reconnect` and `expire` exercise the test provider. Refresh to see its answer. A different persona has no access to the original job. No paid work takes place.
