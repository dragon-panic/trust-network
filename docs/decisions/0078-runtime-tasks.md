# 0078. Bind text requests and signing tasks to a live caller

Accepted on 2026-12-22 for the text adapter and selected IDS tasks. Extends [local application authority](0030-local-application-authority.md), [portable releases](0058-portable-host-interface.md), [restricted openings](0075-profile-capabilities.md) and the [confined CLI](0076-confined-cli-read.md). The wider [permissions proposal](0072-application-permissions.md) remains open.

[ADR 0080](0080-delegated-reads.md) binds queued reads to the parent sessions that approved them.

[ADR 0090](0090-network-personas.md) requires a task to match its parent's network pin.

[ADR 0101](0101-notes-access.md) allows remembered desktop decisions for notes while retaining individual signing tasks.

## Problem

Two editors can use the same executable and persona. The IDS sees the same owner for both. Even if a viewer cannot submit records on its read circuit, it might ask the host for a new circuit through another operation. A checked text edit also depends on which fields the host constructs. Passing a sealed replacement through the same interface would silently change the decision the participant made.

## Decision

Use two [local profiles](../protocols/permission-inventory.md). Keep both out of network introductions. A signed release names its required and optional text operations separately from features and offered actions. Reject unknown operations and mismatched scopes at inspection. Before prompting, check the validated request and the live instance's reference. Before disclosure, bind approval to the release, context, item and revision. The host owns the view, input routing, local policy, proposal journal and agent connection. A missing optional binding gives an unavailable result. An undeclared operation is refused even when the host supports it.

The [text adapter](../../runtime/tn-app/src/desktop/permissions.rs) expands the signed operation into local and downstream requests. Include this expansion in release inspection. A changed recipient, additional service operation or newly guest-controlled field calls for another review. The host constructs the inline record and limits a revision to reading and submitting one item. Listing, creating, reading and returning a reference are separate decisions. Reconciliation inspects the selected item at the original provider. Keep opaque writes and arbitrary instructions outside this interface.

A [prepared read](../../crates/trust-client/src/launch.rs) binds a fresh opaque reference to one selected item and one result destination. The host authorizes the IRS lookup and a separate opening at the verified assignment. It retains the channel, consumes it once and rechecks delivery. The [CLI](../../runtime/tn/src/confined.rs) drops its task signer before starting its worker. A desktop read or native job can retain its task connection for liveness checks until delivery.

Keep [agent custody](0013-participant-signing-agent.md) and [persona selection](0014-personas.md) independent. The [agent](../../runtime/tn-agent/src/task.rs) accepts one restricted IRS introduction and one restricted IDS introduction in order. Only an edit task may then sign the exact prepared record. Normal peer, operator policy, confirmation and audit checks still apply. A persona task requires a live parent and a separate connection. A manager may request a read for its selected key. Neither a guest nor a task can select named keys. For a [dedicated reader](0018-private-readers.md), replace the optional item selector in [ADR 0025](0025-item-readers.md) with an explicit item read, list, subscription or both collection operations. Keep the wire grants unchanged.

## Consequences

The agent sees the introduction mode, credentials and profile. It cannot inspect the encrypted child limit. When the provider comes from a fresh assignment, the host verifies that assignment and the agent enforces any separate provider pin and executable policy. A broader native parent can still request its own authority. Closing a handle stops later signatures. It cannot retract a delivered value or cancel an already accepted submission.

The [two hosts](../../tests/architecture/compat/README.md) exercise the same signed components. The [task client](../../tests/architecture/consumer/src/read_task.rs) exercises a trusted native job. Arbitrary native job code would need its own isolation. The [private edit comparison](../../features/applications/checked_edits.feature) exercises separate checked and opaque boundaries in a fixture. The desktop text adapter only offers inline edits. The service, agent and host can each check the fields they own. The trials give no reason to inspect all messages in a separate intermediary.
