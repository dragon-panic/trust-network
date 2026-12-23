# Install the Linux Application Host

Start with the [workspace setup](../../../GETTING_STARTED.md#build-on-linux), Python 3.11 or newer, a C compiler and libseccomp headers. The [worker](worker/) has its own lockfile. For playback also install the [media dependencies](../../../tests/application-runtime/media/README.md). Cache each required workspace once with network access.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path applications/tn-app/linux/worker/Cargo.toml
# Only for playback
cargo fetch --locked --manifest-path applications/tn-app/linux/media/Cargo.toml
```

From the repository root, choose a new directory that only the installer can change. The build uses cached dependencies and the reviewed components in this checkout.

```sh
home="$PWD/target/tn-installed"
python3 -B applications/tn-app/linux/install.py "$home"
work=$(mktemp -d)
"$home/tn-app" --profile "$work" --line
```

Try `enter`, `enter`, `change 7 Friday at six` and `quit`. Run the last command again and open Notes to see your private draft. For [personal network access](../../../docs/applications/tn-app.md#save-a-note-on-a-network), add `--participant` at installation. This builds and installs the sibling CLI, node and agent. For keyboard controls use [the desktop guide](../../../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures). To use real devices add `--playback` to the installation command in a fresh directory. This includes the presenter and restricted decoder for [verified recordings](../../../docs/applications/files.md#share-a-private-playlist). Without those programs Play refuses delivery. Keep the supplied test packages and recordings separate from private work.

## Optional GTK window

The [graphical desktop](../../../docs/applications/tn-app.md#open-a-window) needs GTK 4 and PyGObject in the system Python. The Rust build embeds [the renderer](../src/desktop/console/window.py). With `--gui` the host runs it with `/usr/bin/python3 -I -B` on private pipes. The system interpreter, GTK stack, local display and renderer are trusted. The guest remains in its restricted worker. No browser, JavaScript dependency or network listener is required.

The installed host reads [language preferences and signed packs](../../../docs/applications/languages.md) locally. Use the [window protocol](../../../docs/architecture/host-interface.md#linux-window-channel) to test a new display.

The [window channel](../src/desktop/console/window.rs) carries the visible controls or host review with a one-use response number. The renderer receives no guest state, resource handles or service credentials. File choices and private questions use their own numbered responses. The `test-interrupt` build exposes the same messages to a trusted test driver with `--view-stream`. As with line mode that driver can answer reviews. The normal build rejects that option.

## What has to match

[install.py](install.py) builds the restricted worker first. With playback it also builds the decoder and binds the presenter to that image. Finally it builds the host with each role's SHA-256 digest. Replace the whole installation when updating helpers. Changing a runtime environment variable cannot select a different image.

The [runtime](../../../crates/trust-app-runtime/src/helper.rs) opens a regular sibling without following symlinks, verifies its digest and launches through that open descriptor in procfs. This pins a file across path replacement. The installer, host, loaded libraries, kernel and protection against in-place writes remain trusted. A separate [policy](policy.c) confines each worker and decoder. The worker signals `TNR2` before accepting a signed release and `TNA1` after instantiation. The decoder signals `TND1` before the presenter reports device readiness. Delivery requires a further host decision. See [ADR 0060](../../../docs/decisions/0060-application-sandbox.md).

The [installation checks](../../../tests/application-runtime/) use `--test-devices` for virtual playback. Fault injection uses the Cargo feature `test-helpers` to allow mock helpers in builds without pins. The separate `test-interrupt` feature lets the recovery exercise exit between an accepted submission and local confirmation. Keep these builds out of participant installations. Experiment scripts use `--build-only` with a dedicated Cargo target directory. Its release directory can contain leftovers from earlier builds.

## Release admission

The [reviewed inventory](reviewed.json) seeds a read-only `admissions.json` beside the binaries. Entries bind a name and role to the SHA-256 of the entire signed package. Keep this file and its parent protected like the installed executables. Its owner must match the executable owner. Installing from a fresh build seeds a new inventory.

The [worker](worker/src/main.rs) reads only this fixed installation record at startup, closes the file, enters confinement and parses the bounded record. In load mode it then receives a length and the exact bytes. The worker checks the package against the record before compilation and verifies the exported interface before it accepts private state. The [host](../src/desktop/sandbox.rs) checks the signature and declaration independently. Changing the directory passed to `--packages` changes the available bytes and leaves approvals alone.

Use the [editor installation exercise](../../../docs/applications/portable-guest.md#install-another-editor) for inspection, receipt, explicit operator approval, preview, installation, update and removal. The roles are `application`, `home`, `resources` and `publications`. Only a navigation-only package can be Home. Discovery checks installed declarations without starting a guest or reading selected items. A remembered choice identifies the entire package. Changing the signed declaration alone invalidates that choice.
