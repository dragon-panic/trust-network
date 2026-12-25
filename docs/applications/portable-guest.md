# Build a portable editor and caller

For a first application, [build, test and run a counter](../guides/application-development.md). This walkthrough covers an editor and a caller that exchange a document reference.

Notes can write an invitation. Caller needs a reference to the accepted revision. Try refusing Caller’s read after agreeing to the save. The service should have one write, and Caller should still have no text.

## Build outside the checkout

Use Linux x86-64 with Rust 1.89.0 and the `wasm32-unknown-unknown` standard library. The [guest kit](../../guest-kit/) builds a minimal example on its own. The [reference applications](../../applications/) use the kit from a sibling directory and have a separate lockfile. Copy both to try Notes and Caller. These commands start at the repository root.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
work=$(mktemp -d)
tar --exclude=target -cf - guest-kit applications | tar -C "$work" -xf -
(
  cd "$work"
  export RUSTUP_TOOLCHAIN=1.89.0
  cargo fetch --locked --manifest-path guest-kit/Cargo.toml
  cargo fetch --locked --manifest-path applications/Cargo.toml
  guest-kit/build.sh
  applications/build.sh notes caller
)
```

Skip installation and fetching if you already have the toolchain and dependencies. Both builds run offline. The [packer](../../guest-kit/pack/src/main.rs) checks for zero imports and the `tn:host/application@1.0.0` export. Look for `guest-kit/target/hello.wasm`, `applications/target/notes.wasm` and `applications/target/caller.wasm` under `$work`.

## Install a local development build

Start with Hello from the build above. You need control of the installation directory. Use a separate [Linux host](../../runtime/tn-app/linux/README.md#start-without-applications) so a name like Notes cannot replace the editor on your everyday desktop. No network attachment, signing agent or publication is needed. Run from the repository root with the native Rust toolchain.

```sh
python3 -B runtime/tn-app/linux/install.py "$work/bin" --empty
host="$work/bin/tn-app"
kit="$work/guest-kit"
project="$work/hello-key"
bundle="$work/hello-1.tnapp"
"$host" dev init "$project"
"$host" dev sign "$project" "$kit/example/declaration.json" \
  "$kit/target/hello.wasm" 1 "$bundle"
"$host" releases inspect "$bundle"
```

Keep the private signing directory outside your source tree. Use one per application. It holds a fresh key, a local namespace, the subject and a record of the latest signed release. The [declaration](../../guest-kit/example/declaration.json) supplies the name, version and requests. The signer binds them to the exact component. Signing and inspection run no guest code.

Check the requests and compare the **top-level** `sha256` from signing with the inspection report. The inner hash covers only the Wasm. Paste the complete bundle digest from signing when prompted. Approve only a build you reviewed. Approval applies to every profile using these binaries.

```sh
printf 'Reviewed bundle SHA-256? '
read -r digest
"$host" releases approve "$bundle" "$digest" application
"$host" releases preview "$bundle"
"$host" releases install "$bundle"
"$host" releases list
printf 'nav\nenter\nactivate 1\nquit\n' |
  TN_HOME="$work/participant" "$host" --profile "$work/desktop" --shortcut Hello --line
printf 'nav\nenter\nquit\n' |
  TN_HOME="$work/participant" "$host" --profile "$work/desktop" --shortcut Hello --line
