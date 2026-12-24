# 0094. Watch an opaque topic at one Directory

Accepted on 2026-12-24. Extends [Directory records](0033-record-directory.md), [public read admission](0048-public-query-admission.md), [command retries](0074-command-idempotency.md) and [network grants](0089-network-grants.md).

## Problem

Lee misses a week of workshop activity. A publisher may have announced a change and then gone quiet. Ordinary Directory lookup exposes every live offer to any admitted caller with the key. A private workshop needs to choose who can announce, who can observe and how to tell whether a notification was missed.

## Decision

Add a separate topic namespace to [directory/1](../../crates/trust-protocol/src/directory/topic.rs). Pin the network credential, owner GUID and a random opaque name. The owner signs separate announcement and observation choices for each subject at one provider. Each decision replaces both choices at the next revision. Neither ownership nor knowledge of the topic grants access to its contents. Use fresh circuit admission for every command, lookup and subscription poll. Keep these entries outside ordinary record lookup, mirror reads, trackers and peering.

Order access changes and publisher-signed [records](0033-record-directory.md) in a single [local stream](../../services/record-directory/src/topic.rs) per topic. Give each publisher one slot. Enforce the existing lifetime and 64-slot limit. A live record contains a binding to the expected channel and an opaque source marker. A withdrawal ends this advertisement. It says nothing about the state of any particular work. Authorize a shared observing IDS as its own caller.

Use a request-bound Directory signature on every page. Page through live records under one change marker, then poll for changes after that marker. Retain at most 64 changes in the watch index and return at most 16 records per call. Bind cursors to the observer credential, current access decision and stream history. Report an explicit gap if a continuation crosses a change, an unread notice expired or the watch has fallen behind. The caller needs another authorized lookup and the saved source list to repair coverage. Drop the [local watch](../../crates/trust-client/src/directory/topic.rs) to cancel. No subscriber list or background worker runs at the provider.

Retry an exact current access decision or announcement without another change. A superseded revision is stale. Keep the highest access revision per actor and apply the ordinary record replay window for publisher slots. The Directory checks rights at its stream snapshot. A reply already checked can finish. A successful watch only proves what the provider observed. The caller verifies the publisher and channel independently, retrieves from each source under its own terms and saves progress after verification.

## Rationale and consequences

Polling fits existing subscription circuits. It costs one fresh admission even when nothing happened. The operator learns identities, topic, timing and marker changes. The channel address stays out of the protocol. A reader who knows the topic may remember earlier announcements. New topics require separate permissions and publications. The [workshop example](../../features/services/record_directory.feature) exercises cancellation, recovery and independent permissions.

A replacement provider starts with no discovery evidence. Renew known announcements and mark coverage incomplete wherever a silent source could have disappeared. Neither a live lookup nor a notification supplies permission to read, decrypt, retain or advertise a work.

In the [65-writer trial](../experiments/topic-watch.md), one writer fell outside the slot limit. Aggregation by 12 providers fit, at the cost of relying on each provider to report changes for several writers. The separate three-reader comparison measures the Directory calls saved by an authorized shared watch.
