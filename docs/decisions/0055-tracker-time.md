# 0055. Supply protocol time to the Archive publisher

Accepted on 2026-12-20.

A supplier can receive a signed overload notice, lose a reply, restart and discover that its primary still carries a valid older listing. Reproducing these events with several processes leaves the ordering of renewals to the scheduler. Changing a machine clock would affect other participants and could change when real permissions expire.

## Decisions

- Share the [node's Archive implementation](../../tools/tn-node/src/lib.rs) between its executable and the acceptance harness. The latter takes a development dependency on the node. The participant SDK gains no provider dependencies or test controls.
- Drive one [publication cycle](../../tools/tn-node/src/listings.rs) with an explicit [source of time and tracker calls](../../tools/tn-node/src/breaker.rs). Read protocol seconds when making a decision, signing a record and handling a reply. A slow call can cross a deadline. Keep the [transport deadlines](../../crates/trust-transport/src/lib.rs) on the monotonic clock.
- The [service loop](../../tools/tn-node/src/standalone.rs) uses the system clock and authenticated clients. The [acceptance harness](../../tests/acceptance/archive_trackers/clock.rs) supplies a scheduler and an in-process transport during a test. There is no operator setting, environment variable or wire field for overriding a node's clock.
- In the harness, run every due cycle in order. Model tracker clock offsets separately from the supplier's time. Use real signed notices, stock, journals, directory checks and the [overload rules](0042-archive-trackers.md).

## Consequences

The [development scenarios](../../features/services/tracker_time.feature) can control which key renews first, the second at which an acknowledgment disappears and the exact boundary of a lease. They exercise publication decisions and storage. The [process scenarios](../../features/services/archive_trackers.feature) and [Merkle trials](../../features/services/merkle_trackers.feature) still check independent readers, scheduling, IPC and actual periods of silence. Keep both sets in the complete acceptance run.

The test program includes the node's publication logic. It runs under the same [offline launcher](0054-offline-acceptance-programs.md) as the other scenarios. No additional executable or host privilege is required.