```

Preview starts a restricted worker and shows **Hello, 0**. With no Home installed, `nav` opens navigation and `enter` selects Hello. The second launch shows **Hello, 1**. Installation copied the signed bytes. You can move the build directory away.

Change the button in [the example](../../guest-kit/example/src/lib.rs), rebuild with Rust 1.89.0 and sign again with the same project directory, sequence `2` and a new output path. Repeat inspection, approval and installation. A changed build starts with a fresh draft. To get the old counter back, approve and install the saved first bundle again. To withdraw it, run `"$host" releases remove Hello`.

These are operator packages. Find them with `releases list` and in the host chooser. For participant installations, subscriptions and updates, [sign for an enrolled application](publish-application.md) and [install through the network](application-releases.md).

## Follow one turn

Open [the editor](../../applications/notes/src/lib.rs) in the Notes package. The [WIT](../../guest-kit/wit-host/host.wit) generates the Rust types and the `Guest` trait. The host supplies private state and one event to `step`. The result holds new private state, controls and at most one proposed effect.

1. Invoke Notes from Caller with a Create request and no input. Notes draws text field 7 and Save button 9. A change to field 7 edits the private draft. Drawing the frame again costs zero service writes.
2. Activate 9. Notes proposes `save-text` with the current text. A refusal keeps the text in the field. A successful reply carries a reference and makes Return button 10 available.
3. Activate 10 inside a Create invocation. The host checks that the revision belongs to this request. [Caller](../../applications/caller/src/lib.rs) receives a fresh token and can ask to read using button 5. Refuse that read. The service still holds the revision.

Open Notes directly with the `library` feature to see the Editor, Save and Navigation sections. **Open saved notes** (11) proposes `list-items`. A successful reply adds **My notes** and changes button 11 to **Refresh notes**. Each entry has a button starting at 100. Selecting it proposes `read-text` with that entry’s token. Button 9 now proposes a revision of that note. **New note** (12) starts a separate draft. Only an invocation has a caller to receive a result.

Notes 1.2.0 signs [`list_on_open`](../protocols/application-releases.md#declaration) with the value 11. When a remembered rule permits listing and the editor opens empty, the Linux desktop can activate that button once after a direct launch. The guest still answers `open` with a view and no proposal. A recovered draft stays in the editor. The host supplies up to 32 entries, putting revisions recently read or saved in this profile first. The guest can show the list without requesting the contents of each note.

Inspect the [turn rules](../architecture/host-interface.md#one-turn) before adding a control. As a first change, give Save a different label and rebuild with `"$work/applications/build.sh" notes`. Keep the ID unique within the frame. The changed bytes need a separate admission decision. The compatibility exercise below uses the reviewed components and a second, read-only declaration over the same Notes bytes.

Use an empty `messages` list for literal controls. See [how to write a message](languages.md#write-an-application-message) before adding a translated label.

### Keep a feed link intact

In [Publisher](../../applications/publisher/src/editions/feeds.rs), look at `controls` and `bindings`. The public group has `count: 3`. The next three records describe the audience, a multiline draft and the publish button. The host can wrap the audience text over several rows without changing that count. Button 21, **Show my feed link**, sits outside the group. The public post binding names button 20, field 116 and the selected destination. You can move the group and change either ID if you update the corresponding binding and event handler. The host supplies the public terms and checks the proposed work against the displayed draft.

Use an empty `bindings` list for ordinary forms like Notes. A Home pairs each navigation button with a live shortcut. [Shortcuts](../../applications/shortcuts/src/lib.rs) starts its buttons at 100 and remembers the shortcut ID supplied by the host. The same caption can appear on two buttons without changing either destination.

Activating 21 asks the host to disclose the address to Publisher. If the participant agrees, the host replies with `Outcome::Address(value)`. Publisher adds one control to the view.

```rust
controls.push(Control::Address(Field {
    id: 24,
    label: "Feed link".into(),
    value,
}));
```

Keep the whole value in that field. The host handles focus, wrapping and copying. Copying sends no event to Publisher. Pasting the value into [Reader](../../applications/shared/reader.rs) changes field 100. Only activating **Read public edition or work** proposes a public lookup. See [views and limits](../architecture/host-interface.md#views-and-limits) for the byte budgets and group rules.

## Try the same components on both hosts

Use Linux with libseccomp headers, Python 3.11 or later and the native build tools for [tn-app](tn-app.md#install-the-restricted-desktop-fixtures). Cache the main, [worker](../../runtime/tn-app/linux/worker/Cargo.toml) and [comparison host](../../tests/architecture/compat/Cargo.toml) workspaces first. Run from the checkout with the unmodified application build and the same `work` variable.

```sh
compat=tests/architecture/compat
python3 -B runtime/tn-app/linux/install.py --target-dir target/tn-desktop --build-only
cargo build --locked --offline --release --target-dir target/tn-desktop \
  --manifest-path "$compat/Cargo.toml" -p tn-compat
