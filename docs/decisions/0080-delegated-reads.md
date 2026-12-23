# 0080. Keep a delegated read tied to its live parents

Accepted on 2026-12-22 for local SDK read jobs. Extends [restricted openings](0075-profile-capabilities.md) and [runtime tasks](0078-runtime-tasks.md). [Item grants](0025-item-readers.md) and [service withdrawal](0007-service-revocation.md) remain independent.

## Problem

Mira lets Jo read Friday. Jo queues a viewer job with a helper that also holds Mira's owner connection. If the helper uses the first available signer, the IDS will keep serving the job even after Mira withdraws Jo's last grant. A queued request can also outlive the application that asked for it.

## Decision

The trusted host binds the [read plan](../../crates/trust-client/src/launch/delegation.rs) to the initiating release and instance, one recipient, the caller credential, pinned network and IDS, selected items in one collection, one output and an inclusive deadline. Review these fields before launch. A recipient can pass the job once only when the parent names the next instance. Passing consumes the job. The successor may drop items or shorten the deadline. Keep approval and checks for each live declaration and local policy in the host.

Keep a separate control in each parent session. Dropping any control ends that branch, including queued work. Check the chain across the two restricted openings, including after waiting for a signature. Resolve only the selected collection at the IRS. Require the assignment to match the IDS pin. Permit one read on the restricted item circuit. Check both the instance and opaque reference, then check again before delivery. Start a fresh approved job for a retry or work that should survive the parent. Attribute these decisions to the initiating [local action](0077-local-activity.md).

## Rationale and consequences

The [native host](../../tests/architecture/consumer/src/read_task.rs) can give a task one reply channel without sharing its signing handle. Trusted host code supplies the current caller from its own binding. The SDK cannot isolate hostile native code in the same process. A local stop can withhold a late reply. It cannot undo an introduction or a read already sent.

An [IDS reader grant](../applications/tn.md#preview-and-withdraw-an-item-grant) operates across hosts. Its recipient can use an independent client. The provider checks each operation against live authority and can honor [a second grant](../../tests/acceptance/tn/notes/delegation.rs). A verified withdrawal receipt covers the named grant at that provider alone. Only the host knows which guest requested delivery. Neither the receipt nor the host can establish what Jo did with an earlier copy.
