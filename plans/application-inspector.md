# Application Inspector

**Implemented and verified on 25 December 2026** · [Current managers](../docs/applications/managers.md) · [Current session review](../docs/applications/tn-app.md#inspect-this-session)

Dragon presses Save in Notes. Why did the editor read a letter? Which identity did the service see? Did the new revision stick? Let Dragon open **Inspect** beside the editor, watch the requests and follow any one of them back to the permission that allowed it.

Integrate Application Manager, Observer, Permissions and Inspect Trust into one host-rendered inspector. Keep a global **All activity** shortcut for the morning when the first question is simply “Which app did that?” The [desktop design](../docs/design/trust-network-desktop.md) and [one activity history](../docs/design/trust-network-permissions.md#one-activity-history-across-programs) describe the participant's side. Follow the [service profiles](../docs/protocols/service-profiles.md) for what each exchange means.

## Implementation and evidence

The desktop links the [manager controls](../runtime/tn-app/src/desktop/managers.rs) to a [shared inspector](../runtime/tn-app/src/desktop/inspector.rs) with seven tabs. The [participant walkthrough](../docs/applications/managers.md#inspect-a-save) and [decision](../docs/decisions/0107-application-inspector.md) describe what works. The [manager test](../tests/application-runtime/managers.py) and [GTK exercise](../tests/application-runtime/graphical.py) followed a real revision through its frame measurements, circuit identity, recorded decision, profile and independent read. Terminal inspection returned to a live invoked editor. GTK exercised 500 sortable rows and a width of 375 pixels.

The [display thread](../runtime/tn-app/src/desktop/inspector/progress.rs) projects slow Notes reads, lists and saves, channel and publication requests and parts orders while they are pending. The manager check held the operator and selected a pending request, rejected a replay and checked recovery. The GTK test kept the viewport during 20 inserts. The [one-message preview](../crates/trust-client/src/activity/note_capture.rs) is limited to an explicitly selected Notes page and one IDS Submit. The [breakpoint controls](../docs/applications/managers.md#pause-before-an-action) operate on proposals. The [handoff check](../tests/acceptance/local_applications/handoff.rs) counted worker processes and text deliveries. The [order check](../tests/application-runtime/orders.py) verified no extra signatures or outgoing orders after refusal and repricing.

The [full-session exercise](../docs/experiments/local-applications.md#inspector-with-a-full-session) measured 1,024 edits per mode. Both the window and the terminal inspected a blocked save. The [channel exercise](../tests/application-runtime/channels.py) counted two delivered texts after refresh. The desktop's private channel follow remains manual. The [channel SDK exercise](../tests/acceptance/channels/setup.rs) verified start, one signed hint, measured frames and stop without exposing the discovery topic. The [restart test](../tests/application-runtime/inspector.py) killed the preview session after acceptance, checked the logs and recovered the write in a fresh process.

The [Observer shortcut](../runtime/tn-app/src/desktop/sidebar.rs) opens the shared Network view on both displays. Permissions summaries bind observations to the event IDs in the displayed snapshot. Profiles separate definitions, pins, verified offerings and sends. The host retains checked assignment, delegation and order evidence with the associated attempt. [Storage and Performance](../runtime/tn-app/src/desktop/inspector/accounting.rs) show logical usage, foreground frame timings and service waits.

The [Publisher round trip](../tests/application-runtime/roundtrip.py) checks the two directions of the same task. The caller hands metadata to Notes. The editor returns a reference to Publisher. The [late block check](../tests/application-runtime/notes.py) lets an editor receive a reference and verifies that revoking a rule before delivery keeps the text from reaching it. The preview check independently kills a worker after capture and verifies that the displayed copy disappears.

The [coverage inventory](../docs/applications/tn-app.md#inspect-this-session) and [breakpoint table](../docs/applications/managers.md#pause-before-an-action) identify the limits. The Files adapter keeps its own question channel. Inspect transfers after it returns. A terminal cannot reliably retire previously printed contents, so only the private GTK window offers message contents. The [Reader](../tests/application-runtime/reader_services.py) and [Viewer](../tests/application-runtime/files.py) checks compare displayed transfer totals with independently counted supplier bytes.

## Start with a real save

Use [the Notes adapter](../runtime/tn-app/src/desktop/work.rs) on an attached desktop. Edit an existing note. Expand **Save** in Network. The host checks the previous revision before it signs and submits a replacement. Follow the selected submission across these views.

| View | What the participant should find |
| --- | --- |
| Network | The initiating page and release, host lookup, prior read, signature request and each submission attempt in order. Local calls are marked separately from provider traffic. |
| Network → Message details | Notes supplies `text/plain`. The host builds `personal/note/1` inside `ids/record/2`. Inspect the request, reply and verified `ids/accepted/1` evidence when present. |
| Permissions | The host checked `ReviseText`. Which decision applied then? Would the next edit prompt? The restricted circuit allows Read and Submit on the selected item. |
| Services | The actual provider, its verified assignment, `ids/2`, the Submit command, resource scope and applicable identity. Follow the provider to other callers in this context. |

Run it again with a blocked edit, a refused signature and a lost reply. The first stops before lookup. The second can leave a provider contact. The third leaves the result unknown. Compare the attempted sends with the provider's history after recovery. Two attempts can produce one accepted revision.

## Delivery sequence

Each stage should leave a working desktop. Keep the [host's private management boundary](../docs/decisions/0105-manager-views.md). A manager may ask to open a view and receive an acknowledgement or refusal. All selections, observations and controls stay with the participant in the host. Opening, filtering and refreshing the inspector must work offline without probing, signing or spending.

### 1. Bring Observer into Application Manager

- [x] Build reusable presentation components as needed. Start with tabs, a resizable split panel, a sortable table with labelled columns, expandable rows, filter controls and a detail panel. Use the same table for Network and Permissions. Give messages and schemas an expandable tree. Provide text values for each bar in the timing waterfall.
- [x] On a wide display keep the application usable beside the inspector. At narrow widths switch between list and details with Back restoring the exact row. Support keyboard navigation, visible focus, accessible names and selected, sorted and expanded states. Preserve focus and selection by event identity during sorting, resizing and live updates. If a selected event expires, say so. Never move its controls onto the next row.
- [x] Follow [typed views](../docs/decisions/0082-application-views.md) and [presentation bindings](../docs/decisions/0084-presentation-bindings.md). Keep reusable widgets independent of inspector data and authority. Where a component extends portable application views, update bindings, validation, renderers, documentation and [A2UI compatibility](../docs/decisions/0102-a2ui-compatibility.md) together. Keep private inspector data out of guest surfaces and interchange.

- [x] Start with the existing [session review](../runtime/tn-app/src/desktop/observe.rs), [permission navigation](../runtime/tn-app/src/desktop/review.rs) and [service totals](../runtime/tn-app/src/desktop/management/infrastructure.rs). Use one selection and detail view. Keep totals as a way into the contributing actions.
- [x] Open Inspect from a running page, Application Manager and the trusted host menu. Open the same inspector from Network Manager for a provider, Permissions for privileged activity, and resource and identity details for their respective scopes. Preserve the selected event, filters and scroll position across tabs and Back. Keep provider configuration in Network Manager.
- [x] Replace Observer's separate screen with All activity. Keep existing Observer shortcuts and saved layouts working. Preserve local rules, Active now, Last text request, Inspect Trust and the [disposable desktop's automatic approvals](../docs/decisions/0106-disposable-desktop.md). Keep the separate Observe snapshot guest confined.
- [x] Inspect an invoked editor at the worker limit with Home unavailable. Escape returns to the same editor and draft. Switching persona or network discards selections, observations and pending controls.

### 2. Follow live messages and decisions

- [x] Group [observations](../crates/trust-client/src/activity.rs) by action, parent and attempt. Keep the actual caller on each step, including host work and calls between applications. Distinguish page instances of one release. Preserve unassigned events and show gaps, dropped entries, disabled recording and incomplete coverage.
- [x] Add a live Network table with direction, operation, service, request and reply sizes, elapsed time, status and a timing waterfall. Include subscriptions, individual deliveries, transfers, retries and cache hits. Filter by caller, provider, operation, schema, identity, item and result. Support follow, pause scrolling and clear with explicit scope.
- [x] Measure encoded frame bytes and monotonic intervals at [exchange](../crates/trust-transport/src/lib.rs) and verification boundaries. Separate local wait, transferred frame sizes, verified block bytes and confirmed charges. Label unavailable measurements. Keep richer session details bounded and out of signed messages, synced activity and ordinary exports.
- [x] Let a delayed save appear in flight before it finishes. Move blocking work off the display path where needed. In GTK and text mode test cancellation, a stale reply, large tables, long identifiers, width changes and inspecting one request while more arrive.
- [x] In Permissions show **Could**, **May**, **Has** and **Active**. Include denials, automatic approvals and purely local disclosures such as handing cached text to an editor. Link decisions to calls in both directions. Let the participant inspect and change the applicable local rule through [trusted controls](../docs/decisions/0079-participant-rules.md). Keep the original decision visible after a rule changes.

### 3. Inspect the agreement and the message

- [x] Browse the [profile catalog](../crates/trust-protocol/src/profiles.rs), operations, inputs, outputs, events, resource limits and known field definitions. Distinguish a local definition, a saved pin, a verified offering and an observed message. Show unknown types and opaque contents honestly.
- [x] Show the release, selected persona, acting credential or delegate, signer, recipient and evidence for each where known. Explain which fields the guest, host and service supplied. Keep agent audit decisions separate from a signature the client verified. Follow [local observation rules](../docs/decisions/0077-local-activity.md).
- [x] Default to metadata. Offer explicit, temporary capture for a selected caller and operation with a visible indicator, byte and time limits, stop and clear. Provide expandable fields and a raw view of permitted data. Exclude keys, reusable authority and unapproved contents. Purge on expiry and context exit. Test a distinctive private value against guest replies, logs, exports, crash recovery and later sessions.

### 4. Pause before a privileged operation

- [x] Add session breakpoints for a new service contact, identity disclosure, signature request, selected schema, handoff to another app and spending commitment. Match at the earliest boundary that knows the facts. Show what has already left and what can still be prevented.
- [x] Offer inspect, continue once and refuse. Continuing runs every normal check again where required, including current policy, caller, recipient, terms and expiry. Invalidate stale answers. Exercise each trigger with an independent count of effects before and after the decision. A refused handoff must keep the value from the recipient. A changed price must invalidate the old answer.

### 5. Complete the inspector across applications

- [x] Add Overview for publisher, release, instances, identity and context. Add Storage for private usage, drafts, cache and remote collections, Performance for CPU, memory, scheduling, rendering and service waits, and Console for bounded, attributed diagnostics and validation failures. Reuse [desktop accounting](../docs/decisions/0104-desktop-budgets.md) and protect private values in every tab.
- [x] Inventory privileged operations across the desktop adapters. Trace Reader refresh across suppliers, Files through cache and transfer, a channel subscription and delivery, Publisher invoking Notes, and a metered operation. Include background activity and distinguish a spending ceiling, quoted price, reservation and verified charge. Document remaining blind spots by source.
- [x] Exercise long sessions with capture off, metadata only and scoped content enabled. Report retained memory, dropped observations, display responsiveness and overhead. Losing optional observations must leave the operation, mandatory audit and pending write recovery intact.

## Verification and handoff

The final application build was `4606558fe0f9e28d` and the acceptance build was `5a1dba58cd9723af`. The focused runs passed 96 desktop, 26 client and 14 transport tests. The [inspector scenarios](../features/applications/application_inspector.feature), local applications and channel features passed all 15 scenarios. The development tier, architecture, independent builds, application reproduction and compatibility checks passed. No network protocol or guest interface changed.

The launcher checks included `apps managers inspector desktop desktop-launch graphical activity notes roundtrip`, `apps channels files publications presentation orders-full` and `apps distribution compat`. The standalone performance run measured a median of 7.09 ms per edit with 512 retained events and metadata visible. The [experiment](../docs/experiments/local-applications.md#inspector-with-a-full-session) records memory, timing boundaries, expiry and recovery.

Start with focused offline Rust tests and extend the [manager](../tests/application-runtime/managers.py), [activity](../tests/application-runtime/activity_check.py) and [Notes](../tests/application-runtime/notes.py) checks. Add runnable [application scenarios](../features/applications/) for the save and for stopping a disclosure. Check both the visible rows and independent evidence from the caller, recipient or provider.

Follow [check selection](../CONTRIBUTING.md#choose-checks). Rebuild with `python3 -B tests/sandbox/build_spec.py --apps` after compiled or reviewed inputs change. Use the installed IPC launcher for `apps managers`, `apps activity`, `apps notes`, `apps desktop`, `apps desktop-launch`, `apps graphical`, affected adapter checks, acceptance and architecture. Verify independent builds and reproduce changed packages. Use the [network lab](../tests/netlab/README.md) for affected network workloads.

Record lasting decisions in [ADRs](../CONTRIBUTING.md#record-architecture-decisions) as they are made. Update the host contract, participant guides, examples and measured results with each shipped behavior. Finish when the seven tabs and global entry point work together, the scenarios pass, and a participant can trace a real operation from trigger through authority, disclosure, outcome and cost without granting a manager access to the history.
