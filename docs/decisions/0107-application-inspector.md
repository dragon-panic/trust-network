# 0107. Inspect a local action across host views

Accepted on 2026-12-25. Extends [local observations](0077-local-activity.md), [live bindings](0084-presentation-bindings.md) and [private management views](0105-manager-views.md).

[ADR 0108](0108-system-manager.md) moves the management destinations into the host.

## Problem

Two editors can share a release and identity. A list of service totals cannot tell Mira which editor saved a revision. A reply can arrive before its contents pass verification. Storing all the timing, identity and page information in a portable activity record would disclose details of her desktop to every authorized reader of the record.

## Decision

Keep the [additional measurements](../../crates/trust-client/src/activity/inspect.rs) with the initiating action or attempt in the caller's bounded session. Take the observations and measurements together. Use a monotonic clock for intervals and expire the measurements when the initiating event leaves the buffer. Keep the serialized activity format and network messages unchanged.

Count a sent [frame](../../crates/trust-transport/src/lib.rs) after a complete flush and a received frame after reading the complete packet. Record verification at the caller that checks the reply. Preserve the distinctions between persona, circuit identity, record signer and receipt issuer. Show local profile definitions separately from observed fields.

Record a local task or text delivery after a successful worker turn. Attribute it to the calling page and keep the receiving page and release in the session. A handler receiving a reference has yet to read the resource. Keep the byte count outside the portable report. Record [Directory watches](../../crates/trust-client/src/directory/topic.rs) and [IDS subscriptions](../../crates/trust-client/src/launch/subscription.rs) separately from polls. Opening a local watch, verifying a page of hints and handing notifications to a subscriber are different events. Never include a private discovery topic or resume cursor. Bound delivery details to 16 per action or subscription and retire them with the initiating observation.

Let the [host](../../runtime/tn-app/src/desktop/inspector.rs) bind the inspection scope, selected event and available commands. Filter by the current desktop context before following an action. Resolve every displayed command against its own presentation. A selected event that has expired cannot be replaced by a row at the same position. Keep approvals exclusive and discard the inspection state on context change.

Keep [adapter dispatch](../../runtime/tn-app/src/desktop/inspector/progress.rs) on the host thread. A scoped display thread can read the same session while a provider or agent takes time to answer. Give it the selected view and a private display channel. Its commands change the inspection only. Rejoin before presenting the result. If the display thread cannot start, the ordinary checks, journal and submission still run.

For [service evidence](../../runtime/tn-app/src/desktop/inspector/evidence.rs), distinguish local pins from verified registrations and assignments. Allow a read-only comparison with saved choices inside the host inspector. Keep configuration in Network Manager and saved choices out of application usage totals. Preserve only the relevant identities, revisions, profile names and delegation scope. Store the simulated desk result and amounts after receipt verification. Keep the guest’s private estimate and the signed instruction outside this view.

Collect [logical sizes](../../runtime/tn-app/src/desktop/work/usage.rs) as private storage operations complete. Avoid scanning the disk during a redraw. Track [display times](../../runtime/tn-app/src/desktop/console/rendering.rs) on the foreground page. Retire its samples with the page and exclude the window's reported widget times from worker scheduling.

Allow a [temporary Notes preview](../../crates/trust-client/src/activity/note_capture.rs) only after an explicit request for one page, release, persona and network. Require a new Save, a completed IDS Submit flush and matching owner, circuit actor, collection and schema. Keep only the UTF-8 text in the preview, outside ordinary observations. Retire it on stop, page or context exit, eviction or the 60-second deadline. The window retires the displayed details too. A terminal transcript has no equivalent revocation mechanism.

Bind [breakpoints](../../runtime/tn-app/src/desktop/inspector/pauses.rs) to one release in this desktop context. Hold the proposal before ordinary dispatch, or the reviewed parts terms once the price is known. Only the trusted host can resume the same page generation. Reject changed terms, expired proposals and retired answers. Continue once grants no authority. Preserve local rules, handler choice, independent agent approval and provider checks. The disposable desktop cannot automatically answer a breakpoint.

## Rationale and consequences

The participant can follow a save across applications, permissions and services without giving a manager access to the editor. An offline activity report cannot recover the additional measurements. Clearing a view leaves other reviews available. Helpers that cannot report a frame or a verified identity leave that field unknown.

The [SDK tests](../../crates/trust-client/src/activity/inspect/tests.rs) check expiry, frame measurements and export boundaries. The [manager checks](../../tests/application-runtime/managers.py) follow a real submission, reject a stale selection and read the saved note independently.
