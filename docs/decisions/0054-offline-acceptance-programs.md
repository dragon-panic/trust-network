# 0054. Build the offline acceptance programs once

Accepted on 2026-12-19.

[ADR 0056](0056-transport-comparison.md) adds the SDK reader and shares the participating programs with the direct network trial.

The [offline launcher](../../tests/sandbox/README.md) discards participant homes, sockets and test writes after each run. Discarding all Cargo output with them made two different scenario selections pay for much of the same compilation. Mounting a writable host target tree would let test code change programs later executed outside the sandbox.

[ADR 0065](0065-application-checks.md) changes the default retention of intermediate output and adds a separate application inventory.

## Decisions

- Keep compilation separate from the launcher's `spec` command. The [builder](../../tests/sandbox/build_spec.py) produces the Cucumber runner, seven applications and the independently resolved SDK client with locked, offline Cargo builds. Discard intermediate build output.
- Publish the executable files under a dedicated directory. The [installed launcher](../../tests/sandbox/launcher.c) opens a fixed list of files, rejects symlinks and pins each descriptor before entering the guest. Give the guest read-only mounts of those files and the digest manifest. Omit the Cargo registry.
- Check the entire set before starting a scenario. Pass its location to the [runner](../../tests/acceptance/main.rs). Resolve feature files and helper scripts against the mounted checkout. Give each run fresh writable storage and retain the Unix socket probe and IP restrictions.
- Keep `workspace` as an independent source build, including Cargo tests, dependency checks and documentation tests. Preserve direct `cargo test` support for contributors without the Linux launcher.
- Resolve the outside client from its own manifest and lockfile while sharing the Cargo output directory. Cargo decides which dependencies are compatible. Keep optimizations for the offline checks local to their build or guest.
- Schedule whole features across a bounded number of processes. Each worker reads the same verified executables and creates fresh scenario state. A short selection is explicit. An unfiltered run discovers all features.

## Consequences

Changing feature selection, test data, scripts or operator settings can exercise the same executables. Rebuild explicitly when changing compiled inputs. The reported build ID identifies the executable set. It does not identify the current checkout or authenticate its author. Prepare programs from a trusted checkout.

A process that already opened the files can finish with its original generation. A reader that encounters a mixture during publication fails the digest check. Repeating a run costs a read of the nine programs and no Cargo work. A fresh build pays the compilation cost again.
