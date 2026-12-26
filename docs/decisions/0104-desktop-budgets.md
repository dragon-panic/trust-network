# 0104. Admit and pace workers inside one desktop

Accepted on 2026-12-25. Extends [host authority](0030-local-application-authority.md), [portable turns](0058-portable-host-interface.md) and [confinement](0060-application-sandbox.md).

[ADR 0105](0105-manager-views.md) defines the private management views and their navigation boundary.

[ADR 0109](0109-application-limits.md) scopes individual worker, CPU and background playback limits to one selected release.

## Problem

A participant can open another page while a recording plays and a draft sits behind it. Ten pages of the same program could take ten shares. At the other extreme, treating the worker's entire 256 MiB address space as occupied RAM would make even two small forms look expensive. The [restricted trace](../experiments/graphical-applications.md#the-restricted-worker) measured about 18 MiB resident for the valley. It also lost the worker after ten CPU seconds.

## Decision

The [trusted desktop](../../runtime/tn-app/src/desktop/capacity.rs) serializes admission before opening a draft. Give each desktop process its own budget. Decline machine-wide or cross-process commitments. Keep host controls, accounting and recovery outside guest dispatch. Bound the number of live worker envelopes, including Home and suspended pages. Return an envelope after the worker is gone. Keep dependent playback under the existing single-player limit and charge it to its initiating instance.

Use [local allocation](../../crates/trust-app-runtime/src/resources/) by release within the participant context. A window consumes another process envelope but buys no additional CPU share. Pace new work using scheduled time observed at call boundaries. Account for compilation and replacement. Preserve service replies, cancellation, fuel and independent deadlines. Report estimates and gaps. Refuse hard CPU, physical memory, storage, transfer or real-time promises the host cannot enforce.

Keep the signed interface unchanged. An ordinary release with no resource declaration can use one bounded turn at a time. Required features still need admission. No guest can require a resident world or a new buffer operation. A future mandatory mode would need signed requirements and independent implementation before disclosure. Live demand, scheduling, preferences and measurements stay local. Pressure, focus and renewal never activate an effect or change [participant rules](0079-participant-rules.md). Keep [drafts, pins and pending writes](0034-sandbox-storage.md) outside disposable caches.

## Rationale and consequences

The per-turn design recovers a small world and editor state under the installed policy. A host can drop its own disposable data and verify reuse. A guest's promise to shrink its heap cannot establish that a page came back. Keep paging, resident execution and graphics in optional trials. Keep the separate worker, decoder and CLI policies intact.

A bounded turn can overshoot a scheduling interval. Other processes compete independently. Shrinking the pool may stop new admissions while existing work remains open. The participant can inspect and close a page from the trusted menu. The [desktop checks](../../tests/application-runtime/resources.py) exercise refusal, recovery and independent budgets.
