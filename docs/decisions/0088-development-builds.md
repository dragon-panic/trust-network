# 0088. Sign development builds offline

Accepted on 2026-12-23. Extends [application releases](0086-application-releases.md) and [independent builds](0087-application-builds.md).

## Problem

An author wants to press the button in a freshly built component before joining a network. The public fixture key lets anyone sign as the example author. Accepting an unsigned file on every launch would let a later build replace the reviewed code.

## Decision

Give each project a [private signing directory](../../runtime/tn-app/src/desktop/publisher.rs). Generate a random namespace GUID, subject and signing key there. Use the namespace in the signed network field solely for local builds. Keep the same declaration, code signature, release sequence and bundle format. The directory has no network attachment. Publishing requires signing for an enrolled identity and supplying the [usual evidence](../protocols/application-releases.md).

Use the existing [operator approval](../../runtime/tn-app/src/desktop/releases.rs) for one exact bundle and role. Keep the [restricted worker](0060-application-sandbox.md), host permissions and participant admission rules unchanged. No directory, compiler, signer or shortcut has standing permission to replace the selected bytes.

## Rationale and consequences

An author who controls an [empty installation](../applications/portable-guest.md#install-a-local-development-build) can run the example offline. Everyone using that installation sees its operator packages. Use a separate installation and profile for experiments. A changed package gets a different pin and a fresh draft. The [release exercise](../../tests/application-runtime/releases.py) checks that reinstating the original package recovers its draft.
