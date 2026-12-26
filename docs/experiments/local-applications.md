# Local applications and offline playback

On 13 December 2026, both Wasm workers met the pilot targets on one Linux machine. The original comparison used a simulated list. The [installed Player](#installed-player) repeats the timing and memory checks on the shared desktop. Separate trials cover the [restricted worker](#worker-limits), [real decoding](#local-media-trial) and [cached films](#offline-screening).

For a local edit use the [focused checks](../../tests/application-runtime/README.md#run-a-focused-check). The [test timings](offline-tests.md#local-application-checks) include setup, private installations and cleanup.

## Inspector with a full session

On 25 December 2026, the [inspector check](../../tests/application-runtime/inspector.py) drove three fresh Notes pages on one Linux checkout. Each changed a private draft 1,024 times with Network open, saved through a real local IDS and then closed. The [IPC launcher](../../tests/sandbox/README.md#check-local-applications) runs this with `apps inspector`. The table shows the System Manager run on build `202873def401a7d2`.

| Recording mode | Median edit | 95th percentile | Host RSS at open | After 256 edits | After 1,024 edits | Dropped by exit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Off | 0.26 ms | 0.42 ms | 21,188 KiB | 21,628 KiB | 21,628 KiB | — |
| Metadata | 6.63 ms | 8.49 ms | 22,460 KiB | 24,084 KiB | 24,076 KiB | 1,605 |
| Metadata with preview armed for the final 128 edits | 6.77 ms | 8.34 ms | 22,480 KiB | 24,312 KiB | 24,584 KiB | 1,605 |

The earlier compact Inspector build `4606558fe0f9e28d` took 0.26, 7.09 and 7.00 ms at the median. Its recorded runs ended at 23,476 and 23,816 KiB. Two runs of the new build put the metadata median at 7.02 and 6.63 ms. In the second run the metadata process ended 600 KiB above the old result. Between edits 256 and 1,024 it released 8 KiB while the preview process grew by 272 KiB.

Each edit recorded a local action and its outcome. After 256 edits the desktop was replacing the oldest of 512 events. The two recorded runs ended with all slots full, zero gaps and no private sentence in either exported report. The preview appeared on the selected submission and disappeared on promotion to System Manager. Following the provider and circuit identity and going Back twice restored the exact submission. Returning to the compact Inspector kept the preview cleared. Disabling observation left the editor able to save.

The sample covers edits 257 through 1,024. It includes the worker turn, private draft, inspector projection, JSON pipes, Python decoding and field check. It excludes GTK painting. Resident memory comes from the host process in `/proc`, so it includes the display channel and excludes the worker. The close timings of the two recorded runs cannot isolate the price of copying one message. Rebuilding a full table on each edit cost substantially more than displaying an empty one in this run.

In a separate keyboard check the operator stopped answering after approval. The participant selected the pending Save, opened details and resized the terminal from 116 to 52 columns. The same write finished when the operator resumed. At 52 columns the test followed the provider and circuit identity and returned to the filtered Submit. A separate client read the new text and listed revision 2. The [window test](../../tests/application-runtime/managers.py) also sent a retired command and an invalid second approval while waiting.

A fresh session armed the preview and exited after the service had accepted the signed note but before the host could confirm the write locally. Neither the signing audit nor the test log contained the marker sentence. Reopening the same profile showed no preview or capture in the new inspector. Reconciliation confirmed the original save. Another run killed the editor worker with the preview visible. The desktop kept its Home worker and retired the captured text.

### Worker and storage comparisons

On the same build, the [resource check](../../tests/application-runtime/resources.py) opened two Notes pages. Their combined reading was 11.4% of one core against 11.38% sampled independently from the worker processes. Their RSS summed to 32.9 MiB. Idle and suspended workers showed no CPU growth during the comparison. RSS includes any resident pages mapped by both processes.

A persistent draft still occupied 16,384 allocated bytes after the editor closed. Installed kept the disk reading and dropped the live readings. After the test removed the file, Refresh matched the change in filesystem blocks. Shared files and unassignable parts of an encrypted profile stay outside the per-release physical total.

## Files and Viewer

The [signed application trial](../../tests/application-runtime/files.py) used separate restricted workers and a four-second WebM recording. Files saved a folder and exited. Viewer opened the accepted private item, checked its signed digest, then decoded video and audio to virtual devices. The harness summed the stored block lengths from the operator's delivery orders.

| Viewer operation | Additional Archive payload bytes |
| --- | ---: |
| First play | 1,048,576 |
| Replay in a new process | 0 |
| First play in another installation | 1,048,576 |
| Declined play with warm cache | 0 |
| Authorized reader on the first installation using a share link | 0 |

The shared desktop repeated these counts. A selection from Files, a direct Resources list and a completed picker each reached Viewer with one exact revision. Declining the read after each handoff caused zero new delivery. The picker worker had exited before Viewer opened.

The second installation began with the same network pin and encrypted vault. It had no application catalog or block cache. Removing a download left the share at revision 2 in both homes. With Archive stopped, a clean workspace rebuilt the index from IDS and found the same publication by its title, tag and member name. The named reader still had to open the share at the IDS before host cache reuse. Viewer rejected an unsupported text item. A private draft remained invisible until the owner saved the edit. When the IDS accepted the bytes but refused the description, Viewer kept the previous version. Replaying the saved request recovered the same acceptance, then reported a conflict after a competing edit.

Follow the [walkthrough](../applications/files.md) or run `"$HOME/.local/bin/tn-ipc-test" apps files`.

## Installed Player

On 21 December 2026 the [desktop driver](../../experiments/local-applications/measure_desktop.py) started an installed host with Player as the first shortcut in 20 empty profiles. Each launch includes an 80 × 16 pseudo-terminal. The driver opens Player and approves listing two local files. No movie is read or decoded. [Recorded results](../../experiments/local-applications/desktop-results.json) on Linux with a warm filesystem cache follow.

| Complete frame | Median ms | p95 ms | Maximum ms | Workers | Maximum summed peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home | 49.52 | 54.11 | 54.68 | 1 | 21,688 |
| Approved list from launch | 104.36 | 110.05 | 110.25 | 2 | 37,004 |
| Change focus and confirm selection | 0.094 | 0.273 | 1.156 | 2 | — |

The earlier [signed list](../../experiments/local-applications/signed-results.json) opened in 30.71 ms at the median with a 17 MiB combined peak. It started one worker and displayed a built-in list immediately. The desktop keeps a Home worker alive, starts a separate player and waits for permission to show the list. A selection now includes two keyboard events and redraws. In the last process, before 100 alternating selections, the host used 0.043% of one core during three idle seconds. Neither worker used measurable CPU. The desktop met the same 500 ms launch, 50 ms selection and 64 MiB targets.

The [live service exercise](../../tests/application-runtime/README.md#check-a-live-screening) used real local Kerux services and virtual devices. An interrupted archive play, restart and seek matched 1,102,829 ciphertext bytes at 10 picodollars each. Refiling the first receipts left the charge unchanged. The indexed membership cost 100 test credits. Two approved suppliers could serve the entire recording. Four orders delivered 1,048,576 verified bytes for another 1,024 credits. Replaying from the paid cache added zero orders.

## Installed application verification

On 21 December 2026 the [same driver](../../experiments/local-applications/README.md#repeat-the-comparison) ran against a fresh virtual-device installation from a local source archive. The [results](../../experiments/local-applications/installed-results.json) cover 20 fresh profiles with a warm filesystem cache, followed by three idle seconds and 100 confirmed selections in the last profile. The two files were empty. This measures navigation and consent before decoding.

| Observation | Median / p95 / maximum ms | Workers | Maximum summed peak KiB |
| --- | ---: | ---: | ---: |
| [Original Wasmtime list](#what-the-user-waits-for) | 27.90 / 31.95 / 32.39 | 1 | 16,760 |
| Installed Home | 55.65 / 57.92 / 62.25 | 1 | 22,456 |
| Approved Player list from launch | 113.28 / 119.82 / 120.12 | 2 | 38,516 |
| Change focus and confirm | 0.112 / 0.289 / 0.984 | 2 | — |

The original list opened directly. The desktop starts Home, opens a second worker and asks to list the recordings. Each selection now includes two events and redraws. Compared with the [earlier desktop run](#installed-player), median Home and list times rose about 6 and 9 ms respectively. Idle CPU was 0.048% of one core for the host and zero measured for both workers, up from 0.017% for the original host with one idle worker. The memory column adds each process's high-water mark, which may occur at different times. Even the largest observations stayed within 500 ms for launch, 50 ms for selection and 64 MiB for memory.

### Evidence and limits

| Exercise | What ran |
| --- | --- |
| Simulations | Scripted guest replies, the temporary invitation library, the Sessions job and the parts supplier and balances. The [parts journal](../../tests/fixtures/parts.py) persisted orders and replayed receipts. |
| Restricted processes | The [installed Linux checks](../../tests/application-runtime/README.md) exercised separate Wasmtime workers and decoders, descriptor closure, helper substitution, refusal, process death and recovery. The second compatibility host ran in process. Both hosts agreed on ten cases. |
| Local services | Real agent, IDS, Archive, Kerux, CLI and independent vaults ran over local IPC with IP disabled. All [four invitations](../../tests/application-runtime/README.md#verify-publications-and-reader-replacement) required a separate share for private playback. Tests interrupted processes and dropped replies. They did not cut power or cross a public network. |
| Paid test operations | Membership, delivery, settlement and voluntary support used test funds. Offline playback left 9,800 credits after two memberships. Live indexed replay added no orders after four paid deliveries. The simulated parts desk charged 56 credits in its journal trial and 54 in the separate installed trial. |
| Devices | SDL virtual devices and pseudo-terminals exercised timing, keyboard input and redraws. The display build refused dummy devices. Physical screens, speakers and display latency remain unchecked. |

Only reviewed fixtures were admitted. The fixture signing seed is public. Compatibility leaves [third-party admission review](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles) open. Use trusted regular files and the [restricted WebM profile](../experiments/media-streaming.md#webm-cut-format) with AV1 and mono Opus at 320 × 180 and 25 fps. The desktop accepts 1–40 whole seconds and up to 64 MiB per film. Indexed playback requires uniform whole-second cuts. The [image trial](../applications/tn-app.md#inspect-and-install-the-crop-trial) uses bounded grayscale JSON. The edition editor accepts up to nine references. Public release requires an inline selection. Larger documents use IDS streams.

## What the user waits for

| Configuration | Launch median / p95 / max (ms) | Selection median / p95 / max (ms) | Peak through first frame, maximum (KiB) | Idle CPU, host / worker (% of one core) |
| --- | ---: | ---: | ---: | ---: |
| Native line only | 0.332 / 0.459 / 0.627 | 0.007 / 0.022 / 0.098 | 2,384 | 0 / — |
| Native keyboard | 0.286 / 0.589 / 0.623 | 0.017 / 0.038 / 0.171 | 2,464 | 0.018 / — |
| Keyboard with Wasmtime | 27.899 / 31.949 / 32.394 | 0.047 / 0.110 / 0.527 | 16,760 | 0.017 / 0 |
| Keyboard with Wasmi | 3.157 / 3.795 / 4.293 | 0.105 / 0.132 / 1.344 | 7,312 | 0.014 / 0 |

Each of 20 launches started a fresh process with a warm filesystem cache and no engine cache. Time ends at the first complete frame with the first row selected. The twentieth process sat idle for three seconds, then alternated selections 100 times. Each selection ends when the matching redraw arrives. Line mode uses pipes and the keyboard modes use an 80 × 16 pseudo-terminal. The clock covers I/O, including the worker round trip, and excludes physical display refresh.

The original comparison added per-process Linux VmHWM readings at the first frame. Peaks may occur at different times and include shared pages. The [raw results](../../experiments/local-applications/results.json) also include resident memory at that moment. Idle CPU uses changes in schedstat for the single-threaded host and worker. A zero means no execution observed during that interval.

## What the operator installs

| Configuration | Host bytes | Worker bytes with guest | Total bytes with shared libraries | Dependency packages | Clean build (s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native line only | 510,152 | — | 3,170,888 | 0 | 0.278 |
| Native keyboard | 527,048 | — | 3,187,784 | 3 | 1.825 |
| Wasmtime 36.0.24 | 736,624 | 17,018,072 | 20,415,432 | 94 | 44.880 |
| Wasmi 2.0.6 | 736,624 | 2,952,224 | 6,349,584 | 21 | 16.640 |

Machine reported AMD Ryzen AI 7 350, 16 logical CPUs, Linux 7.2.11-arch1-1 and Rust and Cargo 1.89.0. Each configuration used fresh release build directories and a populated Cargo registry. Build time includes the native binaries with prebuilt guest fixtures. It excludes rebuilding those fixtures. Installed sizes count each shared library once, including the loader, libc and libgcc. Dependency counts include distinct package versions in normal and build edges, adding 91 for Wasmtime or 18 for Wasmi over the keyboard baseline.

The Wasmtime worker uses [a minimal feature set](https://docs.wasmtime.dev/examples-minimal.html) with Cranelift, the component model and synchronous calls. Wasmtime 36.0.24 declares Rust 1.86. The newer 48.0.11 LTS needs 1.95. Version 36 [shipped in August 2025](https://github.com/bytecodealliance/wasmtime/releases/tag/v36.0.0) and has a [24-month support window](https://docs.wasmtime.dev/stability-release.html). Review patch releases and the compiler floor before that window closes. These pins describe the measured trial.

The 28,212-byte component uses generated typed bindings. The 160,223-byte core module includes JSON support. Wasmi saves about 14 MB on this installation and starts sooner. A developer targeting the core interface must also implement the buffer layout, serialization and error rules in each guest language. Both workers passed the same event replay and terminal checks before retirement. That comparison includes the different adapters. It cannot isolate interpreter speed or establish which design will cost less to maintain across independent apps.

## Worker limits

The [restricted worker trial](../../tests/application-runtime/README.md#test-a-restricted-worker) is separate from the measurements above. A system-call trace of the default Wasmtime worker recorded a 4,362,076,160-byte virtual mapping and a memory image in a file descriptor. A low process address-space limit would reject that mapping even if few pages ever became resident. The [restricted configuration](../../runtime/tn-app/linux/worker/src/component.rs) reserves 16 MiB for linear memory and disables copy-on-write initialization. The engine enforces a single memory of at most 16 MiB and a single table of at most 1,024 elements per call.

| Rows × label bytes | Open | Browse | List | Select | Play | Feedback |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 × 15 | 3,280 | 2,486 | 12,401 | 7,254 | 8,644 | 7,260 |
| 9 × 140 | 3,280 | 2,486 | 62,089 | 23,867 | 30,393 | 23,873 |

These are Wasmtime fuel units including instantiation, measured with the checked-in Player component. The trial allows 200,000 per call. The tests also exhaust a one-unit budget, invoke the component again in a fresh store and check that a module-defined memory cannot grow beyond its limit or be joined by a second one. Fuel covers guest instructions. It leaves compilation, host conversions and blocked I/O outside its budget.

The [Linux policy](../../runtime/tn-app/linux/policy.c) takes effect after native process startup and before Wasm compilation. It requires pipes on standard input and output, closes higher descriptors, starts a separate session, disables core dumps and limits process address space to 256 MiB and cumulative CPU time to ten seconds. A [seccomp](https://man7.org/linux/man-pages/man2/seccomp.2.html) allowlist permits reads on descriptor zero, writes on descriptor one and a small set of runtime operations. Cranelift still needs permission to change memory to read/execute.

The [probe](../../tests/application-runtime/probe.c) opens a test file, reads an inherited descriptor, creates a Unix socket and forks before applying the policy. Afterward each operation fails. A 300 MiB mapping also fails and the two pipes still work. The [driver](../../tests/application-runtime/isolation.py) also checks that the actual Wasmtime process entered a separate session, has no effective capabilities, has no-new-privileges set and has one more seccomp filter than its parent. The outer IPC launcher already denies IPv4 and IPv6. That denial alone tells us nothing about the inner filter.

## Signed release and failure recovery

The original signed trial measured the list package with a worker built with just that guest on its allowlist. [Recorded on the same machine](../../experiments/local-applications/signed-results.json), 20 fresh processes reached a usable list in 30.71 ms at the median and 32.71 ms at worst. The 95th percentile of 100 warm selections was 0.067 ms. The largest combined first-frame peak was 17 MiB. The worker consumed no measured CPU in a three-second idle interval. The host consumed 0.017% of one core. The installed pair, shared libraries and 28,636-byte package totalled 20,831,172 bytes. The clean native build took 42.75 seconds with 110 dependency packages. All three pilot targets held with a warm filesystem cache.

| Budget | Enforcement |
| --- | --- |
| Two seconds for startup and compilation | The [host](../../crates/trust-app-runtime/src/worker.rs) starts the clock before spawning the installed sibling. It waits for policy setup, sends the inspected bytes and requires a ready marker after type checking and instantiation. |
| 250 ms for one synchronous call | Nonblocking pipes and a single monotonic deadline across writes and reads. A partial header, slow trickle or full input pipe cannot reset the clock. |
| 256 KiB per encoded request or response | Reject the length before allocation. Only one request is outstanding. A response outside a call ends the session. |
| 96 KiB of Wasmtime hostcall fuel | The [store](../../runtime/tn-app/linux/worker/src/component.rs) charges nested values during conversion from Wasm. A reduced-budget test forces conversion failure with instruction fuel to spare. |
| 16 KiB of state, 64 controls, 4,096 bytes of text per control | The [runtime](../../crates/trust-app-runtime/src/lib.rs) checks sizes, unique control IDs and activation. The trusted host checks references and requested effects. Escaping can exhaust the encoded frame first. |

The [fault tests](../../runtime/tn-app/tests/failure.py) withhold startup, stall a large write, send slow, malformed and excessive replies and terminate the worker. They exercise both terminals, reaping, recovery and fresh approval. The [signed replay](../../tests/application-runtime/player.py) compares fresh and reused workers. The [media tests](../../tests/application-runtime/media/desktop.py) kill the responsible worker during playback and verify cleanup. Another worker can keep Home available. Reopening Player requires fresh references.

### Scope of the review

The [release loader](../../runtime/tn-app/src/desktop/sandbox.rs) checks the developer signature and package digest. The [restricted worker](../../crates/trust-app-runtime/src/admission.rs) separately requires the exact approved package before parsing a component. The signature covers a digest and length, interface, state, requested feature, publisher and application name. There is no WASI, native image deserialization, shell command, SDK connection or signer in the guest. Player receives approved labels, durations, opaque references and interaction data. The trusted terminal escapes non-ASCII and control characters. Approvals use host data. Item numbers have meaning only in the issuing host instance.

This trial assumes trusted installed binaries, a functioning local kernel and a responsive local filesystem. The startup marker reports readiness. The [Linux installer](../../runtime/tn-app/linux/) separately pins each helper image in its caller. The deadline controls pipe waits and cannot interrupt an OS hang inside process creation or reaping. The policy runs after native startup. It permits executable memory changes for the JIT. Neither the test launcher nor these probes constitute independent security review. Keep third-party code and media disabled. The public test seed is unsuitable for a real publisher.

The trial maintainer owns the standalone engine pins and must check [Wasmtime advisories](https://github.com/bytecodealliance/wasmtime/security/advisories), update the lockfile and rerun the engine and restriction tests before distributing a build. Operators own updates to installed binaries, libseccomp and the OS. Retire an unsupported build rather than allowing it to accept new input. The [authority decision](../decisions/0030-local-application-authority.md) applies independently of engine choice.

## Local media trial

[Reproduce the decoder and presentation checks](../../tests/application-runtime/media/README.md). The [recorded runs](../../experiments/local-applications/media/results.json) use Linux x86-64, Rust 1.89.0, a Ryzen AI 7 350 and 320 × 180 video at 25 fps. Each row is one process per engine. Rates include pipe copies to a test harness without display pacing. Encoding includes local preparation and assembly.

| Selection | Input bytes | Encode seconds | Frames | Mono samples | dav1d fps | rav1d-safe fps |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Four seconds | 637,358 | 0.41 | 100 | 192,000 | 961 | 552 |
| Forty seconds | 19,606,573 | 5.03 | 1,000 | 1,920,000 | 688 | 462 |
| From 10 seconds to the end | 14,731,220 | — | 750 | 1,440,000 | 680 | 458 |

Both isolated workers matched every raw video and PCM byte from the FFmpeg comparison using libdav1d and libopus. The reference shares codec implementations with the default decoder. The [rav1d-safe comparison](https://github.com/imazen/rav1d-safe) exercises a different AV1 implementation. Continuous decoding uses one initialization and does not reset audio at cut boundaries. A cold start after the first cut lacks the preceding 20 ms Opus packet. Both the reference and the worker prepend 960 silent samples in that case. The fixture has a 7 ms timestamp offset and fixed packet cadence. These rules cannot be extrapolated to general WebM.

The default decoder executable measured 477,232 bytes plus shared libraries. Its startup resident memory for the long film was 4,420 KiB. The optional rav1d-safe 0.7.0 executable measured 4,684,840 bytes and 5,504 KiB at startup. Both ran faster than presentation rate. The default trial uses installed dav1d and Opus. The optional comparison has its own dependencies and [licensing terms](https://crates.io/crates/rav1d-safe/0.7.0). No codec dependency enters the SDK, participant client or component worker.

A four-second playback with a 1.2 second pause took 5.25 seconds on SDL3 virtual devices. The presenter uses consumed PCM bytes to schedule pictures. Both streams carried matching 40 ms timestamps with no missing or repeated blocks across the continuous film. This measures data alignment and virtual device pacing. Physical screen latency, sound quality, device buffering, battery cost and the slowest target hardware remain unmeasured.

The [shared process policy](../../runtime/tn-app/linux/policy.c) gives the decoder its own process and three pipes. It retains the 256 MiB address-space and ten-second CPU ceilings. It cannot request executable mappings. The [probe](../../tests/application-runtime/probe.c) checks this additional restriction and both output pipes. Device or policy failure prevents media reads. The trusted side still includes SDL, output validation, the OS and any local source adapter. Operators must update the installed codecs and SDL along with the host. This trial has no independent review for arbitrary media.

## Offline screening

[Player and Screenings](../../applications/shared/player.rs) use the same portable recording controls. Screenings can also request an optional live service. The [guest rebuild](../../applications/releases.md#rebuild-the-guest) verifies the components and signed packages. The [portable desktop trial](#portable-desktop-trial) compares two hosts.

| Signed app | Operator-selected WebM files | Authorized encrypted cache |
| --- | --- | --- |
| Player | Line and keyboard | Line |
| Screenings | Line | Line and keyboard |

The [offline experiment](../../tests/application-runtime/README.md#check-the-offline-screening) took 7.894 seconds with `apps offline` and 8.011 seconds on repeat with the same verified programs. Two two-second cuts allow the first block to be withheld. A direct seek to second 2 reproduced the expected 1,003,313 bytes. The source refused an unaligned request at second 3. The desktop reached second 3 by opening the preceding cut and skipping its first second, then played through the end. Approval through completion took 1.287 and 1.290 seconds. The four combinations of app and source each restarted playback at zero.

The full trial (`apps offline-full`) took 72.558 seconds on the same build. Each line trace selects the four-second film, refuses once, approves once, pauses, resumes, seeks to two seconds, stops and exits. The keyboard run of Screenings seeks in two-second steps to the ten-second cut of the long film. The continuous screening took 39.640 seconds from approval to end on SDL virtual devices. The host reported all forty successive second positions. Linux read notifications showed that a refusal left the share unread, and that approval led to a read. The same host and media binaries handle all four combinations. Only the installed source interprets membership records. Neither app receives a filename, share, wallet or movie bytes.

[Preparation](../../tests/fixtures/screening.py) buys two memberships with 200 of Jo’s 10,000 test credits and obtains the private shares. It copies ciphertext from local staging. The experiment measures no network delivery. The agent has one imported key before the lock and is unavailable during playback. With IP sockets disabled and the original service paths absent, the source can only use previously cached blocks. The balance stayed at 9,800. SHA-256 snapshots of every regular file in the lab and agent home were unchanged. Only the private library receives output checkpoints.

The [source](../../tests/fixtures/tn-source.rs) uses the signed activation reference to pin each selection. It verifies the viewer, pass and covered edition again before streaming. The indexed writer checks the share against the signed root and length. With the first data block withheld, starting from zero failed before output. Starting at ten seconds still produced all 14,731,220 bytes of the reference suffix with exactly one initialization. A different slot’s revision, a non-boundary start, invalid pass, wrong viewer, damaged edition, share and index were refused.

The operator trusts the library location, viewer and network pins, installed programs and local clock. The host checks expiry during playback and the source checks it when reading blocks. A retained share remains usable outside the application. The offline source has a 64 MiB cap per stream and cannot request delivery. The separate [live trial](../../tests/application-runtime/README.md#check-a-live-screening) checks supplier changes, interruption, reconciliation and payment limits across seeks.

## Portable desktop trial

On 21 December 2026 the [Linux terminal host](../applications/tn-app.md#try-the-desktop) and an [independent headless host](../../tests/architecture/compat/src/main.rs) ran the same signed Caller and Notes 1.0.0 releases under sandbox 0.7.0. Each used the original component bytes and generated its own Wasmtime binding. The [ten cases](../../guest-kit/compat/cases.json) compared accepted text, refusal or recovery, service operations and delivery of the reference. [Rebuild the handoff bundle](../../tests/architecture/compat/README.md#compare-two-hosts) to repeat the cases on [sandbox 0.8.0](../architecture/host-interface.md).

| Synthetic case | Observation on both hosts |
| --- | --- |
| Change field 7 and redraw twice | Friday at six stayed in the field. Zero writes. |
| Refuse Save, then retry in a fresh trace | Refusal kept the draft. Approving the retry produced one write. Replaying the activation left the count at one. |
| Withhold optional text or required intents | Notes could draft without saving. Caller could not start without its required feature. |
| Cancel, then create and return | One accepted write at item 3 revision 1. Caller received a fresh reference. Approving its read made one content call. |
| Refuse the caller's read | One write, a returned reference and zero content calls. |
| Change persona before return | One accepted write and no result for the replacement. |
| Lose the save reply | The simulated service retained one revision. Reconciliation found it without a second write. |

The headless implementation runs synthetic cases in-process. It has no OS isolation around the engine. The terminal host uses the [worker limits](#worker-limits). The [terminal trace](../../tests/application-runtime/roundtrip.py) observed one Home worker, one waiting Publisher worker and a separate editor worker. Killing either the editor or the caller during approval invalidated the answer. The [replacement trace](../../tests/application-runtime/desktop_check.py) stalled Notes and checked the new worker's PID and recovered text. The simulation keeps drafts and in-flight calls for one host process. A profile remembers choices across runs. The [personal desktop](../applications/tn-app.md#save-a-note-on-a-network) also saves encrypted drafts and pending submissions.

### Signed Friday editions

The [two-installation exercise](../../tests/application-runtime/combined.py) (`apps matrix`) used real local operator, IDS, Archive, agent and participant processes with restricted guests. Each of Sidebar with Notes, Sidebar with Quill, Shortcuts with Notes and Shortcuts with Quill started with fresh vaults and a new network. Each produced a signed home edition at revision 1. The author changed Home with a draft open. Viewer and Wave independently requested the same private WebM revision. The host refused one read, one cross-subject disclosure and one edition preview before the approved operations.

The participant CLI verified the publication after the desktop exited. Jo could read the release at sequence 1. None of the three references authorized a private read. The protected Files link let Jo download the recording into Viewer. Stopping the share denied a fresh opening while the saved copy played offline. The announcement remained public until the desktop separately suspended it at sequence 2. Playback used virtual devices.

In [a separate run](../../tests/application-runtime/reader_services.py), the host exited after acceptance of a signed submission. Reconciliation recovered that revision without another submission. A reader with a new profile used the private follow to reject an older mirror. Restoring the same cut produced no duplicate alert. The independent participant verified the document and the extracted historical copy. Neither run exercised physical power loss or public Internet transport.

### What stayed active

The [Sessions fixture](../../tests/application-runtime/activity_check.py) played a four-second WebM through the restricted decoder and virtual audio and video devices. Leaving the page preserved playback. F6 or losing the responsible worker stopped it. A worker lost before approval could not start it. The separately approved 60-second job belonged to an in-memory test provider. Closing Activity preserved the job. Reopening it queried status. The trial covered disconnection, reconnection, cancellation, expiry and a second persona. No external provider was charged.
