# Reference applications

Each directory with a [declaration](notes/declaration.json) builds one Wasm application. Its Rust entry point, such as [Notes](notes/src/lib.rs), receives events through the [guest kit](../guest-kit/) and returns a view. Native programs and trusted adapters live under [runtime](../runtime/).

Run `./desktop` from the checkout root to [open the Applications catalogue](../docs/applications/tn-app.md#try-all-the-apps) with sample data. The launcher uses the signed fixtures.

Starting a new project? [Build, test and run a counter](../docs/guides/application-development.md) using a private copy of the kit.

## Build one application

Use Linux x86-64 Rust 1.89.0 with the `wasm32-unknown-unknown` target. Keep `applications/` and `guest-kit/` side by side. From their parent, fetch both sets of locked dependencies once and build the editor.

```sh
cargo fetch --locked --manifest-path guest-kit/Cargo.toml
cargo fetch --locked --manifest-path applications/Cargo.toml
applications/build.sh notes
cmp applications/target/notes.wasm applications/fixtures/notes.wasm
```

The build runs offline. Use an absolute `CARGO_TARGET_DIR` to place the output elsewhere. With no arguments the script builds Notes and Caller. Each name below selects a separate Cargo target. Use `crop-previous` for the older Crop component.

| Job | Targets |
| --- | --- |
| Navigate and choose | [sidebar](sidebar/), [shortcuts](shortcuts/), [resources](resources/) |
| Manage applications and networks | [applications](applications/), [networkmanager](networkmanager/) |
| Write and exchange a reference | [notes](notes/), [quill](quill/), [caller](caller/) |
| Publish and read | [publisher](publisher/), [reader](reader/), [gazette](gazette/), [chat](chat/) |
| Organize and open files | [files](files/), [viewer](viewer/), [wave](wave/) |
| Play a recording or request a job | [player](player/), [screenings](screenings/), [sessions](sessions/) |
| Edit a photo or estimate an order | [crop](crop/), [square](square/), [panels](panels/) |

Applications that share parts of a form import those [modules](shared/) explicitly. For example, Files, Viewer and Wave each select their own view. Only Files requests organization capabilities. Publisher supplies its signed message inventory from [catalogs](catalogs/).

## Build the optional managers

**Application Manager** keeps the package name `Applications`. **Network Manager** uses `NetworkManager`. Either can be installed separately. The host chooser and recovery controls work without either guest.

```sh
applications/build.sh applications networkmanager
cmp applications/target/applications.wasm applications/fixtures/applications.wasm
cmp applications/target/networkmanager.wasm applications/fixtures/networkmanager.wasm
cargo test --locked --offline --manifest-path applications/Cargo.toml -p tn-applications -p tn-networkmanager
python3 -B tests/fixtures/applications/desktop_packages.py
```

The final command reproduces the signed fixtures with the public test key and prints their package digests. The guests [ask the host to open a view](shared/desktop.rs). Its contents stay with the host. Application Manager can also [request an inventory](../docs/applications/application-releases.md#use-applications) under its separate signed permissions. The release field accepts up to 2,000 printable ASCII characters without spaces. This leaves room to edit a [qualified IDS link](../crates/trust-protocol/src/resources/address.rs) while viewing an inventory page. A failed paste clears the previous link.

## Reproduce a reviewed installation

The [release guide](releases.md) covers deterministic packaging, a standalone editor export and the worker checks. Signing these developer fixtures needs the checkout's [test support](../tests/fixtures/applications/). The [host installer](../runtime/tn-app/linux/) independently checks the exact release against its reviewed inventory. Rebuilding a guest never changes that inventory.
