# Install the Linux Application Host

Start with the [workspace setup](../../../GETTING_STARTED.md#build-on-linux), Python 3.11 or newer, a C compiler and libseccomp headers. The [worker](worker/) has its own lockfile. For playback also install the [media dependencies](../../../tests/application-runtime/media/README.md). Cache each required workspace once with network access.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path runtime/tn-app/linux/worker/Cargo.toml
# Only for playback
cargo fetch --locked --manifest-path runtime/tn-app/linux/media/Cargo.toml
```

From the repository root, choose a new directory that only the installer can change. The native build uses cached dependencies and the [shared application interface](../../../guest-kit/wit-host/host.wit). The default installation then supplies a starter set from the [reviewed packages](../../../applications/fixtures/).

```sh
home="$PWD/target/tn-installed"
python3 -B runtime/tn-app/linux/install.py "$home"
work=$(mktemp -d)
"$home/tn-app" --profile "$work" --line
```

Try `enter`, `enter`, `change 7 Friday at six` and `quit`. Run the last command again and open Notes to see your private draft. For [personal network access](../../../docs/applications/tn-app.md#save-a-note-on-a-network), add `--participant` at installation. This builds and installs the sibling CLI, node and agent. For keyboard controls use [the desktop guide](../../../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures). To use real devices add `--playback` to the installation command in a fresh directory. This includes the presenter and restricted decoder for [verified recordings](../../../docs/applications/files.md#share-a-private-playlist). Without those programs Play refuses delivery. Keep the supplied test packages and recordings separate from private work.

## Start without applications

Use `--empty` to install the same host and restricted worker without reading the starter inventory or any application packages. The installer creates an empty `packages/` directory and read-only `admissions.json` containing `[]`.

```sh
work=$(mktemp -d)
bin="$work/bin"
python3 -B runtime/tn-app/linux/install.py "$bin" --empty
"$bin/tn-app" releases list
printf 'host\nquit\n' | "$bin/tn-app" --profile "$work/profile" --line
```

The list starts empty. The host reports **No Home** and still opens **Host settings**. Use [release admission](#release-admission) to inspect, approve and install the first Home and editor. The [release checks](../../../tests/application-runtime/releases.py) start with an empty installation, add Sidebar and Letter, revisit a draft after restart and remove both applications without replacing either binary.

To try a component you built yourself, [sign and install Hello offline](../../../docs/applications/portable-guest.md#install-a-local-development-build).

To start with just Sidebar and Notes, use the same `bin` and `work` from above. Inspect the two packages and compare each reported digest and role with the [reviewed list](reviewed.json).

```sh
packages=applications/fixtures
"$bin/tn-app" releases inspect "$packages/sidebar.tnapp"
"$bin/tn-app" releases inspect "$packages/notes.tnapp"
```

For those two reviewed releases, approve their exact bytes before installation.

```sh
"$bin/tn-app" releases approve "$packages/sidebar.tnapp" 53b999cb4faab5e62cb161d21ce9e84d2d4f9d1f9b37c2242fe232b85d34ba86 home
"$bin/tn-app" releases install "$packages/sidebar.tnapp"
"$bin/tn-app" releases approve "$packages/notes.tnapp" e3f1924d4dbcaf27da2dd20daa5532342b13ca0aa493b92c24b99df27addd15f application
"$bin/tn-app" releases install "$packages/notes.tnapp"
"$bin/tn-app" --profile "$work/profile" --shortcut Notes --tui
```

Press Enter to open Notes 1.2.0. Type a draft, exit with Ctrl-D and run the last command again to reopen it. A changed package needs fresh inspection and approval.

On a [network desktop](../../../docs/applications/tn-app.md#save-a-note-on-a-network), Notes groups the editor, save controls and navigation. With remembered permission to list the collection, opening Notes directly shows up to 32 entries under **My notes**. A recovered draft takes priority.

## Optional GTK window

The [graphical desktop](../../../docs/applications/tn-app.md#open-a-window) needs GTK 4 and PyGObject in the system Python. The Rust build embeds [the renderer](../src/desktop/console/window.py). With `--gui` the host runs it with `/usr/bin/python3 -I -B` on private pipes. The system interpreter, GTK stack, local display and renderer are trusted. The guest remains in its restricted worker. No browser, JavaScript dependency or network listener is required.

The installed host reads [language preferences and signed packs](../../../docs/applications/languages.md) locally. Use the [window protocol](../../../docs/architecture/host-interface.md#linux-window-channel) to test a new display.

The [window channel](../src/desktop/console/window.rs) carries the visible controls or host review with a one-use response number. The renderer receives no guest state, resource handles or service credentials. File choices and private questions use their own numbered responses. The `test-interrupt` build exposes the same messages to a trusted test driver with `--view-stream`. The [three-window lab](../../../tests/netlab/README.md#open-three-gtk-windows) enables that option separately with `lab-window` and keeps fault injection disabled. As with line mode, the driver can answer reviews. The normal build rejects that option.

## Exchange a local form

Use `tn-app a2ui` to try a [supported form](../../../guest-kit/compat/a2ui/README.md) from an independent producer. It opens a local display with no profile, application package, network, service rights or approval prompts. The producer receives the values named in a button’s event context when you activate it. Use a trusted local producer and invented text for this exercise.

From the checkout root, run the [shopping example](../../../guest-kit/compat/a2ui/shopping.json) on the line display.

```sh
cargo build --locked --offline -p tn-app --bin tn-app
python3 -B guest-kit/compat/a2ui/producer.py target/debug/tn-app
```

Look for **Added Café** and the new list item. The producer removed **Add to list** in the same reply. The bracketed numbers are local control handles. Use `change-json ID STRING` for a JSON-quoted multiline edit. Use `cancel` to undo unsubmitted edits. For line input use `activate ID` with the displayed number. Each nonempty update batch gives every control a fresh number, even when the caption stays the same.

For an interactive producer, keep the same two dedicated anonymous pipes above standard error and let the display own standard input and output. Choose `--line`, `--tui` on a terminal or `--gui` with GTK. Tab moves between controls. Escape cancels edits. Use Ctrl-D in the terminal or close the window to exit.

Send one UTF-8 `createSurface` message followed by a newline. After each newline-terminated `action`, reply with one newline-terminated JSON array of up to 64 updates. Send `[]` for no changes. Each line allows 524,288 bytes before the newline. The display allows ten seconds for startup input and ten seconds per action exchange. Time spent editing has no deadline. A bad reply ends the session without displaying any part of that batch. A `deleteSurface` for the current surface closes the display.

## What has to match

[install.py](install.py) builds the restricted worker first. With playback it also builds the decoder and binds the presenter to that image. Finally it builds the host with each role's SHA-256 digest. Replace the whole installation when updating helpers. Changing a runtime environment variable cannot select a different image.

The [runtime](../../../crates/trust-app-runtime/src/helper.rs) opens a regular sibling without following symlinks, verifies its digest and launches through that open descriptor in procfs. This pins a file across path replacement. The installer, host, loaded libraries, kernel and protection against in-place writes remain trusted. A separate [policy](policy.c) confines each worker and decoder. The worker signals `TNR2` before accepting a signed release and `TNA1` after instantiation. The decoder signals `TND1` before the presenter reports device readiness. Delivery requires a further host decision. See [ADR 0060](../../../docs/decisions/0060-application-sandbox.md).

The [installation checks](../../../tests/application-runtime/) use `--test-devices` for virtual playback. Fault injection uses the Cargo feature `test-helpers` to allow mock helpers in builds without pins. The separate `test-interrupt` feature lets the recovery exercise exit between an accepted submission and local confirmation. Keep these builds out of participant installations. Experiment scripts use `--build-only` with a dedicated Cargo target directory. Its release directory can contain leftovers from earlier builds.

## Release admission

For an existing desktop, follow the [System Manager upgrade](../../../docs/architecture/migration.md#system-manager) to identify and remove retired reference packages.

For [participant installations](../../../docs/applications/application-releases.md) use `--participant`. The operator's `tn-app releases review FILE SHA256` adds an eligible digest to a separate read-only `participant-reviews.json` beside the executables. The restricted worker checks that policy and the signed package independently. `tn-app releases unreview SHA256` removes eligibility for future launches. These commands leave the starter inventory alone.

The starter set uses the [reviewed inventory](reviewed.json) to seed a read-only `admissions.json` beside the binaries. Entries bind a name and role to the SHA-256 of the entire signed package. Keep this file and its parent protected like the installed executables. Its owner must match the executable owner. Each installation starts with its own inventory.

The [worker](worker/src/main.rs) reads only this fixed installation record at startup, closes the file, enters confinement and parses the bounded record. In load mode it then receives a length and the exact bytes. The worker checks the package against the record before compilation and verifies the exported interface before it accepts private state. The [host](../src/desktop/sandbox.rs) checks the signature and declaration independently. Changing the directory passed to `--packages` changes the available bytes and leaves approvals alone.

Use the [editor installation exercise](../../../docs/applications/portable-guest.md#install-another-editor) for inspection, receipt, explicit operator approval, preview, installation, update and removal. The roles are `application`, `home`, `resources` and `publications`. Only a navigation-only package can be Home. Discovery checks installed declarations without starting a guest or reading selected items. A remembered choice identifies the entire package. Changing the signed declaration alone invalidates that choice.
