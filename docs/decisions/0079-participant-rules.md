# 0079. Keep participant permissions with the authority that enforces them

Accepted on 2026-12-22 for the Linux text adapter, selected desktop operations and signing requests. Extends [agent custody](0013-participant-signing-agent.md), [local observations](0077-local-activity.md) and [runtime tasks](0078-runtime-tasks.md). The wider [permissions proposal](0072-application-permissions.md) remains open.

[ADR 0086](0086-application-releases.md) extends saved rules to verified successors in the same participant installation. Session choices and handler defaults remain release-specific.

[ADR 0101](0101-notes-access.md) adds explicit read and write rules for the notes collection.

## Problem

Mira wants Notes to read one letter without asking every time. Quill uses the same desktop executable. Only the desktop knows which editor holds a reference. The agent can check the program and the credential. The IDS knows which service operation and item it was asked to serve. Revoking any one decision has different consequences while a reply is in flight.

## Decision

The [host](../../runtime/tn-app/src/desktop/rules.rs) can answer a routine read or revision question for the session or from private storage. Match the pinned network, subject, signed release, service profile, operation, item and provider credential. A rule follows the item across revisions. The live request must still name a verified revision. Use wider matches only to block. Keep handler defaults, permission rules and [activity](../protocols/activity.md) independent.

Resolve competing decisions in order of block, ask and allow. If a saved allow expires, ask again. A saved decision cannot supply missing authority. Carry the original local decision through dispatch. Recheck its session generation, stored revision, deadline and destination at the relevant boundaries. A concurrent policy change can stop a delivery even after the IDS served a record. It cannot retract earlier disclosure. Permit independent inspection of uncertain writes at the original provider.

The [agent](../../runtime/tn-agent/src/policy/controls.rs) first checks its existing allowlist. An operation with configured controls also requires a matching live control. Keep the highest priority matching decision. Session answers belong to the authenticated program, credential and typed scope. Neither a remembered persona nor a host decision can skip mandatory signature confirmation. The agent cannot distinguish guests of the same executable.

Record which local decision permitted or prevented a request. Keep signing, service acceptance and delivery as separate observations. An offline match against partial evidence cannot authorize a request.

## Consequences

An application block covers the release and adapter shown in the [trusted menu](../applications/tn-app.md#make-a-local-permission-rule). The picker, a second release and an independent CLI can have their own authority. A host must account for helpers, discovery and preflight traffic before offering a general network block.

The [two-editor trial](../../tests/application-runtime/notes.py) distinguishes local blocking from unbinding the desktop. The [monthly comparison](../../tests/application-runtime/monthly_review.py) checks prompts, dispatched operations, verified edits and agent confirmations separately. A [reader grant](0025-item-readers.md) still needs its own withdrawal. Earlier files can survive both decisions.
