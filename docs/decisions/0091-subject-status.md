# 0091. Keep local admission status separate from key recognition

Accepted on 2026-12-24. Extends [IRS recognition](0005-collection-resolution.md), [personal operation](0015-personal-network.md) and [subject streams](0049-irs-resource-store.md). Preserves the [public Directory lease](0048-public-query-admission.md).

## Problem

Jo has two roles and a direct item grant. Removing him from a class leaves his other rights intact. The workshop also needs a single way to stop Jo acting anywhere in this network without losing the evidence for Friday’s post.

## Decision

Record a [network-signed status](../../crates/trust-protocol/src/resolution.rs) in the enrolled subject’s [IRS stream](../../services/directory/src/status.rs). Enrollment starts active at revision zero. A local operator may suspend or permanently expel a subject. Only an explicit reinstatement can lift suspension. Expulsion reserves that GUID permanently. Require a new application, independent local approval and fresh rights for a different GUID. Operators must decide whether to accept the applicant. A GUID cannot identify a returning human.

Use the next status revision as the [command identity](0074-command-idempotency.md) under the network credential and subject. Require an actual transition. Retain each receipt indefinitely and return it for an identical retry, even after later decisions. Reject conflicting or skipped revisions. Refusals consume no revision. A receipt proves one decision at one position. The operator reads current state separately.

Check the status of both endpoints with their keys on [local admission](../../services/circuit/src/lib.rs) and [routed admission](../../services/service-host/src/directory_host.rs). Enforce it on new introductions and the next ordinary frame, including direct grants. A check in progress can finish under its original snapshot. Preserve the bounded interval for eligible public Directory queries. Deny key changes, route publication and renewed enrollment while inactive. Retain existing assignments, prior signatures and publicly resolvable keys. Neither federation nor service decisions can reinstate a local subject.

## Rationale and consequences

Each provider still decides its own grants. [Reinstatement](../applications/tn-node.md#suspend-a-local-identity) permits the next admission check to succeed if the credential and connection permission remain valid. A provider then evaluates its current rights. Review outstanding grants before reinstating anyone. The IRS has no global inventory of private provider grants. Suspension cannot erase an earlier download or a key Jo has already received.

The [collision tests](../../tests/integration/identity_resources/collision.rs) exercise independent authorities. The [key recognition scenarios](../../features/network/key_recognition.feature) exercise the admission cutoff.
