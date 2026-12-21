# Local applications and offline playback

On 13 December 2026, both Wasm workers met all three pilot targets on one Linux machine. Opening the list took under 500 ms at the median, a warm selection took under 50 ms at the 95th percentile and the sum of peak resident sizes through the first frame stayed below 64 MiB. The [engine comparison](../../experiments/local-applications/README.md#repeat-the-comparison) uses trusted fixtures and simulated playback. Separate trials cover the [restricted worker](#worker-limits), [real decoding](#local-media-trial) and [cached films](#offline-screening).

## Files and Viewer

The [signed application trial](../../experiments/local-applications/files_trial.py) used separate restricted workers and a four-second WebM recording. Files saved a folder and exited. Viewer opened the accepted private item, checked its signed digest, then decoded video and audio to virtual devices. The harness summed the stored block lengths from the operator's delivery orders.

| Viewer operation | Additional Archive payload bytes |
| --- | ---: |
| First play | 1,048,576 |
| Replay in a new process | 0 |
| First play in another installation | 1,048,576 |
| Declined play with warm cache | 0 |
| Authorized reader on the first installation using a share link | 0 |

The second installation began with the same network pin and encrypted vault. It had no application catalog or block cache. Removing a download left the share at revision 2 in both homes. With Archive stopped, a clean workspace rebuilt the index from IDS and found the same publication by its title, tag and member name. The named reader still had to open the share at the IDS before host cache reuse. Viewer rejected an unsupported text item. A private draft remained invisible until the owner saved the edit. When the IDS accepted the bytes but refused the description, Viewer kept the previous version. Replaying the saved request recovered the same acceptance, then reported a conflict after a competing edit.

Follow the [walkthrough](../applications/files.md) or run `"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/files.py`.

## What the user waits for

| Configuration | Launch median / p95 / max (ms) | Selection median / p95 / max (ms) | Peak through first frame, maximum (KiB) | Idle CPU, host / worker (% of one core) |
| --- | ---: | ---: | ---: | ---: |
| Native line only | 0.332 / 0.459 / 0.627 | 0.007 / 0.022 / 0.098 | 2,384 | 0 / — |
| Native keyboard | 0.286 / 0.589 / 0.623 | 0.017 / 0.038 / 0.171 | 2,464 | 0.018 / — |
| Keyboard with Wasmtime | 27.899 / 31.949 / 32.394 | 0.047 / 0.110 / 0.527 | 16,760 | 0.017 / 0 |
| Keyboard with Wasmi | 3.157 / 3.795 / 4.293 | 0.105 / 0.132 / 1.344 | 7,312 | 0.014 / 0 |

Each of 20 launches started a fresh process with a warm filesystem cache and no engine cache. Time ends at the first complete frame with the first row selected. The twentieth process sat idle for three seconds, then alternated selections 100 times. Each selection ends when the matching redraw arrives. Line mode uses pipes and the keyboard modes use an 80 × 16 pseudo-terminal. The clock covers I/O, including the worker round trip, and excludes physical display refresh.

The [driver](../../experiments/local-applications/measure.py) adds per-process Linux VmHWM readings at the first frame. Peaks may occur at different times and include shared pages. The [raw results](../../experiments/local-applications/results.json) also include resident memory at that moment. Idle CPU uses changes in schedstat for the single-threaded host and worker. A zero means no execution observed during that interval.

## What the operator installs

| Configuration | Host bytes | Worker bytes with guest | Total bytes with shared libraries | Dependency packages | Clean build (s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native line only | 510,152 | — | 3,170,888 | 0 | 0.278 |
| Native keyboard | 527,048 | — | 3,187,784 | 3 | 1.825 |
| Wasmtime 36.0.24 | 736,624 | 17,018,072 | 20,415,432 | 94 | 44.880 |
| Wasmi 2.0.6 | 736,624 | 2,952,224 | 6,349,584 | 21 | 16.640 |

Machine reported AMD Ryzen AI 7 350, 16 logical CPUs, Linux 7.2.11-arch1-1 and Rust and Cargo 1.89.0. Each configuration used fresh release build directories and a populated Cargo registry. Build time includes the native binaries with prebuilt guest fixtures. It excludes rebuilding those fixtures. Installed sizes count each shared library once, including the loader, libc and libgcc. Dependency counts include distinct package versions in normal and build edges, adding 91 for Wasmtime or 18 for Wasmi over the keyboard baseline.

The Wasmtime worker uses [a minimal feature set](https://docs.wasmtime.dev/examples-minimal.html) with Cranelift, the component model and synchronous calls. Wasmtime 36.0.24 declares Rust 1.86. The newer 48.0.11 LTS needs 1.95. Version 36 [shipped in August 2025](https://github.com/bytecodealliance/wasmtime/releases/tag/v36.0.0) and has a [24-month support window](https://docs.wasmtime.dev/stability-release.html). Review patch releases and the compiler floor before that window closes. These pins describe the measured trial.

The 28,212-byte component uses generated typed bindings. The 160,223-byte core module includes JSON support. Wasmi saves about 14 MB on this installation and starts sooner. A developer targeting the core interface must also implement the buffer layout, serialization and error rules in each guest language. Both workers passed the same [event replay](../../experiments/local-applications/fixtures/trace.json) and [terminal checks](../../experiments/local-applications/verify.py). That comparison includes the different adapters. It cannot isolate interpreter speed or establish which design will cost less to maintain across independent apps.

## Worker limits

The [restricted worker trial](../../experiments/local-applications/README.md#test-a-restricted-worker) is separate from the measurements above. A system-call trace of the default Wasmtime worker recorded a 4,362,076,160-byte virtual mapping and a memory image in a file descriptor. A low process address-space limit would reject that mapping even if few pages ever became resident. The [restricted configuration](../../experiments/local-applications/worker/src/component.rs) reserves 16 MiB for linear memory and disables copy-on-write initialization. The engine enforces a single memory of at most 16 MiB and a single table of at most 1,024 elements per call.

| Rows × label bytes | Open | Select | Activate | Playback feedback |
| --- | ---: | ---: | ---: | ---: |
| 2 × 15 | 2,967 | 3,032 | 3,066 | 2,968 |
| 127 × 500 | 53,036 | 71,436 | 73,845 | 71,372 |

These are Wasmtime fuel units including instantiation, measured with the checked-in component. The trial allows 200,000 per call. The tests also exhaust a one-unit budget, invoke the component again in a fresh store and check that a module-defined memory cannot grow beyond its limit or be joined by a second one. Fuel covers guest instructions. It leaves compilation, host conversions and blocked I/O outside its budget.

The [Linux policy](../../experiments/local-applications/worker/policy.c) takes effect after native process startup and before Wasm compilation. It requires pipes on standard input and output, closes higher descriptors, starts a separate session, disables core dumps and limits process address space to 256 MiB and cumulative CPU time to ten seconds. A [seccomp](https://man7.org/linux/man-pages/man2/seccomp.2.html) allowlist permits reads on descriptor zero, writes on descriptor one and a small set of runtime operations. Cranelift still needs permission to change memory to read/execute.

The [probe](../../experiments/local-applications/worker/probe.c) opens a test file, reads an inherited descriptor, creates a Unix socket and forks before applying the policy. Afterward each operation fails. A 300 MiB mapping also fails and the two pipes still work. The [driver](../../experiments/local-applications/isolation.py) also checks that the actual Wasmtime process entered a separate session, has no effective capabilities, has no-new-privileges set and has one more seccomp filter than its parent. The outer IPC launcher already denies IPv4 and IPv6. That denial alone tells us nothing about the inner filter.

## Signed release and failure recovery

The [signed trial](../../experiments/local-applications/README.md#check-the-signed-fixture) measures the list package with a worker built with just that guest on its allowlist. [Recorded on the same machine](../../experiments/local-applications/signed-results.json), 20 fresh processes reached a usable list in 30.71 ms at the median and 32.71 ms at worst. The 95th percentile of 100 warm selections was 0.067 ms. The largest combined first-frame peak was 17 MiB. The worker consumed no measured CPU in a three-second idle interval. The host consumed 0.017% of one core. The installed pair, shared libraries and 28,636-byte package totalled 20,831,172 bytes. The clean native build took 42.75 seconds with 110 dependency packages. All three pilot targets held with a warm filesystem cache.

| Budget | Enforcement |
| --- | --- |
| Two seconds for startup and compilation | The [host](../../applications/tn-app/src/worker.rs) starts the clock before spawning the installed sibling. It waits for policy setup, sends the inspected bytes and requires a ready marker after type checking and instantiation. |
| 250 ms for one synchronous call | Nonblocking pipes and a single monotonic deadline across writes and reads. A partial header, slow trickle or full input pipe cannot reset the clock. |
| 256 KiB per encoded request or response | Reject the length before allocation. Only one request is outstanding. A response outside a call ends the session. The previous view is all the state, so its encoded size is also below the 1 MiB state budget. There is no draft or disk state. |
| 96 KiB of Wasmtime hostcall fuel | The [store](../../experiments/local-applications/worker/src/component.rs) charges nested values during conversion from Wasm. A reduced-budget test forces conversion failure with instruction fuel to spare. |
| 64 KiB of UTF-8 view text, 127 rows and one button | Check both prior and proposed views. The host independently compares each row with its own source and rejects duplicate controls, changed bindings and proposals outside the current activation. Escaping can exhaust the encoded frame first. |

The [fault tests](../../applications/tn-app/tests/failure.py) withhold startup, stall a large write, send slow, malformed and excessive replies, and terminate a worker while the user considers approval or plays an item. They check both terminals, process reaping, the last valid view, fresh approval after restart and a parallel instance. Worker errors and private strings stay off the confirmation surface. A failed first view exits. Later failures leave only restart and exit. The [host tests](../../applications/tn-app/src/host/tests.rs) also replay an expired activation and session ID after recovery.

### Scope of the review

The [loader](../../applications/tn-app/src/release.rs) pins a test credential. The restricted worker separately requires exact fixture bytes before parsing a component. The signature covers a digest and length, interface, state, requested feature, publisher and application name. There is no WASI, native image deserialization, shell command, SDK connection or signer in the guest. The application sees only the list and interaction data sent to it. The trusted terminal escapes non-ASCII and control characters. Approvals use host data. Item numbers have meaning only in the issuing host instance.

This trial assumes trusted installed binaries, a functioning local kernel and a responsive local filesystem. The startup marker distinguishes builds of the installed worker. It cannot attest to the executable. The deadline controls pipe waits and cannot interrupt an OS hang inside process creation or reaping. The policy runs after native startup. It permits executable memory changes for the JIT. Neither the test launcher nor these probes constitute independent security review. Keep third-party code and media disabled. The public test seed is unsuitable for a real publisher.

The trial maintainer owns the standalone engine pins and must check [Wasmtime advisories](https://github.com/bytecodealliance/wasmtime/security/advisories), update the lockfile and rerun the engine and restriction tests before distributing a build. Operators own updates to installed binaries, libseccomp and the OS. Retire an unsupported build rather than allowing it to accept new input. The [authority decision](../decisions/0030-local-application-authority.md) applies independently of engine choice.

## Local media trial

[Reproduce the decoder and presentation checks](../../experiments/local-applications/media/README.md). The [recorded runs](../../experiments/local-applications/media/results.json) use Linux x86-64, Rust 1.89.0, a Ryzen AI 7 350 and 320 × 180 video at 25 fps. Each row is one process per engine. Rates include pipe copies to a test harness without display pacing. Encoding includes local preparation and assembly.

| Selection | Input bytes | Encode seconds | Frames | Mono samples | dav1d fps | rav1d-safe fps |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Four seconds | 637,358 | 0.41 | 100 | 192,000 | 961 | 552 |
| Forty seconds | 19,606,573 | 5.03 | 1,000 | 1,920,000 | 688 | 462 |
| From 10 seconds to the end | 14,731,220 | — | 750 | 1,440,000 | 680 | 458 |

Both isolated workers matched every raw video and PCM byte from the FFmpeg comparison using libdav1d and libopus. The reference shares codec implementations with the default decoder. The [rav1d-safe comparison](https://github.com/imazen/rav1d-safe) exercises a different AV1 implementation. Continuous decoding uses one initialization and does not reset audio at cut boundaries. A cold start after the first cut lacks the preceding 20 ms Opus packet. Both the reference and the worker prepend 960 silent samples in that case. The fixture has a 7 ms timestamp offset and fixed packet cadence. These rules cannot be extrapolated to general WebM.

The default decoder executable measured 477,232 bytes plus shared libraries. Its startup resident memory for the long film was 4,420 KiB. The optional rav1d-safe 0.7.0 executable measured 4,684,840 bytes and 5,504 KiB at startup. Both ran faster than presentation rate. The default trial uses installed dav1d and Opus. The optional comparison has its own dependencies and [licensing terms](https://crates.io/crates/rav1d-safe/0.7.0). No codec dependency enters the SDK, participant client or component worker.

A four-second playback with a 1.2 second pause took 5.25 seconds on SDL3 virtual devices. The presenter uses consumed PCM bytes to schedule pictures. Both streams carried matching 40 ms timestamps with no missing or repeated blocks across the continuous film. This measures data alignment and virtual device pacing. Physical screen latency, sound quality, device buffering, battery cost and the slowest target hardware remain unmeasured.

The [shared process policy](../../experiments/local-applications/worker/policy.c) gives the decoder its own process and three pipes. It retains the 256 MiB address-space and ten-second CPU ceilings. It cannot request executable mappings. The [probe](../../experiments/local-applications/worker/probe.c) checks this additional restriction and both output pipes. Device or policy failure prevents media reads. The trusted side still includes SDL, output validation, the OS and any local source adapter. Operators must update the installed codecs and SDL along with the host. This trial has no independent review for arbitrary media.

## Offline screening

The [screening guest](../../experiments/local-applications/screening/src/lib.rs) implements the same WIT in a separate Rust crate. It selects a film, labels its button **Watch film** and changes the heading when the host reports playing or paused. Its component is 28,727 bytes. The signed developer package is 29,155 bytes. The [rebuild](../../experiments/local-applications/README.md#rebuild-the-guest) checks both components, and the restricted worker accepts only those exact bytes. This tests two apps on one host. The [portable desktop trial](#portable-desktop-trial) compares two hosts.

| Signed app | Operator-selected WebM files | Authorized encrypted cache |
| --- | --- | --- |
| List | Line and keyboard | Line |
| Kerux | Line | Line and keyboard |

In the [offline experiment](../../experiments/local-applications/README.md#check-the-offline-screening), each line trace selects the four-second film, refuses once, approves once, pauses, resumes, seeks to two seconds, stops and exits. The keyboard run of Kerux seeks in two-second steps to the ten-second cut of the long film. A separate continuous screening took 39.613 seconds from approval to end on SDL virtual devices. The host reported all forty successive second positions and a single start. Linux read notifications showed that a refusal left the share unread, and that approval led to a read. The same host and media binaries handle all four combinations. Only the installed source interprets membership records. Neither app receives a filename, share, wallet or movie bytes.

[Preparation](../../experiments/local-applications/prepare.py) buys two memberships with 200 of Jo’s 10,000 test credits and obtains the private shares. It copies ciphertext from local staging. The experiment measures no network delivery. The agent has one imported key before the lock and is unavailable during playback. With IP sockets disabled and the original service paths absent, the source can only use previously cached blocks. The balance stayed at 9,800. SHA-256 snapshots of every regular file in the lab and agent home were unchanged. Only the private library receives output checkpoints.

The [source](../../applications/kerux/examples/tn-source.rs) uses the signed activation reference to pin each selection. It verifies the viewer, pass and covered edition again before streaming. The indexed writer checks the share against the signed root and length. With the first data block withheld, starting from zero failed before output. Starting at ten seconds still produced all 14,731,220 bytes of the reference suffix with exactly one initialization. A different slot’s revision, a non-boundary start, invalid pass, wrong viewer, damaged edition, share and index were refused.

The operator trusts the library location, its viewer and network pins, installed programs and local clock. The host checks expiry during playback and the source checks it when reading blocks. A retained share remains usable outside the application. No online revocation check, remote dispatch or spending capability exists in the player. Each source invocation has its own 64 MiB stream cap. A paid source would also need a cumulative grant across read-ahead and seeks. The experiment establishes no such payment authority.

## Portable desktop trial

On 20 December 2026 the [Linux terminal host](../applications/tn-app.md#try-the-desktop) and an [independent headless host](../../experiments/local-applications/compat/src/main.rs) ran the same signed Caller and Notes 1.0.0 releases under [sandbox 0.2.0](../research/host-interface.md). Each used the original component bytes and generated its own Wasmtime binding. The [ten cases](../../experiments/local-applications/compat/cases.json) compared accepted text, refusal or recovery, service operations and delivery of the reference. [Rebuild the handoff bundle](../../experiments/local-applications/README.md#compare-two-hosts) to reproduce them.

| Synthetic case | Observation on both hosts |
| --- | --- |
| Change field 7 and redraw twice | Friday at six stayed in the field. Zero writes. |
| Refuse Save, then retry in a fresh trace | Refusal kept the draft. Approving the retry produced one write. Replaying the activation left the count at one. |
| Withhold optional text or required intents | Notes could draft without saving. Caller could not start without its required feature. |
| Cancel, then create and return | One accepted write at item 3 revision 1. Caller received a fresh reference. Approving its read made one content call. |
| Refuse the caller's read | One write, a returned reference and zero content calls. |
| Change persona before return | One accepted write and no result for the replacement. |
| Lose the save reply | The simulated service retained one revision. Reconciliation found it without a second write. |

The headless implementation runs synthetic cases in-process. It has no OS isolation around the engine. The terminal host uses the [worker limits](#worker-limits). The [terminal trace](../../experiments/local-applications/roundtrip.py) observed one Home worker, one waiting Publisher worker and a separate editor worker. Killing either the editor or the caller during approval invalidated the answer. The [replacement trace](../../experiments/local-applications/desktop_check.py) stalled Notes and checked the new worker's PID and recovered text. Drafts and in-flight calls last only for this host process. A profile remembers choices across runs.

### Signed Friday editions

The [local service exercise](../../experiments/local-applications/desktop_services.py) enrolled Nightingale, Dragon and Jo in an empty personal network. The agent authenticated the installed host. The host distinguished packages and instances. Each combination used the same Publisher and service, a fresh note key, and the same exact media references. An independent client reopened each signed edition after desktop shutdown. Placement disclosure and public release used separate participant commands.

| Home | Editor | Home publication | Independent result |
| --- | --- | --- | --- |
| Sidebar | Notes | 1 | Nightingale, note revision 1 and both approved media references |
| Sidebar | Quill | 2 | Same checks with a fresh note |
| Shortcuts | Notes | 3 | Same checks with a fresh note |
| Shortcuts | Quill | 4 | Original signature verified after dropping the submission reply |

Jo read all four public announcements. Reads of the invitation and recording failed. The trial refused Dragon's private photograph before choosing Nightingale's. Audio and images were a generated tone and JPEG color samples. No curator acted. This used real agent, IDS and signature checks over local IPC. It did not test public Internet transport, power failure or a mobile OS.

### What stayed active

The [Sessions fixture](../../experiments/local-applications/activity_check.py) played a four-second WebM through the restricted decoder and virtual audio and video devices. Leaving the page preserved playback. F6 or losing the responsible worker stopped it. A worker lost before approval could not start it. The separately approved 60-second job belonged to an in-memory test provider. Closing Activity preserved the job. Reopening it queried status. The trial covered disconnection, reconnection, cancellation, expiry and a second persona. No external provider was charged.
