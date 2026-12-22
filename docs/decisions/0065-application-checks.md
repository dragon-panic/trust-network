# 0065. Reuse compilation across offline application checks

Accepted on 2026-12-21. Amends the intermediate output policy in [ADR 0054](0054-offline-acceptance-programs.md). [ADR 0071](0071-ordinary-checks.md) defines which checks run without the experiment tree.

An edit to a form needs a signed component and a restricted worker. A fresh workspace build, three Archives and a timed screening add minutes before the author can see whether a refusal leaves the form intact. A writable build tree shared with the experiment would let test code affect future host builds.

## Decision

The [builder](../../tests/sandbox/build_spec.py) keeps a dedicated Cargo target on the host. Serialize builders, publish copies and replace the manifest last. Keep a disposable build option. Preserve independent source verification in `workspace`.

Use a separate [application inventory](../../tests/sandbox/build_apps.py). Compile the source helpers and decoder before pinning them in the virtual-device presenter, then bind the presenter and worker to the test host. Keep fault and comparison executables out of the installed set. The [launcher](../../tests/sandbox/launcher.c) pins a fixed list of files and omits the registry and host build tree. Verify every mount and digest before creating fresh guest installations. Stable private paths let the host and worker find their sibling approval file even after a concurrent rebuild.

The [selector](../../tests/sandbox/applications.py) defaults to signed guests with scripted replies. Test approval, stale decisions, recovery and actual permission boundaries at the host and service interfaces. Keep provider accounting, distribution, real-time media and repeated installations separately selectable. A full story still crosses those interfaces with real services.

## Consequences

The host retains compiler output. A build ID covers the published files. Rebuild explicitly for changed sources and reviewed packages. The application build includes interruption hooks and virtual devices. Use the [installer](../../applications/tn-app/linux/) for deployment. The [tool tests](../../tests/sandbox/test_tools.py) check the inventories, selection, cache isolation, publication and timing reports.
