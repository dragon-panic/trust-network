# Application runtime checks

The [reference application workspace](../../applications/) builds signed examples for the [portable host](../../docs/architecture/host-interface.md). The [Linux installation](../../runtime/tn-app/linux/) runs reviewed components in restricted workers. A separate [comparison host](../architecture/compat/README.md#compare-two-hosts) uses independent bindings. The checks use reviewed components, so you can run them without a Wasm compilation target. See [reproducing desktop packages](../../applications/releases.md) to rebuild the components.

## Run a focused check

From the repository root, [install the current IPC launcher](../sandbox/README.md#install-a-trusted-copy) and cache the dependencies for the Linux installer, [media](media/README.md) and comparison host. Prepare the programs once, then choose a check.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" --timings apps
```

The default drives signed Panels, Crop, Square, Player, Screenings and publication components with scripted replies. It needs no supplier or playback delay. Try `apps forms` for the signed [A2UI comparison](a2ui_matrix.py) across all 19 applications and the price and image forms. Choose `apps installed` for desktop and package changes, `apps integration` for note, purchase and publication recovery, or `apps story` for a single two-installation invitation.

The [presentation traces](presentation-traces.json) run in `apps forms`. Each case opens the signed component with the listed features and shortcuts. Each turn pairs one input with the exact proposal or `null`. Replies are scripted. Membership must match the application workspace. The IPC check runs the independent consumer, replays the returned edits and activations on a fresh worker and compares each frame and proposal. See the [results](../../docs/experiments/a2ui-compatibility.md) and the [baseline](../../docs/experiments/presentation-and-localization.md) for the corresponding line commands, display observations and service checks.

Run `apps channels` for [the three private channel clients](channels.py), including independent signing policies, stale approvals, shared reading state, recovery across interrupted sends and deliberate export of a multi-part photo before withdrawal.

Run `apps distribution` for the [publisher commands](publisher.py), [Jo and Lee’s installations](../acceptance/publications/participants.rs), [catalog comparisons](../../features/applications/knowledge_gardens.feature) and [manager recovery](../../features/applications/resource_actions.feature). This check drives actual restricted workers, including a [test-only inventory caller](../fixtures/applications/inventory.rs). The ordinary feature suite also runs the online inspections and verifies refusal without the worker installation. Use the [full filesystem check](../sandbox/README.md#exercise-a-full-filesystem) for failure during staging and selection replacement.

Run `apps replacement` to [admit the same packages on a fresh installation](replacement.py), restore a theme and note reference and withdraw one reader’s grant. The [replacement trial](../../docs/experiments/presentation-replacement.md) also compares two disposable installations sharing one reader credential.

For the [publishing workflow](../../docs/applications/tn-app.md#publish-a-post-and-a-recording-together), select `apps mixed community` to follow a mixed edition and change community membership. Use `apps text-playlist playlist` for private lists with and without a video player.

The [full list](../sandbox/README.md#check-local-applications) includes explicit real-clock, isolation and economic trials. The commands below reuse the prepared programs. Rebuild with `--apps` after changing compiled inputs or reviewed packages.

For the [frozen installation checks](../../docs/experiments/presentation-and-localization.md#four-changes-to-a-frozen-installation), run `apps frozen print`. Add `apps frozen-gtk widgets` with the graphical dependencies and `apps frozen-js` with JavaScriptCore. Both [Seeds](seeds/README.md) and [Errand](errand/README.md) install in a disposable copy. The [text display](print_display.py) accepts only window frames.

Run `apps localization` for [signed translations](localization.py), cancellation in a pending review and the [Orchard post](../../docs/experiments/presentation-localization.md#orchard). Both this check and `apps graphical` admit a [translated Home](launcher.py) in a disposable installation. With the [pinned guest toolchain](../../applications/releases.md#rebuild-the-guest), run `python3 -B tests/application-runtime/launcher.py` to reproduce its signed package. The [JavaScript display trial](../../docs/experiments/presentation-chromium.md) uses `apps renderer` for in-memory elements and `apps chromium` for a separate browser attempt.

## Check the graphical desktop

Prepare the applications once as above. Run these from the repository root.

```sh
"$HOME/.local/bin/tn-ipc-test" apps presentation
"$HOME/.local/bin/tn-ipc-test" apps graphical
python3 -I -B tests/application-runtime/window.py
```

The [first check](presentation.py) uses the test host’s window stream and requires no graphical toolkit. It compares the reported guest, operation, decision and outcome for the same denied and permitted address request in line and window mode. It checks a stale answer, a change of theme during review, a public post left off the feed, resumption without a duplicate, the copied link and Jo’s manual refresh after restart.

The [local A2UI producer](a2ui_import.py) opens the [shopping form](../../guest-kit/compat/a2ui/shopping.json) and the [text alternative to a map](../../guest-kit/compat/a2ui/graphics/text.json) over anonymous pipes. `apps presentation` drives line commands, keyboard input on a pseudo-terminal and the window stream. It also checks refusal of the unsupported drawing area. `apps graphical` repeats the window interactions with GTK widgets and `apps renderer` runs the JavaScript model. The producer validates each returned action before sending updates. Editing the item should update the echo immediately. Adding it should update the list and remove the old button.

`apps presentation` also runs [signed Notes and Publisher](a2ui_export.py) on a disposable network. The [independent Python consumer](../../guest-kit/compat/a2ui/consumer.py) reads only exported A2UI messages to reconstruct the controls and generate actions. The test compares the native controls separately. Notes adds an unsaved status on the first edit, so saving needs a fresh activation. Check the host's exact review, refuse once, then approve and replay the old input. Expect one revision. Publish the same multiline post through the native and A2UI paths. Reader must find two intact posts after replaying the second activation.

Run `"$HOME/.local/bin/tn-ipc-test" apps desktop-launch` for the [single desktop](../../docs/applications/tn-app.md#try-all-the-apps) with the prepared test programs. It checks keyboard and line input, opens each workspace application from the catalogue, verifies the release digest, saves a note, checks automatic approvals in Activity and switches networks. FFmpeg supplies the sample film.

The optional [graphical check](graphical.py) uses GTK 4, PyGObject, installed fonts, FFmpeg and `gtk4-broadwayd` from the system. It repeats the sidebar and draft checks with GTK buttons. It runs the [widget checks](window.py) below and then connects mapped GTK widgets to the test host on the same stream. The disposable display uses a private Unix socket inside the IPC launcher. The test exercises the publication sequence and [Files](files.py) with Sidebar and Shortcuts. It emits widget signals and checks the responses. Agent and operator approvals use finite scripts. No personal desktop or clipboard is involved.

The [disposable desktop check](desktop_launch.py) follows the sidebar through Applications, System Manager, network changes and Files. In GTK it stays beside the app at 450 and 890 pixels. Hiding it survives a trip through the host menu. Toggling it during a review sends no answer. Reopening Notes from Applications returns to the same instance. The test switches between Notes, Reader and System Manager with an unsaved draft, rejects a stale close, cancels a review and closes both active and background pages. GTK also switches with Ctrl+Tab and checks that the selected Activity event and search survive a round trip.

The regular desktop resize check moves between wide and narrow windows with each pane focused. The editor retains its selection. A Home shortcut and a Save button share a numeric ID, and each sends its own action. Hidden and retired buttons send nothing. With signed guests, choose Publisher from the sidebar while editing Reader, then go Back. Expect the same Reader instance and draft, including after replay of the old shortcut ticket.

The final command maps [the renderer](../../runtime/tn-app/src/desktop/console/window.py) on a local graphical display with synthetic responses and a stub clipboard. It checks wide and narrow viewports, zoom, stale callbacks and approval gating. The Notes example verifies equal list rows, the separate Save action, right-to-left column order and text selection while the layout switches between side-by-side and stacked sections. F8 changes the language. The check moves the draft in the translated form and verifies focus and both selection ends. Changing language during a review must return focus to Cancel and scroll to the top. F6 reaches the review terms and tabbing past either end returns to Cancel without submitting. Set `TN_WINDOW_SHOTS` to an existing directory to capture only its own test widgets. See [results and limits](../../docs/experiments/application-presentation.md#graphical-desktop).

For an optional [screen reader check](../../experiments/local-applications/presentation/accessibility.py), install Xvfb, GTK 4, PyGObject, AT-SPI 2 with its registry and GI bindings, dbus-broker, Orca 51 with its Python modules and GSettings schemas, and python-dasbus. From the repository root run

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/presentation/accessibility.py
```

The check starts a private X display and accessibility bus. It requires GTK with `Gtk.Accessible.announce` and listens for exactly one new Notes status across an edit and a redraw. It asks Orca’s GTK speech generator what it would say for the focused AT-SPI object in each theme. It needs no audio device. It checks the draft before and after moving it in the signed composer fixture, the action, a synthetic review, two Files decisions the Spanish composer and disclosure controls, and the grouped Notes field, headings, status and Save button. See the [wording and position trial](../../docs/experiments/presentation-window-baseline.md).

## Check installed helpers

For repeated tests [prepare the application programs](../sandbox/README.md#check-local-applications) and run `apps` for the worker contracts, `apps installed` for desktop state or `apps helpers` for the installation boundary. The commands below also check the standalone installer.

Use the [Linux prerequisites](../../runtime/tn-app/linux/) including playback dependencies. Run from the repository root. The second installation uses SDL virtual devices.

```sh
work=$(mktemp -d)
python3 -B runtime/tn-app/linux/install.py "$work/text"
python3 -B runtime/tn-app/linux/install.py "$work/player" --test-devices
python3 -B tests/application-runtime/contracts.py "$work/text"
python3 -B tests/application-runtime/restart.py "$work/text"
python3 -B tests/application-runtime/images.py "$work/text"
python3 -B tests/application-runtime/releases.py "$work/text"
python3 -B tests/application-runtime/installed.py "$work/text" "$work/player"
python3 -B tests/application-runtime/publications.py "$work/text"

python3 -B tests/application-runtime/player.py "$work/player"
python3 -B tests/application-runtime/desktop_check.py "$work/text"
python3 -B tests/application-runtime/activity_check.py "$work/player"
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps notes isolation media offline live
```

[installed.py](installed.py) passes a spare pipe into each restricted process and checks for EOF while the child is alive. It withholds and substitutes each helper in a scratch copy, watches the selected file for reads and kills a running presenter. The desktop traces stall and replace a guest, switch persona and check session ownership. The IPC run links [probe.c](probe.c) against both policies, checks the extra filter in the real processes and tests stalled and malformed decoder output in a separate fault build.

The [background reader](read_task.py) runs the [standalone SDK trial](../architecture/consumer/src/read_task.rs) through the installed test fixture during `apps notes`. Its own agent policy allows introductions only at the selected IRS and IDS. The test compares the one successful reply with the confined CLI's Friday digest and text before Notes opens that record. The jobs run in a trusted native process. Their individual references and reply channels enforce local selection. This trial has no untrusted worker code.

The [Notes check](notes.py) saves several notes, reopens the editor, revises one and verifies the records through the CLI. It checks automatic listing in order of recent use, recovery with an unsaved draft, withdrawing automatic writes while retaining reads, blocking before first use and a separate profile without private labels. It also compares a reloaded pending proposal with the signed record at the provider and an independent watch cursor. The interrupt build can exit before submission or after a verified acceptance. It also exercises a real quota refusal. In all three cases the new desktop checks the record without signing or submitting a second edit. The [SDK exercise](../acceptance/tn/notes/retry.rs) discards an encrypted reply and retries after a provider restart.

## Compare the session review with independent evidence

After rebuilding the application programs, run the [IPC launcher](../sandbox/README.md) from the checkout.

~~~sh
"$HOME/.local/bin/tn-ipc-test" apps roundtrip notes isolation activity
"$HOME/.local/bin/tn-ipc-test" apps orders-full publications files
~~~

The [Notes driver](notes.py) checks the agent's decision count, a separate watch cursor and signed reads. It tests host refusal, signature refusal, journal failure, quota refusal and the two interrupt points. The [CLI control](cli_isolation.py) compares signed reads with and without observation. [Files](files.py) compares reported supplier bytes with the independent market journal for a cold, cached and second-installation playback. [Panels](orders.py) compares simulated credits with desk records. [Sessions](activity_check.py) distinguishes local playback from the last job report. These checks use disposable principals. Test-only stderr capture is absent from ordinary desktop builds.

The [letter exercise](letter.py) in `apps notes` loses the submission reply, retries the same revision through the CLI and checks the result from a restarted desktop. Mira grants Jo and Lee the same item at the same IDS through the same deadline. Only Jo’s grant gets a signed withdrawal receipt. After shutdown both review tools must agree on the matching grant, the single accepted edit and the limits of the owner’s evidence. Jo’s separate reports distinguish a successful export, an existing destination and a read refused after withdrawal. The test checks the earlier file separately.

The [same suite](notes.py) opens reviews during an edit from Resources. It checks that inspection preserves the editor, adds no prompt, read or agent operation, and handles loss of either process while the review covers the editor.

The [monthly comparison](monthly_review.py) in `apps notes` repeats four reads and two revisions on three fresh installations. Approving each request once takes ten host questions. Remembering reads and revisions takes six. Blocking reads and remembering revisions also takes six. The block keeps text out of the editor. The host still reads the current revision before each write. All three runs check two independent record confirmations in the agent audit, both digests at the IDS and a refused save by the signed read-only editor. After shutdown, the CLI and desktop review copies of the local reports dated March 1, 15 and 31. Only those copies use simulated dates.

## Follow a running application to its network

After the [application build](../sandbox/README.md#check-local-applications), run from the checkout root.

```sh
cargo test --locked --offline -p tn-app --bin tn-app desktop::manag
"$HOME/.local/bin/tn-ipc-test" apps managers forms graphical
"$HOME/.local/bin/tn-ipc-test" spec features/applications/local_applications.feature
```

The [manager checks](managers.py) fill the worker pool, suspend and resume Notes, reject a stale close and recover the draft through the trusted starter list. [Inspect a save](../../docs/applications/managers.md#inspect-a-save) follows a real revision from the compact Inspector into System Manager, compares a provider and circuit identity and returns to the submission. Verify the saved text independently. Compare two releases calling the same provider, refresh without a lookup, change networks and replay an expired identity selection. Repeat offline with recording disabled. The [GTK exercise](graphical.py) checks mapped widgets at 375 and 1,050 pixels. Change CPU and memory while sorting. Page 4 must stay with its release and keep focus. The [resource checks](resources.py) compare CPU, RSS and draft allocation with independent local measurements.

Run `apps inspector` for the [full-session measurements](../../docs/experiments/local-applications.md#inspector-with-a-full-session) and delayed terminal save. At 52 columns follow Submit through provider and circuit identity, then go back twice. A separate client checks the resulting text and revision. The same check interrupts a write after acceptance and kills an editor with a visible preview. Run `apps managers orders distribution` for [breakpoints](../../docs/applications/managers.md#pause-before-an-action). Check refused Notes proposals against signing counts, change a price during a pause and verify that neither a signature nor a queued order appears. The [handoff scenario](../acceptance/local_applications/handoff.rs) uses the signed Resources and Notes workers during `apps distribution`. The ordinary acceptance build checks the unscoped view without launching either worker.

[The participant guide](../../docs/applications/managers.md) explains the host workspace and shortcuts. The [portable contract](../../docs/architecture/host-interface.md#private-management-views) describes the navigation replies. The host keeps **F10 → App limits**, **F10 → Desktop budget** and **F10 → Network connection** available at the worker limit.

## Exercise desktop budgets

After the [application build](../sandbox/README.md#check-local-applications), run from the checkout root.

```sh
cargo test --locked --offline -p trust-app-runtime --lib resources
cargo test --locked --offline -p tn-app --bin tn-app desktop::capacity
"$HOME/.local/bin/tn-ipc-test" apps resources activity graphical releases compat
"$HOME/.local/bin/tn-ipc-test" spec features/applications/local_applications.feature
```

The [resource driver](resources.py) runs two independent desktops. With Home and Notes filling a two-worker limit, Quill waits. Give it one more slot and reduce the limit again. Notes keeps its draft. A review larger than a one-page display pipe waits while the other editor takes 64 turns on the same CPU. Drain the pipe, deny the save and submit a stale answer. Only a new activation can save. The terminal check stops a worker before an edit and expects just the preceding edit on recovery.

The [resource check](resources.py) sets a single worker for two open Notes pages, checks that a third launch is refused, opens Quill independently, and resets Notes from Quill. [Activity](activity_check.py) stops background playback under Economical. [GTK](graphical.py) changes the priority of Reader without replacing the draft. [Releases](releases.py) checks refusal before a private Letter opens. The [independent comparison](../architecture/compat/compare.py) checks all signed cases on Automatic and Economical. See the [worker measurements](../../docs/experiments/runtime-resources.md), [allocator tests](../../docs/experiments/desktop-allocation.md) and [participant guide](../../docs/applications/tn-app.md#give-an-application-more-room).

## Test a restricted worker

Use the [offline launcher](../sandbox/README.md) with a C compiler and libseccomp headers. Exercise the OS policy and runtime limits separately.

```sh
"$HOME/.local/bin/tn-ipc-test" apps isolation
cargo test --manifest-path runtime/tn-app/linux/worker/Cargo.toml --locked --offline --release -p tn-worker -- --nocapture
```

The [driver](isolation.py) runs the [probe](probe.c) under the application and media policies and checks the running Wasmtime worker. The worker requires Linux, anonymous pipes and a working seccomp filter. It exits if setup fails. The [engine tests](../../runtime/tn-app/linux/worker/src/component.rs) measure fuel, force a trap and test memory limits independently. See [worker limits](../../docs/experiments/local-applications.md#worker-limits).

The [CLI check](cli_isolation.py) runs the actual `tn get --confined` worker with a private node and signing agent. It checks local refusals, an out-of-scope IDS read, the agent's introduction count, output to a terminal and pipes, loss of either process and timeout. It also compares the same signed note across three read modes and prints median launch and command times.

The same trial compares [command activity](../../docs/applications/tn.md#review-one-read-or-write) against the agent audit and the accepted revision. It checks that a local refusal sends nothing, a successful read survives a failed stdout write in the report, and a full recorder leaves a visible gap without changing the result.

## Check the offline screening

With the [media prerequisites](media/README.md) installed, run the cached playback check from the repository root. The [offline launcher](../sandbox/README.md) supplies disposable storage, working Unix sockets and the verified programs. It disables IP sockets. Select `apps isolation` and `apps media` separately to check the OS policies and media workers.

```sh
"$HOME/.local/bin/tn-ipc-test" --timings apps offline
```

The [offline trial](offline.py) uses [screening.py](../fixtures/screening.py) to create two memberships and an encrypted cache. It imports Jo’s disposable key into the agent, verifies the key count, locks it and checks that the agent is unavailable. Then it moves the lab out of reach of the configured paths and fingerprints its files and the vault.

Both signed components run with two files and with two cached editions. The test checks refusal, approval, pause, resume, seek, stop and exit. Each replay must start at zero. The indexed film has two two-second cuts. The keyboard seeks to the second cut. The line interface seeks inside that cut and plays the final second to completion on virtual devices. A file watch checks that refusing playback leaves the share unread. The cold seek also runs directly against the source with the opening block withheld. After playback the original file hashes must match and Jo must still have 9,800 credits.

For a device timing check, run `"$HOME/.local/bin/tn-ipc-test" --timings apps offline-full`. This finishes each replay and checks every second of a continuous 40-second screening. The direct source check seeks to ten seconds. The walkthrough and decoder comparison also keep their original 40-second fixture.

Follow the [desktop walkthrough](../../docs/applications/tn-app.md#play-a-selection-in-the-desktop) to watch the films. See [results and limits](../../docs/experiments/local-applications.md#offline-screening).

## Check a live screening

Use the same [media prerequisites](media/README.md) and [IPC launcher](../sandbox/README.md). The [live exercise](live.py) opens the installed Screenings package with virtual devices and separate local service processes.

```sh
"$HOME/.local/bin/tn-ipc-test" apps live
```

The first screening checks catalog disclosure, admission and the archive allowance. It changes the price during approval and interrupts a real delivery. The independent service fixture checks the viewer's receipts, the archive debit, clearing after two filings, the seek checkpoint and withdrawal. The second screening verifies an indexed membership, a change from three signed household offers to two, an edition-wide cap and replay from paid blocks. See the [host controls](../../docs/applications/tn-app.md#check-metered-delivery-in-the-service-lab).

## Verify Files and Viewer

Follow the [installation and walkthrough](../../docs/applications/files.md). With the [guest toolchain](../../applications/releases.md#rebuild-the-guest), run `applications/rebuild-desktop.sh` to compare the Files and Viewer components and signed packages alongside the other desktop applications. The test developer key is public.

```sh
"$HOME/.local/bin/tn-ipc-test" apps files
```

The [trial](files.py) creates two participant installations, independent Files and Viewer workers, three personas and a visitor. It uses a real agent and finite operator decisions. A temporary IDS revision limit separates acceptance of the data from acceptance of the description. Restoring the encrypted queue at the same installation exercises an identical retry and a superseding edit.

## Verify publications and reader replacement

```sh
"$HOME/.local/bin/tn-ipc-test" apps publications story
```

Use `apps editions` for the [signed composer](publications.py) with scripted replies and `apps compat` for the independent host. With `apps publications`, Mira declines and then approves showing the feed link. The test compares the line record and the terminal’s Ctrl-Y output with the original address, checks a local paste without a clipboard, then delivers a bracketed paste to Lee’s Reader and opens the edition.

[Publication recovery](reader_services.py) drops the host after IDS acceptance, inspects the exact revision independently and exercises direct and mirrored reads, signed reviews, private follows, saved copies and offline extraction. With Archive enabled it also checks a nine-entry Merkle selection, interrupts release and suspension, and compares the Reader and Gazette session reports with the Archive’s dispatched orders and bytes. It checks the two approvals separately, refuses stale Directory evidence and compares a refresh with a historical read. [The invitation](combined.py) uses two installations with separate vaults and the same network attachment. The short story uses Sidebar, Notes and a one-second clip. Use `apps matrix` to run all four Home and editor combinations against local services with four-second playback. The faster `apps roundtrip` checks all four with scripted service replies. The operator and agent receive finite test answers. Run these only through the IPC launcher.

`apps publications` also holds **Unpublish Version** open while another profile replaces the selection. It checks that a stale approval leaves the replacement public. `apps mixed` uses [two installations](mixed.py) to verify a picture download, stop a limited watch, resume for a queued notice and withdraw a subscription grant. The [processor fixture](disclosures.py) uses a disposable credential to sign a separate agreement and response. It deliberately keeps Jo's original download while the processor removes a working copy. No real recipient deletion service is contacted.

## Check Panels and the simulated parts desk

The [guest build](../../applications/rebuild-desktop.sh) also checks the [Panels estimator](../../applications/panels/) and the shared [WIT](../../guest-kit/wit-host/host.wit). The release contains the interface, a CSV of part names, a guide and a sample estimate alongside the executable. Unit prices come from a separate supplier publication. Run the [driver](economics.py) after caching both Rust workspaces and installing the [offline launcher](../sandbox/README.md).

```sh
"$HOME/.local/bin/tn-ipc-test" apps economics orders-full
```

The economics driver compares signed supplier quotes with local calculations and exercises the full order journal. For the shorter `apps orders` check, the desktop refuses a changed price, reserves one unit, loses the purchase reply and reconciles the signed receipt. The [full desktop trial](orders.py) uses the installed desktop and scoped agent to approve each instruction, lose replies, reject altered receipts and recover the results after restart. The corresponding features on their own skip the quote benchmark and use the host's checked arithmetic to exercise the catalog, agent and order paths without installing Wasmtime. The [simulated supplier](../fixtures/parts.py) uses Python, SQLite and the independent [signature implementation](../../interop/wire.py). [Try a local calculation](../../docs/applications/tn-app.md#estimate-with-a-downloaded-price-catalog).

Both desktop checks repeat a private calculation with recording off and on. They compare Panels activity with the signed outbox, link status checks by a digest of the operation ID and compare the verified charges with the supplier's SQLite journal. An outbox file shows what the host released. The test process separately observes the supplier reading it.
