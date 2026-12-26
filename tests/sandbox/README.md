# Test local IPC with IP sockets disabled

The signing agent binds a Unix socket and checks the peer's UID, PID and executable. A sandbox that denies `bind` or `getsockopt` prevents that check, even in a writable directory. This Linux launcher runs both sides together and keeps the agent policy in force.

## Build once and run scenarios

[Install the launcher](#install-a-trusted-copy) first. The installation commands include one build from a trusted checkout. To build another set of programs, repeat the following command. The [builder](build_spec.py) uses locked, offline Cargo builds without running the tests. The independent SDK client keeps its own lockfile and shares the host Cargo target `target/tn-ipc-cache/` with the applications and test runner. Use `--fresh` to bypass the cache and discard that build’s intermediates. You can remove the cache between builds without affecting published programs.

```sh
python3 -B tests/sandbox/build_spec.py
```

The builder prints an ID for the ten programs in `target/debug/acceptance/`. Each `spec` command prints the ID it verified. It uses those programs directly, without launching Cargo or mounting its registry. The acceptance build of `tn` includes the `test-worker` feature for [confined read probes](../application-runtime/cli_isolation.py). Keep this build out of participant installations. Choose a tier or pass repository-relative feature paths.

| Command after `tn-ipc-test` | What runs |
| --- | --- |
| `spec --development` or `spec --quick` | Short checks, including network permissions, signed records, tracker renewals, a two-block transfer and local applications |
| `spec --integration` | Development plus process restarts, independent clients, private collections, device enrollment, expiry, payments and recovery |
| `spec --system` | All features under `features/`, including long real-time observations, media and large transfers |

The [tier lists](run.py) are cumulative. Each tier starts up to four feature processes. The system tier discovers new files automatically. The separate [virtual network lab](../netlab/README.md) owns IP traffic. Run `workspace` for independent source verification.

```sh
~/.local/bin/tn-ipc-test spec --development
~/.local/bin/tn-ipc-test spec --integration
~/.local/bin/tn-ipc-test spec --system
~/.local/bin/tn-ipc-test spec features/services/tracker_time.feature
~/.local/bin/tn-ipc-test spec features/applications/personas.feature features/network/networks.feature
~/.local/bin/tn-ipc-test spec
```

Plain `spec` runs every feature in one process. Explicit paths run sequentially by default. Use `--jobs 1` through `--jobs 4` after `spec` to set the worker limit. For example, `spec --integration --jobs 1` runs the integration files one by one. `spec --jobs 4` selects the same files and scheduling as `spec --system`. Parallel runs print each feature's output when it finishes. Each worker runs one scenario at a time. Every scenario has a private temporary home. Workers share read-only programs. A failure in any feature fails the command.

The [tracker lab](../acceptance/archive_trackers/clock.rs) calls the same publisher and overload gate as the node. It runs each scheduled second in sequence. It can lose a reply after applying a record, reopen the supplier journal and give the tracker a different clock. Only this fixture controls protocol time. The [real process checks](../../features/services/archive_trackers.feature) still wait for renewal, inspect fallback traffic for 13 seconds and check expiry. See [the time decision](../../docs/decisions/0055-tracker-time.md).

The [media steps](../acceptance/media.rs) encode each film once per process, on first use. Each scenario gets private copies of the cuts and playlist. Scenarios still publish, transfer, corrupt and decode their own files. The original bytes live in memory until the worker exits.

**Rebuild after editing Rust, manifests, lockfiles or embedded data.** Each explicit build replaces the whole set. A run checks that the files belong together. It cannot tell whether your source has changed. You can change feature files, runtime scripts, wallets, policy and other scenario inputs while keeping the same programs. The [design decision](../../docs/decisions/0054-offline-acceptance-programs.md) describes how the launcher pins them.

The builder uses a development profile with debug assertions, disables incremental compilation and debug symbols, and sets optimization level 2 for `curve25519-dalek`, `ed25519-dalek`, `sha2`, `digest` and `block-buffer`. The source verification command `workspace` applies the two dependency optimizations and disables incremental output in its private Cargo home. It still builds from source and runs unit, integration, acceptance and documentation tests. Use `workspace --standard` for the unmodified Cargo test profile. Neither option changes the host profiles or registry.

The [device feature](../../features/network/devices.feature) runs the [signed note case](../netlab/workloads/note_fifo.py) with separate local homes. The extra executable, `note-reader`, keeps the same storage circuit open while the operator withdraws access. The focused run prints a `tn-note` record after both roles succeed. To compare it with QUIC, follow the [four-path trial](../netlab/README.md#read-a-note). Neither offline tier selection nor changing the virtual device requires rebuilding.

## Exercise a full filesystem

From the repository root run `tests/sandbox/retention-full.sh`. Bubblewrap runs each socket-free Rust test on a separate 256 KiB tmpfs under the caller's socket restrictions. The first test fills only the IDS volume. The first failure interrupts summary staging. The second interrupts journal replacement after retirement. Both cases reopen the same state before freeing space. A second private mount tests application installation. Exhaust the filesystem before staging the update and again at selection replacement. Reopen the original pin while the volume is still full. Ordinary library runs skip both tests because they need the small mount.

## Check local applications

Use the [Linux worker](../../runtime/tn-app/linux/) and [media prerequisites](../application-runtime/media/README.md). Cache the [comparison host](../architecture/compat/) dependencies with `cargo fetch --locked --manifest-path tests/architecture/compat/Cargo.toml`. Install the current launcher after reviewing its fixed file list. Prepare both sets once from the repository root.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" --timings apps
"$HOME/.local/bin/tn-ipc-test" apps orders
```

Choose the smallest [group or check](applications.py) that covers the change. Groups are independent. Multiple names run in order, once per check. When a selection contains both versions, the longer check takes precedence for `matrix` and `story`, `orders-full` and `orders`, or `offline-full` and `offline`.

| Arguments | Coverage |
| --- | --- |
| `apps` or `apps contracts` | `forms`, `player`, `editions` use real signed guests with scripted replies. `forms` compares native and A2UI turns for every workspace member |
| `apps installed` | `draft`, `images`, `releases`, `desktop`, `preferences`, `roundtrip` cover installation, recovery and the four Home and editor pairs |
| `apps desktop-launch` | Start the [temporary desktop](../../docs/applications/tn-app.md#try-all-the-apps) with the prepared test programs, launch the catalogue entries, check automatic permissions in System Manager and switch networks. Requires FFmpeg. |
| `apps managers` | System Manager, private Inspector, worker controls, saved pins, network activity, context change and offline access |
| `apps inspector` | [Desktop measurement](../application-runtime/inspector.py) over 1,024 Notes edits each with recording off, metadata and a one-message preview |
| `apps resources` | Compare two Notes workers with Linux CPU and RSS counters. Check disk space before and after closing an editor and removing a persistent draft. Exercise separate desktops, delayed display, admission, cancellation, a lost save reply and restart. |
| `apps releases` | Start with an [empty installation](../../runtime/tn-app/linux/#start-without-applications), sign and replace a private development build, install Sidebar and Letter, reopen a private draft, remove the applications and return to host settings. Also check updates, stale approvals and recovery with the starter set. |
| `apps integration` | `notes`, `orders`, `publications`, `localization` use local services, scoped agents and interrupted work |
| `apps channels` | Exercise [private channels](../application-runtime/channels.py) through Resources, Publisher, Reader and Chat, including a photo generated with FFmpeg |
| `apps presentation` | Compare line and window modes, import a local A2UI form and exercise signed Notes, Publisher and Reader through local services |
| `apps localization` | [Offline language packs](../../docs/applications/languages.md), draft preservation, fallback and stale reviews |
| `apps frozen` | Install [Seeds](../application-runtime/seeds/README.md) and [Errand](../application-runtime/errand/README.md), exercise the print display, keyboard, line mode and theme recovery |
| `apps frozen-gtk`, `apps frozen-js` | Same private save with GTK and JavaScriptCore respectively, with the dependencies of `graphical` and `renderer` |
| `apps print` | Independently written text display, signed applications and real service scenario |
| `apps widgets` | Optional GTK memory, startup and reconstruction measurements on the private Broadway display |
| `apps renderer` | [JavaScript display](../../docs/experiments/presentation-chromium.md) with JavaScriptCore GI 4.1, PyGObject and in-memory elements |
| `apps chromium` | Same optional display with sandboxed Chromium at `/usr/lib/chromium/chromium`. Requires a working nested browser sandbox |
| `apps replacement` | [Replace a Linux installation](../../docs/experiments/presentation-replacement.md), restore selected data and compare withdrawal for independent and copied readers |
| `apps graphical` | [GTK widgets and local services](../application-runtime/README.md#check-the-graphical-desktop) on a private Unix-socket display. Includes the temporary desktop. Requires GTK 4, PyGObject, gtk4-broadwayd and FFmpeg. |
| `apps text-playlist` | Publish three recordings with the text-only host and decline playback before the first delivery |
| `apps playlist` | Three recordings, named readers, reorder, resume in another player and withdraw while retaining an offline copy |
| `apps community` | Four installations, separate editor and reader seats, new and former members, changed programs, desk outage, restart and withdrawal |
| `apps mixed` | Publish and correct a post, follow from another installation, open a mixed feed, compare photo pixels and attachments, replay offline and withdraw a work |
| `apps story` | Publish and withdraw one invitation, verify private access and play a one-second offline copy |
| `apps matrix` | Repeat the service story for all four pairs with four-second media |
| `apps distribution` | [Publish Notes](../application-runtime/publisher.py), verify Archive delivery, install through two routes, check [sidebar upgrades](../acceptance/local_applications/handoff.rs) and [test guest consent, recovery and independent updates](../acceptance/publications/participants.rs) under restricted workers. |
| `apps economics` | Compare catalogs and suppliers. |
| `apps orders-full` | Five installed operations with cancellation and two lost replies |
| `apps files`, `apps media`, `apps live` | Real expiry, decoder comparisons or live settlement |
| `apps offline` | [Encrypted cache](../application-runtime/README.md#check-the-offline-screening), missing opening block, replay and completion after a seek |
| `apps offline-full` | Finish all four replays, seek to ten seconds and time continuous playback of all 40 seconds |
| `apps isolation`, `apps helpers`, `apps activity`, `apps compat` | Kernel policies, helper substitution, session ownership or independent host compatibility |

The text-only host pins just the worker. The playback test host includes explicit interruption hooks. Its virtual-device presenter verifies its own sources and decoder. Each run uses private copies and only reviewed packages. Rebuild with `--apps` when compiled inputs, helper pins, the review list or packages change. A plain acceptance build updates only `spec`. See [ADR 0065](../../docs/decisions/0065-application-checks.md).

## Other checks

```sh
~/.local/bin/tn-ipc-test probe
~/.local/bin/tn-ipc-test
~/.local/bin/tn-ipc-test architecture
~/.local/bin/tn-ipc-test experiment experiments/identity/tn.py
~/.local/bin/tn-ipc-test workspace
~/.local/bin/tn-ipc-test workspace --standard
```

Every invocation first [tests the boundary](probe.py), including a separate client process, Unix peer credentials, a FIFO, a refused socket bind outside the writable tree and four denied IP socket attempts. On its own the launcher runs the [architecture checks](../architecture/README.md), then the 12 [participant](../../features/applications/tn.feature) and 12 [persona](../../features/applications/personas.feature) scenarios.

These source checks build in private temporary storage. Use `ipc features/network/devices.feature` to run the architecture checks and one feature from source. Without paths, `ipc` selects the participant and persona features. Combine unattended experiments in one invocation to share a build. The workspace command copies the mounted source trees into `/work/target/checkout` before running `cargo test --workspace --locked --offline`. This keeps late documentation tests on the same sources as the initial build while you keep editing. Test output goes to the terminal. There is no interactive input from the host. The agent checks create their own controlling terminal.

## Measure a run

Put `--timings` before the suite. Save stderr so Cargo messages and timing records survive scrolling. Normal test output stays on stdout.

```sh
log=$(mktemp)
"$HOME/.local/bin/tn-ipc-test" --timings spec --system 2>"$log"
python3 -B tests/sandbox/timings.py --limit 5 --baseline experiments/sandbox/system.txt "$log"
```

Check the launcher's exit status and read the log on failure. The [reporter](timings.py) reads one invocation and ignores lines without the `tn-time ` prefix. It ranks features by combined scenario time and identifies the slowest scenarios by file, line and name. A failed check, incomplete report or mismatch in scenario counts returns a nonzero status. See the [measured runs](../../docs/experiments/offline-tests.md) for examples.

The optional `--baseline` check requires every recorded scenario, including repeated examples, and permits additions. It compares the feature path, source line and name. Moving or renaming a scenario requires reviewing the difference. Use `experiments/sandbox/development.txt` or `experiments/sandbox/integration.txt` for the corresponding shorter selection. Omit the option for a single feature.

| Measurement | Scope |
| --- | --- |
| Total | Elapsed guest time, including the isolation probe. Launcher startup and teardown fall outside it. |
| Artifacts | Check read-only mounts, verify all file digests and record the build ID for `spec` or `apps`. |
| Setup, application and teardown | Prepare private installations, time each named check including any service fixtures and clean up. Nested feature times are included in the check. |
| Snapshot and build | Copy sources for `workspace`. Compile test targets with `--no-run` in timed source checks. |
| Tests | Run the prebuilt harness or Cargo tests, including nested work. |
| Executables | Time inside Cargo tests preparing application binaries and the outside client. |
| Acceptance | Time inside tests spent running Cucumber. |

Timed runs execute one scenario at a time in each worker. With parallel workers the total is elapsed wall time, while tests and acceptance show summed worker time. Use `--timings spec --jobs 4` for a parallel measurement and `--timings spec` for a sequential measurement. Concurrent scenarios can wait on one another's synchronous steps, which would count the same wait several times. Untimed single-process runs allow four concurrent scenarios. Other Rust tests retain their usual scheduling. The executable and acceptance times are already included in test time.

Use `python3 -B tests/sandbox/test_tools.py` for the [publication, selection and report checks](test_tools.py).

## Install a trusted copy

Follow the [Linux setup](../../GETTING_STARTED.md#build-on-linux), including fetching both Cargo workspaces. Use Linux with openat2, unprivileged user namespaces, a merged `/usr`, system Rust, Cargo, Python 3.11 or later and native build tools under `/usr`, a C compiler, libseccomp headers and [Bubblewrap](https://github.com/containers/bubblewrap) with `--ro-bind-fd` and `--disable-userns`. Tested with Bubblewrap 0.13.1. The sandbox does not mount a personal rustup installation.

Review [the launcher](launcher.c) and [build command](build.sh). From the repository root, install once as your own user. Keep the destination outside directories writable by the coding agent.

```sh
tests/sandbox/build.sh
install -D -m 0700 target/tn-ipc-test "$HOME/.local/bin/tn-ipc-test"
"$HOME/.local/bin/tn-ipc-test" probe
python3 -B tests/sandbox/build_spec.py
```

The build records absolute paths to this checkout and the cached Cargo registry. Rebuild and review before replacing the installed executable if either moves or the launcher changes. Changes to test selectors in [run.py](run.py) take effect inside the sandbox on the next invocation.

When using Codex with restricted networking, give recurring approval only to the installed binary's **absolute path**. Run that command outside the parent socket filter because child processes inherit restrictions. Bubblewrap applies the test policy before starting any project code. A failed setup stops the run. Keep general network access disabled. An approval for a writable checkout script, a compiler or an arbitrary command runner would let other commands run outside both sandboxes.

## What a test can reach

- The launcher starts a fresh network and PID namespace, clears the environment, closes extra descriptors and disconnects stdin. A [seccomp filter](https://man7.org/linux/man-pages/man3/seccomp_rule_add.3.html) permits only Unix socket creation and blocks io_uring. Even loopback TCP and UDP are unavailable.
- Only `experiment` mounts the top-level `experiments/` directory. The [workspace and application checks](../../docs/decisions/0071-ordinary-checks.md) run without it.
- The source trees, including `runtime/`, `guest-kit/` and `applications/`, the manifests and `/usr` are read-only. From `target/`, `spec` gets ten executables and a manifest. The separate `apps` set has seventeen executables, an approval file and a manifest. Other checks receive the read-only Cargo registry. The host home, Git metadata, agent settings, host `/tmp` and personal runtime directory are absent. Keep private files and live host sockets out of mounted trees. Read-only mounts can still expose existing contents.
- The test workspace is `/work`. A private tmpfs at `/work/target` holds temporary files, homes and sockets. Both `TMPDIR` and the guest `/tmp` point into that tree. The tests use real processes, executable files and `/proc` inside this namespace. They cannot contact another installation through the host's abstract socket namespace.
