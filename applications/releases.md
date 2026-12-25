# Reproduce desktop packages

Run these checks from a Trust Network checkout. The public test key is for fixtures. To try your own build, [sign it offline and install it locally](../docs/applications/portable-guest.md#install-a-local-development-build). Use a dedicated wallet to [publish an application](../docs/applications/publish-application.md) under your own identity. For a standalone component build, use the [guest kit](../guest-kit/README.md).

## Rebuild the guest

Use Rust 1.89.0 on Linux x86-64, Python 3.11 or newer and OpenSSL 3. Install the target and fetch dependencies once with network access. Run from the repository root.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.89.0
cargo fetch --locked --manifest-path guest-kit/Cargo.toml
cargo fetch --locked --manifest-path applications/Cargo.toml
applications/rebuild-desktop.sh
```

[rebuild-desktop.sh](rebuild-desktop.sh) compares the [portable releases](fixtures/), including [Player and Screenings](shared/player.rs), byte for byte. The [packer](../guest-kit/pack/src/main.rs) rejects imports. See [release declarations](#reproduce-the-portable-guests) and [installation review](../runtime/tn-app/linux/#release-admission) before replacing a fixture.

The current world is `tn:host@1.0.0`. All frames carry bindings and messages, even when both lists are empty. [Publisher](catalogs/publisher.json) signs its English inventory. The Spanish, French and Italian translation files stay outside the package. See [how to use them](../docs/applications/languages.md).

## Check the signed fixture

With OpenSSL 3 and `bin` pointing to a [text installation](../docs/applications/tn-app.md#take-a-seat), run

```sh
python3 -B tests/fixtures/applications/desktop_packages.py
python3 -B tests/application-runtime/player.py "$bin"
python3 -B tests/application-runtime/releases.py "$bin"
```

[desktop_packages.py](../tests/fixtures/applications/desktop_packages.py) reproduces the signed packages from the components. The fixture signing seed comes from [RFC 8032 test 1](https://www.rfc-editor.org/rfc/rfc8032#section-7.1). Anyone can use that key. The [package checks](../crates/trust-app-runtime/src/admission.rs) and [installation record](../runtime/tn-app/linux/#release-admission) constrain the exact bytes allowed to run.

The worker writes `TNR2` after policy setup. The host sends the verified package prefixed by a four-byte little-endian length. The worker checks the approved bytes, checks the world and instantiates with an empty linker before returning `TNA1`. Each subsequent frame carries at most 256 KiB of JSON. Each call uses a fresh store and instance while the worker retains the compiled component.

The [replay](../tests/application-runtime/player.py) compares Player and Screenings across restarts, rejects malformed frames and tests altered releases. The [installation checks](../tests/application-runtime/installed.py) change the package during approval and exercise helper substitution.

## Review a text declaration

Compare [Notes](fixtures/notes.json) with its [read-only test package](fixtures/notes-readonly.json). Both use `notes.wasm`. Both offer Create and Edit. Only the first requests permission to list the collection, create a new item, revise a selection or return a result. The read-only package, [Resources without a list request](fixtures/resources-nolist.json) and [Observe](fixtures/observe.json) stay outside the [installation inventory](../runtime/tn-app/linux/reviewed.json). Use the [two-host exercise](../guest-kit/compat/README.md) to test the first two with synthetic data. The [offline snapshot exercise](../docs/architecture/host-interface.md#offline-snapshot-fixture) uses Observe, which shares `notes.wasm` and requests only a filtered local snapshot.

Follow the [signed text rules](../docs/architecture/host-interface.md#signed-text-permissions) when editing the [application declaration](notes/declaration.json). The [package producer](../tests/fixtures/applications/desktop_packages.py) supplies the publisher key, length and digest. List the operations the guest can propose, including optional ones, with the exact supported scope. A release can request both read and revise on a selection. A read alone cannot save. [Resources](fixtures/resources.json) requests a collection list separately. The [installation checks](../tests/application-runtime/releases.py) sign invalid declarations over the same Letter component to check that inspection and approval both refuse them.

## Build the photo fixtures

Use the [same pinned Rust toolchain](#rebuild-the-guest) from the repository root. The [build script](rebuild-desktop.sh) builds the [Crop sample](crop/) twice. The `clip` feature selects the 1.4 behavior. The [Square guest](square/) builds independently against the same WIT, with no manual input. Each build must match its corresponding component and signed package. The packer rejects imports. The host and restricted worker each pin executable bytes.

```sh
applications/rebuild-desktop.sh
cargo test --locked --offline -p trust-tests --lib application_bundles
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" apps images distribution
```

[Preview and installation](../docs/applications/tn-app.md#inspect-and-install-the-crop-trial) use the same [inspector](../runtime/tn-app/src/kit.rs). The [test publisher](../tests/fixtures/application_bundles.rs) supplies the editor examples. The file consists of `TNP1`, a four-byte big-endian length, a signed JSON manifest and the concatenated signed portable release, WIT, ramp, guide and example. Each dependency has its own encrypted stream. The header and five streams form one signed Merkle edition. A direct attachment needs no tracker or keys. A link includes the signed IDS record, public key material for the streams and a separately approved tracker context. Never use this distribution method for a private item.

[images.py](../tests/application-runtime/images.py) exercises the restricted worker with both releases. [distribution.py](../tests/application-runtime/distribution.py) runs the multi-process [release scenario](../features/applications/merkle_releases.feature) and [resource actions](../features/applications/resource_actions.feature) with worker launches enabled. It also checks the [curator paths](../features/applications/knowledge_gardens.feature). Running the release feature alone exercises delivery, inspection and consent without a Wasm runtime. Keep third-party bundles and media disabled pending [independent review](../plans/local-applications.md#safety-criteria-before-running-third-party-bundles).

## Export a standalone editor kit

With the guest toolchain selected and dependencies cached, create a new directory outside the checkout.

```sh
kit="$(mktemp -d)/editor"
python3 applications/export-photo.py "$kit"
(cd "$kit" && ./build.sh && sha256sum --check SHA256SUMS)
```

The [exporter](export-photo.py) copies both editor sources, packer, shared interface, digests and build inputs. It includes [instructions for an independent developer](photo-kit.md). The exported directory has no runtime, signing material or access to an installation. A clean rebuild of the sample checks the kit. Record independent authorship and host results separately before considering a public interface.

## Reproduce the portable guests

To build the editor and caller outside this checkout, follow the [standalone tutorial](../docs/applications/portable-guest.md). It also runs both hosts against the rebuilt bytes.

Use the [Rust 1.89.0 toolchain](#rebuild-the-guest) with the Wasm standard library, OpenSSL and Python 3.11 or newer. From the repository root run `applications/rebuild-desktop.sh`. It builds each application target separately, checks imports with the packer, compares component bytes and reproduces the signed [declarations](../tests/fixtures/applications/desktop_packages.py) using the public test key. Use `--update` only after inspection. Review the complete signed package digest before changing the [seed inventory](../runtime/tn-app/linux/reviewed.json). Existing installations can [update an approved release](../docs/applications/portable-guest.md#install-another-editor) independently.

The [WIT](../guest-kit/wit-host/host.wit) generates [guest](../guest-kit/bindings.rs) and [worker](../runtime/tn-app/linux/worker/src/component.rs) bindings. [Shortcuts](shortcuts/src/lib.rs) assigns its own button numbers. The [host](../runtime/tn-app/src/desktop/sandbox.rs) checks declaration bytes, signature, digest and frame before applying a proposal. Use the [installation exercise](../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures) for the real worker, line transcript, replacement and pseudo-terminal checks.
