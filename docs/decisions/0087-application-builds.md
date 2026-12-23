# 0087. Build participant programs and applications independently

Accepted on 2026-12-23. Amends the package boundaries in [ADR 0001](0001-workspace.md) and the classification of [tn in ADR 0008](0008-participant-client.md).

## Problem

An operator wants to install a host before choosing a desktop. An author wants to ship a different editor without rebuilding the host. Bundling sample releases into the host library and seeding approvals during compilation coupled those decisions. A native process with access to the signing agent and a sandboxed editor also required very different reviews despite both being called applications.

## Decision

Keep [participant programs](../../runtime/) in the native workspace. The CLI, Application Host and signing agent can use the SDK and foundation crates. Preserve the SDK as the CLI's only direct workspace dependency. Keep the operator in tools, Calculator in services and the file transfer library alongside its CLI, independent of lab provisioning.

Build [reference applications](../../applications/) as individual Wasm targets. The [guest kit](../../guest-kit/) supplies the shared interface, bindings, packer and a small example. It can be copied out by itself. Applications use the kit without depending on the host. The native worker consumes the interface without building an application. Keep sample signing material and release scenario builders with [test support](../../tests/fixtures/).

Separate [native installation](../../runtime/tn-app/linux/) from the choice of starter packages. An empty installation has a valid empty approval list and a working recovery menu. A starter installation provisions the same binaries with reviewed releases. Both use the [same authority checks](0030-local-application-authority.md) and [worker policy](0060-application-sandbox.md).

## Rationale and consequences

An operator can inspect and admit an editor without rebuilding the trusted programs. A participant can remove both Homes and still reach recovery. The additional Cargo workspaces have independent lockfiles. Verify the [dependency graph](../../tests/architecture/check.py), [separate builds](../../tests/architecture/separate_builds.py), [empty installation](../../tests/application-runtime/releases.py) and [two hosts](../../tests/architecture/compat/) when changing the boundary.

The build split preserved the release signatures, interface, native commands and operator approvals in use at the time. [ADR 0086](0086-application-releases.md) subsequently changed the release contract and added participant selection.