python3 -B "$compat/compare.py" target/tn-desktop/release --rebuilt "$work/applications/target"
```

The driver compares the rebuilt editor and caller against the entire reviewed payload, attaches the [signed declaration](../architecture/host-interface.md#signed-text-permissions) for each case and supplies the resulting package to both hosts. Each host checks admission independently. The [cases](../../guest-kit/compat/cases.json) report outcome, accepted writes, content reads and whether Caller received a reference. Look for `withhold denied 1 0 True` and `roundtrip content 1 1 True`. Two additional cases use the read-only Notes package and the Resources component without a list request. Both should report `denied 0 0 False` without a prompt.

The headless host also runs the [feed address exercise](../../guest-kit/compat/README.md#transfer-a-feed-address) with the supplied signed Publisher and Reader packages. Look for `headless feed address 205 bytes`. This checks the exact link in Reader’s proposal without contacting a service.

Both implementations use Wasmtime with synthetic service data. The terminal host starts a separate restricted process. The comparison host runs in process. See the [Linux sandbox decision](../decisions/0060-application-sandbox.md) for the isolation requirements of a participant installation.

## Compare permissions before approving a release

With a [text installation](../../runtime/tn-app/linux/) in `target/tn-installed`, compare two signed releases of Notes without launching either one.

```sh
bin="$PWD/target/tn-installed"
fixtures=applications/fixtures
review=$(mktemp -d)
"$bin/tn-app" releases inspect "$fixtures/notes-readonly.tnapp" > "$review/previous.json"
"$bin/tn-app" releases inspect "$fixtures/notes.tnapp" "$review/previous.json"
```

The `text_adapter` rows show which fields the guest controls, which operations require support and what a live adapter may ask of the signing agent, IRS and IDS. The extra argument to `tn-app releases inspect FILE [PREVIOUS_REPORT]` must be an earlier JSON inspection of the same network and application subject. The `added_or_changed` rows here show listing, creation, revision and reference return. The two packages contain identical component bytes.

Save a report before updating the host as well. Changes in recipients, helper calls or guest control can change a row even when the guest stays the same. The comparison depends on your saved report. It never authorizes a release or an operation.

## Install another editor

For distribution under an enrolled identity, [sign and publish a release](publish-application.md). The [participant](application-releases.md) can inspect it before installing. The following exercise uses operator approval and a developer fixture.

Use a disposable [text installation](../../runtime/tn-app/linux/) and keep its directory under the installer’s control. The [Letter build script](../../tests/application-runtime/editor.py) copies Notes and the kit into a temporary directory, then adds a line count beside the draft. Letter 1.0.1 (sequence 2) has the same Create and Edit offers as Notes, a different component and separate private state. Its test signing key is public. Only the installer can approve a package.

With Rust 1.89.0 selected, reproduce the Letter component and the supplied signed package. The test compares every byte. The digest below identifies this exact reviewed example. Never use a digest supplied by an unknown attachment as an approval.

```sh
python3 -B tests/application-runtime/editor.py
bin="$PWD/target/tn-installed"
letter=tests/application-runtime/letter.tnapp
digest=d8dd0c75e89772aa0e314563f6f19a771e036c1852a56992b2688dc68303098b
inbox=$(mktemp -d)
"$bin/tn-app" releases inspect "$letter"
"$bin/tn-app" releases receive "$letter" "$digest" "$inbox/letter.tnapp"
"$bin/tn-app" releases list
```

Inspection checks the declared key, signature, interface, component length and digest. Receipt verifies a completed download against an independently selected digest and saves it to a new file. Neither command runs a component. The installed list still omits Letter. A local attachment can go through inspection directly.

Review the declared actions, requested operations, publisher and state format. Letter requests permission to read selected text, create a note, revise the selection and return a reference. It can keep a draft when these operations are unavailable. In this disposable installation the following command admits the package for execution. Preview starts one restricted worker with empty state and no selected resource. It prints the initial controls, then closes the instance. Installing makes the editor available to other applications.

```sh
"$bin/tn-app" releases approve "$inbox/letter.tnapp" "$digest" application
"$bin/tn-app" releases preview "$inbox/letter.tnapp"
"$bin/tn-app" releases install "$inbox/letter.tnapp"
"$bin/tn-app" releases list
printf '%s\n' enter next enter next enter 'activate 1' \
  next next next next next next enter 'change 7 Invitation' \
  'activate 9' yes 'activate 10' yes 'activate 5' yes quit |
  "$bin/tn-app" --demo --packages "$bin/packages" --library --line
"$bin/tn-app" releases remove Letter
```

Look for **Letter (1 lines)**, **Reference returned** and one write and one read. The six moves skip the three choices each for Notes and Quill. Approval to return the reference lets Publisher request the read. Refusing the last prompt leaves its read count at zero.

For an update, inspect the proposed package again, approve the new exact digest for the same role and install it. The old package stops matching as soon as the approval changes. An existing instance continues to own its private state. A new release starts separately and the next chooser requires a fresh selection. Removing an application withdraws its approval before removing the local package. A retained copy can no longer start a worker. Reinstalling the exact previous release gives access to its own drafts for the life of this desktop process.

Run `python3 -B tests/application-runtime/releases.py "$bin"` against the original text installation to exercise the complete change in a scratch copy. The test submits packages directly to the worker, bypasses the host for refusal checks, and verifies that the host and worker binaries stay unchanged.
