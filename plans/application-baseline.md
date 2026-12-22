# Application migration inventory

[Consolidation plan](application-consolidation.md) · [Terminal commands](../docs/applications/tn-app.md) · [Files commands](../docs/applications/files.md)

Use this ledger to check a replacement before retiring its old command. The numbers refer to stages in the plan. All five original worlds exported guest logic without service imports. A worker call can propose an operation. Count the decision at the host or service separately.

## What each path must preserve

| Original entry and world | Permission, state and failure to preserve | Check and replacement |
| --- | --- | --- |
| [Service endpoints](../features/applications/kerux_operators.feature), operator relay | Match signed role, profile and caller. Recover payment projections, outstanding deliveries and revocation across restart. Keep subprocess forwarding local. | Stage 1 repeats the operator scenarios with the Service Host. The [architecture review](../tests/architecture/connections.py) tracks local dials. |
| [Transit](../features/network/transit.feature) | Standing agreement, path, budget hold and provider allocation. Enforce capacity, label, sequence and lease, recover a lost final reading once and reject a second spend. | Stage 1 repeats controlled journal races, metering and scheduler tests with the transit crate. |
| [Inspection orders](../features/services/orders.feature) | Keep the runner role, grant cutoff, bounded delegate, request reference, result signature and pickup deadline. Matching retries recover acceptance. Changed terms conflict. | Stage 1 repeats orders against the file inspection crate. |
| [List and Screening successors](../applications/guest-kit/desktop/src/player.rs) · player · default, `--component`, `--signed` | Selection, redraw, play, availability, pause, tick, resume, stop, refresh, switch and quit. Hold no approval across refresh or lost worker. Check tampered declaration, signature, payload and oversized frames. | Stages 2, 3, 6 and 8 carry [native steps](../features/applications/local_applications.feature) and their [worker replay](../experiments/local-applications/media/desktop.py), [signature](../tests/application-runtime/player.py) and [worker failures](../applications/tn-app/tests/failure.py) to installed releases. |
| Player with `--file` or `--source` | Host selection, device checks, pause, resume, seek, stop, window close and completion. Preserve verified cached membership, signed cuts, limits, receipts and checkpoints. Refusal reads no film. | Stage 6 compares [local and cached playback](../experiments/local-applications/offline.py), [decoder failures](../experiments/local-applications/media/test.py), [archive](../features/applications/media.feature), [index](../features/applications/indexed_media.feature) and [paid delivery](../features/applications/paid_media.feature) against common sessions. |
| [Portable sandbox](../docs/architecture/host-interface.md) · `--desktop --packages`, Sidebar and Shortcuts | Home sees selected shortcuts. Navigation, overview, focus, Back, host settings, Home replacement and exit survive a failed package. Reject stale activations, escaped terminal control input and a stalled worker. | Stages 2–4 and 8 pair [native recovery](../features/applications/desktop.feature) with the [restricted terminal](../experiments/local-applications/desktop_check.py). Shortcuts omits overview, so its refusal test denies listing inside Resources. |
| Resources, Caller, Notes and Quill · `--library`, `--profile`, `--lose-reply` | List once, pick, create, edit, read, change, save against revision, return and cancel. Separate the private draft, accepted text, live reference and remembered handler. Reject changed handlers, stale edits and late returns. Reconcile uncertain saves. | Stages 1, 3–5 compare [two hosts](../experiments/local-applications/compat/compare.py), [context choices](../experiments/local-applications/preferences_check.py), [personas](../features/applications/personas.feature) and [four combinations](../experiments/local-applications/roundtrip.py). Process loss currently loses the simulated library. |
| Sessions · `--film`, `--test-provider` | Approve presentation and job separately. Navigation preserves playback. Instance loss stops it. Provider state survives page closure, may expire, and appears unknown while disconnected. | Stages 4 and 6 repeat [virtual output and simulated job checks](../experiments/local-applications/activity_check.py), including refused operations. |
| Publisher · `--services`, `--scripted-trial` | Pick text, recording and photo. Deny cross-persona disclosure. Refuse signing, then accept a fresh preview. Reconcile a dropped edition reply. Separate placement, release, reading, suspension and private access. | Stage 7 replaced the fixed edition with the [two-installation exercise](../experiments/local-applications/combined.py) and [reader recovery](../experiments/local-applications/publications.py). Release and reading work through the installed desktop and independently through tn. |
| [Files and Viewer](../applications/guest-kit/desktop/src/files.rs) · workspace · `--files`, `--viewer` | Setup, persona, key and supplier selection, file and tree snapshots, exclusions, private drafts, library, save, replace, retry, details, search, history, refresh, reindex and play. Keep sealed data separate from accepted metadata. Preserve competing edits. | Stage 5 pairs [holder checks](../features/applications/personal_files.feature) with [real guests](../experiments/local-applications/files_trial.py) including missing authority, unsupported media, interrupted writes and a second installation. |
| Files · shares, received, local, `--guest`, `--offline` | New, retain, share, edit, link, open, download, save, remove and stop. Separate ordered publications, grants, keys, exact and following links, transferable redemption, rotation, expiry, withdrawals and retained downloads. | Stage 5 repeats the [Files exercise](../experiments/local-applications/files.py) and [transfer checks](../features/applications/file_sharing.feature). Capture traffic for each holder independently. |
| [Crop and Square](../applications/guest-kit/crop/) · editor · `--photo`, `--package` | Sample, inspect, receive, preview, install, open and develop. Preserve signed streams, installation approval, recipe and derived output. Reject altered packages and stale recipes. Recommendations grant no execution or source access. | Stages 3 and 8 compare [both Crop releases](../experiments/local-applications/photo.py) and [guest-enabled releases, resource actions and reviews](../experiments/local-applications/releases.py). |
| [Panels](../applications/guest-kit/panels/) · estimator · `--package estimate` | Local quantities and signed prices, stock inquiry, separate reservation, purchase and cancellation. Verify validity and recover an uncertain order from the supplier journal. | Stage 8 repeats [guest-enabled pricing and orders](../experiments/local-applications/estimator.py) against the [simulated supplier](../experiments/local-applications/parts.py). |

