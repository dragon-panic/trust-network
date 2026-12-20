# Faster feedback on service recovery and full system checks

**Proposal, 20 December 2026.** The [current tests](../tests/sandbox/README.md) use the installed launchers. These experiments would extend their coverage or move expensive work off the development machine. No host changes are needed for the quick suite.

## Decide whether a shared clock across processes is useful

The [in-process checks](../features/services/tracker_time.feature) drive the same supplier and overload gate as the node. The [real process checks](../features/services/archive_trackers.feature) still cover independent buyers, operator permissions, restarts and silence on fallback routes. Use the [comparison](../docs/experiments/offline-tests.md) to decide whether a failure actually needs deterministic control of several processes.

Only pursue a shared clock if a failure depends on events across process boundaries that the current checks cannot reproduce. In that case use a dedicated test controller and a private Unix socket per trial. Give every participant its own offset. Require an acknowledgment after each participant drains the work ready at a given second. Keep IPC timeouts and a watchdog on a real monotonic clock. Leave the system clock and shipping programs alone.

**Target and risk.** Seek a reproducible trace of that failure in less than five seconds. A barrier can hide scheduling races or deadlock two participants waiting for one another. Inject delayed responses and participant failure, require a diagnostic on a missing acknowledgment and compare both recovery orders with real installations. Keep the entire real-time observation interval in the system suite.

**Permission and rollback.** The current implementation works under the installed launcher. A new prebuilt executable would need review of the fixed file list in the [launcher](../tests/sandbox/launcher.c) and owner installation of the reviewed binary. No clock-setting privilege is needed. If traces diverge, remove the controller, retain the process checks and restore the earlier reviewed launcher and matching program set.

## Run independent source and network verification on a lab host

Run the [four-path comparison](../tests/netlab/README.md#read-a-note) on both launchers using the same binaries and service checks. The [transport independence plan](transport-independence.md#verification-record) records the first verified run.

The [measurements](../docs/experiments/offline-tests.md) separate the seconds spent testing a finished build from the minutes spent checking all sources and real timers. Multiple compiler jobs also slow local feedback.

1. Give a dedicated unprivileged Linux account a clean checkout and the two locked Cargo dependency sets. Install the reviewed [IPC](../tests/sandbox/README.md) and [network](../tests/netlab/README.md) launchers for that path. Use a disposable work directory per revision. Build acceptance programs once per revision and report their manifest ID alongside the revision.
2. Run the quick and full selections on those programs. Run the independent source check as a separate job. Include the ordinary Cargo profile periodically and before release. Keep explicit real media, expiry and large-transfer checks. Run the virtual link matrix separately with the network lab. Record exit status, timing logs, scenario differences, disk high-water mark and redacted link reports. Discard the checkout and scratch afterwards.
3. Compare ten revisions locally and on the host before relying on it. Require all old scenarios, matching failures and expected link drops. Fail a trial deliberately by omitting a feature and by mixing binaries. Require both faults to surface. Treat a missed job as an outstanding check.

**Expected gain and risk.** Local editing can continue during the full run, with no second compiler competing for the developer's CPU. The lab still pays for compilation and elapsed timers. A stale checkout could give a false pass. Pin the revision and keep source verification independent of the prebuilt result.

**Permission and rollback.** An owner would need to provision the account, dependencies, trusted launchers and a job trigger. The mixed lab requires user and network namespaces, veth, netem and access to `/dev/net/tun`. Give the offline job no IP capability. Avoid host network administration privileges, shared writable Cargo output and deployment credentials. To roll back, disable the trigger, revoke the account's access, discard job storage and run the documented commands locally.

## Measure the cost of retaining normal development builds

The [disk measurements](../docs/experiments/offline-tests.md#disk-footprint) show 52 GiB under `target/debug/incremental` and 24 GiB under `target/debug/deps`. Those directories belong to ordinary Cargo workflows. The offline acceptance runner never writes to them.

Compare two disposable checkouts at the same revision, one at a time. Measure the default Cargo profile first. For the second set `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=1` on the build commands. Keep the toolchain, features and workloads identical. Record elapsed time and allocated bytes after a clean build, one edit to a leaf package, one SDK edit and a return to the original source. Repeat three times and remove each trial directory on exit. Run the existing source and architecture checks before suggesting any project default.

**Expected gain and risk.** Disabling incremental builds removes that category of storage. The observed 52 GiB accumulated over many builds, so a fresh tree will save less. Test a target of at least 30% less retained output with no more than 20% slower median edit builds. Reduced debug information can make a debugger less useful. Check a breakpoint, source location and local variables before adopting a profile.

**Permission and rollback.** The experiment needs temporary disk space and no additional privileges. A change to default profiles would affect every contributor and warrants a separate decision. Leave the existing cache in place during evaluation. Remove the two environment overrides to return to ordinary Cargo behavior.
