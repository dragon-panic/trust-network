# Build, test and run a Trust Network application

Build **Tally**, a button that counts people coming through the door. Press it twice, close the desktop and reopen it. The button should still say **People 2**. Then change the application and see which build owns that count.

You can do the whole exercise offline once you have the tools and dependencies. The application runs as a WebAssembly component in a restricted worker. The native Application Host draws the controls, delivers events and keeps private state. You need a network identity only for the later exercises with services and publication.

[Build and test](#test-the-logic-and-build-the-component) · [Install](#sign-and-install-the-first-build) · [Run](#run-it-interactively) · [Debug](#debug-a-failed-turn) · [Use a service](#save-something-another-person-can-use) · [Publish](#publish-a-tested-build)

## Set up a private workspace

Use a Bash terminal at the repository root on Linux x86-64. Keep it open so the paths below stay set. Follow [Build on Linux](../../GETTING_STARTED.md#build-on-linux) for the native compiler, libraries and headers. Use Python 3.11 or newer, Rust with rustup, GNU tar and GNU sed. The following commands fetch the locked dependencies once. Skip them if you already have the toolchain, target and dependencies.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
cargo fetch --locked
cargo fetch --locked --manifest-path runtime/tn-app/linux/worker/Cargo.toml
cargo +1.89.0 fetch --locked --manifest-path guest-kit/Cargo.toml
```

Make a disposable copy of the [guest kit](../../guest-kit/) and install an empty host. Only the operator of this installation can approve builds. A separate installation keeps your experiments out of other people's desktops. For a lasting project, choose a private directory on persistent storage in place of `mktemp -d`.

```sh
work=$(mktemp -d)
echo "$work"
kit="$work/guest-kit"
host="$work/bin/tn-app"
key="$work/tally-key"
tar --exclude=target -cf - guest-kit | tar -C "$work" -xf -
python3 -B runtime/tn-app/linux/install.py "$work/bin" --empty
"$host" releases list
```

An empty list is the expected result. Keep the host and its sibling `tn-worker` together. You can now change the guest without rebuilding either native program.

## Turn Hello into Tally

Edit only the copy. Change the application name in [the declaration](../../guest-kit/example/declaration.json) and the visible button text in [the Rust source](../../guest-kit/example/src/lib.rs).

```sh
src="$kit/example/src/lib.rs"
declaration="$kit/example/declaration.json"
sed -i 's/"Hello"/"Tally"/' "$declaration"
sed -i 's/Hello, {count}/People {count}/' "$src"
```

The template keeps its internal Rust type `Hello`, Cargo package `tn-hello` and build output `hello.wasm`. The desktop displays the signed `app` name. You can choose another display name by changing `app` and the matching `--shortcut` and `releases remove` arguments below.

Read `Guest::step` in the copy. On each turn it receives the previous state and one [event](../../guest-kit/wit-host/host.wit). An empty state means zero. Opening leaves the count alone. Activating button 1 adds one and stops at 255 because the counter uses one byte. The returned `Frame` contains the new byte, a button with the same ID and a new caption, and no request for a service.

## Test the logic and build the component

Append this test **once** to the copied `lib.rs`. It calls the same Rust function the worker will call. Check both the saved byte and the visible caption. A counter that changes only its caption will forget the count on the next turn.

```sh
cat >> "$src" <<'RUST'

#[test]
fn counts_people() {
    let first = Hello::step(vec![], Event::Activate(1)).unwrap();
    let second = Hello::step(first.state, Event::Activate(1)).unwrap();
    assert_eq!(second.state, vec![2]);
    assert!(matches!(&second.controls[..],
        [Control::Button((1, label))] if label == "People 2"));
    assert!(second.proposal.is_none());
    let full = Hello::step(vec![255], Event::Activate(1)).unwrap();
    assert_eq!(full.state, vec![255]);
}
RUST
```

Use the guest toolchain just for this build. Setting the target directory here keeps both the test and the packer in the copy, even if you normally share build outputs.

```sh
build_tally() (
  export RUSTUP_TOOLCHAIN=1.89.0 CARGO_TARGET_DIR="$kit/target"
  cargo test --locked --offline --manifest-path "$kit/Cargo.toml" -p tn-hello --lib &&
    "$kit/build.sh"
)
build_tally
```

Look for `counts_people ... ok`, the export `tn:host/application@1.0.0` and `zero host imports and zero core imports`. Use the packed `$kit/target/hello.wasm`. The intermediate Rust module under `wasm32-unknown-unknown/release/` still needs the [packer](../../guest-kit/pack/src/main.rs).

## Sign and install the first build

Initialize one private signing directory for Tally. It holds an **unencrypted key** and a record of signed releases. Keep it outside the source tree. Use the same directory for later local builds of this app. The [development identity](../decisions/0088-development-builds.md) needs no account, network attachment or signing agent.

```sh
first="$work/tally-1.tnapp"
"$host" dev init "$key"
"$host" dev sign "$key" "$declaration" "$kit/target/hello.wasm" 1 "$first"
"$host" releases inspect "$first" > "$work/first.json"
python3 -m json.tool "$work/first.json"
```

Review the name, empty feature lists and absence of requested operations. Compare the **top-level** `sha256` in the report with the digest printed by `dev sign`. The inner hash covers only the component. Changing the declaration alone also changes what you're approving.

Use this Bash function for each reviewed bundle. Run the commands one at a time. At the prompt paste the whole bundle digest from signing. Approval makes those exact bytes eligible to run across this installation. Preview starts a restricted worker with empty state. Installation copies the bundle into the host's package directory.

```sh
install_tally() {
  local digest
  read -r -p 'Reviewed bundle SHA-256? ' digest &&
    "$host" releases approve "$1" "$digest" application &&
    "$host" releases preview "$1" &&
    "$host" releases install "$1"
}
install_tally "$first"
"$host" releases list
```

Preview should show **People 0**. The installed list should include **Tally**. You can launch the installed copy even if you move the original file.

## Test a restart

Use the same private profile on both runs. With no Home application installed, `nav` opens the sidebar and `enter` selects the Tally shortcut. Each `activate 1` presses the button once.

```sh
tally() {
  TN_HOME="$work/participant" "$host" --profile "$work/desktop" --shortcut Tally "$@"
}
printf 'nav\nenter\nactivate 1\nactivate 1\nquit\n' | tally --line
printf 'nav\nenter\nquit\n' | tally --line > "$work/reopened.txt"
grep -F 'People 2' "$work/reopened.txt"
```

The last command checks the **second process**. If you repeat the command with two button presses, the count rises by two more. Use a different profile to test first launch again. Keep scripted input under your control because it can answer host questions.

## Change the application and roll back

Suppose you want the button to say **Guests**. Change the caption and its test together. The state still fits in one byte. Sign with sequence 2 and a fresh filename. This works even when the display version stays the same.

```sh
sed -i 's/People /Guests /g' "$src"
second="$work/tally-2.tnapp"
build_tally &&
  "$host" dev sign "$key" "$declaration" "$kit/target/hello.wasm" 2 "$second" &&
  "$host" releases inspect "$second" "$work/first.json"
```

Review the new digest and any `added_or_changed` permission rows. The first approval still covers only the first bundle. Close any running copy before replacing it.

```sh
install_tally "$second"
printf 'nav\nenter\nquit\n' | tally --line
```

Expect **Guests 0**. Local operator builds keep drafts under the exact approved release. To recover the first count, use its original digest when prompted below.

```sh
install_tally "$first"
printf 'nav\nenter\nquit\n' | tally --line
```

Preview starts at **People 0** again. The desktop reopens **People 2**. Keep the old bundle if you might need to return to it. Signing another build with the old label produces a different release when its sequence changes.

## Run it interactively

For a terminal, run the following directly with the keyboard attached.

```sh
tally --tui
```

Press **F2**, then **Enter** to open Tally. Press **Enter** again to count another person. **Esc** goes back, **F10** opens settings and **Ctrl-D** exits.

For a window, use a Linux graphical session with GTK 4 and PyGObject available to the system Python. Check the bindings, then start the same desktop.

```sh
/usr/bin/python3 -I -B -c 'import gi; gi.require_version("Gtk", "4.0"); from gi.repository import Gtk'
tally --gui
```

Use **F2** or **Home**, select **Tally** and click the counter. Both presentations use the same profile, so a press in the terminal changes what the window shows on the next launch. Close the window to exit.

## Debug a failed turn

| Symptom | What to check |
| --- | --- |
| The Rust test passes but the component fails to build | Check the 1.89.0 Wasm target and the [kit's WIT path](../../guest-kit/bindings.rs). A native test exercises the logic. The packer also checks imports and component encoding. |
| Signing reports a used sequence or an existing file | Keep the old file. Use a higher number for changed inputs and a new output path. An identical retry of the last sequence can write a new file. |
| Preview is refused | Compare the inspected bundle digest with the approved one. Run preview from the same installation that granted approval. |
| Unknown shortcut or missing sidebar entry | Check `"$host" releases list` for the exact name. Install after approval. A [saved sidebar layout](../applications/tn-app.md#controls) overrides shortcut defaults. |
| Package or restricted worker unavailable | Check that the host, worker, approvals and packages came from the same installation. Try preview again before opening private state. |
| The frame looks wrong | Read the full line transcript. Check the control ID and state returned by `step`. Add a test for that event. A temporary `Control::Status` can show a value on screen after a rebuild. |

For a regression test of the host itself, see [the application checks](../../tests/sandbox/README.md#check-local-applications). The `apps releases` check exercises a private build, replacement and draft recovery using a test editor. It uses its own installation and leaves Tally alone.

To withdraw the operator package, run `"$host" releases remove Tally`. This leaves the separate signing directory, source, saved bundles and profile in place.

## Save something another person can use

Tally keeps one private byte. Suppose the person on the door wants to send the final count to the organizer. A private draft alone gives the organizer nothing to open. The [Notes editor](../../applications/notes/src/lib.rs) shows how to save a text document and return a reference to it. Inspect its reviewed example from the repository root without installing it.

```sh
"$host" releases inspect applications/fixtures/notes.tnapp | python3 -m json.tool
```

Compare `declaration.permissions` with `text_adapter`. The first lists what the editor can ask for. The second describes the service calls and information the host may disclose. Follow one save through the source.

1. `Change((7, value))` updates the private draft. Typing sends no service write.
2. `Activate(9)` proposes `Effect::SaveText`. A new note needs `create-text` for the collection. Editing a selected note needs `revise-text` for that item.
3. The host checks the live request and the participant's rules. The signing agent and provider make their own checks. On refusal the editor keeps the draft. On success the host replies with a reference to the accepted revision.
4. In a Create or Edit request, button 10 can return that reference to the caller. Reading the text requires a separate decision.

To add a save button to your own app, declare the optional `text` feature and only the operations you use in the [declaration](../../applications/notes/declaration.json). Give the button a new ID. Return one proposal on activation and handle both success and refusal in `Event::Reply`. Keep the counter usable when the host lacks the feature. If you change the meaning of the stored bytes, change the `state` identifier and test opening an empty draft.

Try a [live save with Notes](../applications/tn-app.md#save-a-note-on-a-network) in a separate participant installation. Use invented text because the provider can read inline notes. Refuse once, check that the draft remains, then approve and verify the saved revision. To test a caller that receives a reference but cannot read the document, [run the two-host comparison](../applications/portable-guest.md#try-the-same-components-on-both-hosts).

## Publish a tested build

Choose the component you actually tested. After the second build above, `$kit/target/hello.wasm` still contains the **Guests** caption even if you restored **People** on the desktop. Rebuild and retest if you want to publish a different version.

Follow [Publish a signed application](../applications/publish-application.md) through enrollment and placement with a new publisher directory. At [Sign release 1](../applications/publish-application.md#sign-release-1), substitute your declaration and packed Wasm for the two Notes inputs. If you opened another terminal, first set `kit` to the absolute path of the copied guest kit.

```sh
bundle="$publisher/tally-1.tnapp"
tn-app publisher sign "$publisher" "$kit/example/declaration.json" \
  "$kit/target/hello.wasm" 1 "$bundle"
tn-app releases inspect "$bundle"
```

Use the **new** digest for [publication](../applications/publish-application.md#publish-then-announce). The enrolled application has its own identity and sequence. Its signed bundle differs from the local build even with identical Wasm. Keep both signing directories private. Share the exact release link and have a second participant [review, install and reopen it offline](../applications/application-releases.md).