## Observations before replacement

At `264299b` the clean acceptance build `26b5611453a90d38` passed 31 scenarios across operator endpoints, transit, orders, desktop, local applications and personas. Run the six feature paths in the first two rows of the [verification table](application-consolidation.md#verification-and-handoff) with the installed IPC launcher.

Both Wasmtime hosts agreed on all ten cases. Editing, denial, cancellation and unsupported features produced zero writes and zero content reads. A retried activation, context switch or lost reply left one accepted write. Returning a reference disclosed no text. Approving the following read changed the read count from zero to one. The headless host runs in process. The terminal host used the restricted worker.

With both Homes and both editors, the simulated service returned item 3 revision 1 after one write. One approved read and two picks completed the preview. With the local IDS, all four editions survived independent reopening after host exit. Edition 4 reconciled a dropped reply. Jo could read each public edition and neither restricted target. The recording here is a short inline fixture. The sealed Files recording and separate share still need the combined exercise.

Files delivered 1,048,576 bytes cold, zero on a warm replay and 1,048,576 to the independent player. Refusal added no traffic. The interrupted submission recovered the same revision 3 evidence, then a stale retry preserved the competitor’s revision 4. Withdrawal denied the following link. Existing authorized downloads reopened offline.

The restricted photo exercise saw four composer denials and writes of a manual recipe, a square recipe and a rendition. Archive delivery reused 33,088 bytes on update. Panels made zero supplier requests for 200 local edits across 100 projects. The separate parts exercise sent nine requests, kept nine receipts, replayed two results and reconciled one uncertain outcome. The simulated supplier charged 56 and left 44.

## Removal inventory

The table above records the original behavior. These replacements were in place at the [stage 8 handoff](application-consolidation.md#verification-and-handoff).

| Retired or moved | Maintained path |
| --- | --- |
| Transit inside `trust-runtime`, then the remaining crate and `trust-runner` | [Transit](../services/transit/), [Service Host](../services/service-host/) and [File Inspection](../services/file-inspection/). The runner role, `file-inspection/1`, [transport](../crates/trust-transport/) and [queued relay](../services/relay/) retain their responsibilities. |
| Experiment worlds `wit/list.wit`, `wit-resources/resources.wit`, `wit-photo/photo.wit`, `wit-estimator/estimate.wit` and their dispatchers | Promoted `wit-host/host.wit` to the [guest kit](../applications/guest-kit/wit-host/host.wit). All maintained guests export the sandbox world in `tn:host-trial@0.7.0`. |
| Experiment crates desktop, guest, files, viewer, screening, estimator, crop, square, sessions and pack | The [standalone kit](../applications/guest-kit/) builds the portable replacements, including Panels and two recording players. The [second host](../experiments/local-applications/compat/) keeps independent bindings. |
| `tn-app/src` modules desk, host, photo, render, script, worker and desktop/service, including the fixed three-reference adapter | [Desktop](../applications/tn-app/src/desktop/) and [Application Runtime](../crates/trust-app-runtime/) use common turns and scoped operations. Shared workflows live in the [SDK](../src/). |
| Experiment worker, media binaries, embedded lists of bare components and the files and trials build features | [Linux installation](../applications/tn-app/linux/) with shared policy, separate worker and decoder, [reviewed releases](../applications/tn-app/linux/reviewed.json) and checks at launch. |
| `tn-app` switches `--desktop`, `--files`, `--viewer`, `--photo`, `--package`, `--component`, `--signed`, `--services`, `--scripted-trial`, `--source` and `--file` | [Selected Home and release commands](../docs/applications/tn-app.md), explicit demo, approved film and service inputs. The separate agent retains scoped desktop and file permissions. |
| `build-files.sh`, `build-player.sh`, `rebuild-photo.sh`, `rebuild-resources.sh`, `rebuild.sh`, `desktop_services.py`, `measure.py`, `signed.py` and `verify.py` in the application experiment | [Guest rebuild](../experiments/local-applications/rebuild-desktop.sh), [combined story](../experiments/local-applications/combined.py), [desktop measurements](../experiments/local-applications/measure_desktop.py) and [installed tests](../tests/application-runtime/). |

The participant CLI, node, operator and Kerux commands and the [browser prototype](../site/desktop/index.html) remain independent of the desktop.

## Repeat the comparisons

From the repository root, cache the [guest and worker dependencies](../experiments/local-applications/README.md#rebuild-the-guest) and [media dependencies](../experiments/local-applications/media/README.md). Build once, then select the relevant checks.

```sh
python3 -B tests/sandbox/build_spec.py --apps
/home/dragon/.local/bin/tn-ipc-test spec --jobs 4 \
  features/applications/kerux_operators.feature features/network/transit.feature \
  features/services/orders.feature features/applications/desktop.feature \
  features/applications/local_applications.feature features/applications/personas.feature
/home/dragon/.local/bin/tn-ipc-test apps matrix files images distribution economics orders-full
/home/dragon/.local/bin/tn-ipc-test spec features/services/voluntary_support.feature
```

The [guest tutorial](../docs/applications/portable-guest.md) runs the two-host comparison. Use the [desktop checks](../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures) for the Linux terminal, [round trips](../docs/applications/tn-app.md#return-an-invitation-to-publisher) for refusal and interruption and [activity checks](../docs/applications/tn-app.md#check-what-keeps-running) for playback and job ownership. The [sandbox and offline screening baseline](application-consolidation.md#verification-and-handoff) records the decoder and cached seek measurements separately.
