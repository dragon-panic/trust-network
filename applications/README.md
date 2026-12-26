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
| Write and exchange a reference | [notes](notes/), [quill](quill/), [caller](caller/) |
| Publish and read | [publisher](publisher/), [reader](reader/), [gazette](gazette/), [chat](chat/) |
| Organize and open files | [files](files/), [viewer](viewer/), [wave](wave/) |
| Play a recording or request a job | [player](player/), [screenings](screenings/), [sessions](sessions/) |
| Edit a photo or estimate an order | [crop](crop/), [square](square/), [panels](panels/) |

Applications that share parts of a form import those [modules](shared/) explicitly. For example, Files, Viewer and Wave each select their own view. Only Files requests organization capabilities. Publisher supplies its signed message inventory from [catalogs](catalogs/).

The desktop opens [System Manager](../docs/applications/managers.md) in the host. Guests can [request private views](../docs/architecture/host-interface.md#private-management-views). The host replies with an acknowledgement or refusal. Reading the installed applications requires separate permission.

## Reproduce a reviewed installation

The [release guide](releases.md) covers deterministic packaging, a standalone editor export and the worker checks. Signing these developer fixtures needs the checkout's [test support](../tests/fixtures/applications/). The [host installer](../runtime/tn-app/linux/) independently checks the exact release against its reviewed inventory. Rebuilding a guest never changes that inventory.
