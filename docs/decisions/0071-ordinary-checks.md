# 0071. Keep builds and regression tests independent of experiments

Accepted on 2026-12-22. Extends [workspace boundaries](0001-workspace.md), [offline acceptance](0054-offline-acceptance-programs.md), [transport comparison](0056-transport-comparison.md) and [application checks](0065-application-checks.md).

## Problem

A developer preparing a desktop installation could remove old benchmark results and lose the program that checks a signed release. Even Cargo needed experiment sources to compile examples and acceptance steps. The directory had become part of ordinary development through test imports and build paths.

## Decision

The root workspace, installation, offline acceptance and application checks must work with the top-level `experiments/` directory absent. Keep [guest reproduction](../../applications/guest-kit/releases.md) with the portable kit. Keep [desktop checks](../../tests/application-runtime/), [disposable participants and suppliers](../../tests/fixtures/), [network workloads](../../tests/netlab/) and the [independent comparison host](../../tests/architecture/compat/) under tests. The comparison host keeps a separate Cargo workspace and lockfile so its engine dependencies stay out of the SDK.

An experiment may reuse a test fixture. For example, the [personal network exercise](../../experiments/network/personal.py) uses the same participant setup as the recovery drill. Measurements, saved reports and optional workloads selected through their own experiment features can remain under experiments.

## Consequences

The [IPC launcher](../../tests/sandbox/launcher.c) mounts the experiment tree only for the explicit `experiment` command. This exercises the boundary on every source workspace run and every prebuilt application run. The [architecture check](../../tests/architecture/check.py) rejects Cargo targets sourced there. The [selector tests](../../tests/sandbox/test_tools.py) check the location and existence of each application driver. Updating an archived result requires no change to a normal build.
