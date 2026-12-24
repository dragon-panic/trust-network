# When Lee has two paths into Thursday Class

The [workshop scenario](../../features/services/channels.feature) starts with a direct seat. Thursday Class includes Visiting Students and Visiting Students includes Thursday Class. Removing Lee's direct seat denies his next key request until the workshop explicitly opts in to [nested readers](../protocols/channels.md#include-a-local-group-of-readers). With both paths in effect, removing only the direct seat leaves his reading permission intact. He cannot observe or contribute through that path. Removing his last seat leaves two groups pointing at one another and no permission.

The [service tests](../../services/identity/src/group.rs) check a different issuer under the workshop GUID, a missing CheckMember permission, a link removed during traversal and a retry of that superseded link. The [budget test](../../services/identity/src/group/nested/tests.rs) places the only seat in group 17 of a chain. The first 16 visits exhaust the budget. Moving the seat into group 16 makes the same check succeed. An expired visit supplies no seat.

## What an index saves

The following measurements come from the debug test build on 24 December 2026. Run from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux).

```sh
cargo test --locked --offline -p trust-identity --lib compare_nested_reader_costs -- --nocapture
```

| In-memory operation | Bounded traversal | Incremental index |
| --- | ---: | ---: |
| Positive lookup through 16 groups | 4,529 ns | 156 ns |
| One seat update | 297 ns | 466 ns |
| Removal through first negative answer | 3,493 ns | 610 ns |
| Additional working storage | 664 bytes per check | 2,304 bytes retained |

The [comparison](../../services/identity/src/group/nested/tests.rs) simulates 100 local readers seated at the last group of a 16-group chain. The last group points back to the first. Each strategy runs five times. The figures are medians of the mean time per operation in each run. Each run performs 1,000 lookups and then removes and restores each reader once. Each removal must deny the very next lookup. The removal figure includes that check, so it measures how quickly the test observed the withdrawal. It imposes no waiting period.

Both strategies update the same kind of in-memory roster. The traversal uses the service's breadth-first search and verifies each revision on the positive path. The alternative keeps a direct and reachable group mask per reader plus parent masks. It recomputes only the changed reader's row before answering. Storage counts the queue or the index and its allocated entries using Rust type sizes. It excludes the shared rosters, temporary stack variables and allocator overhead.

The comparison isolates the local computation. It excludes IRS lookups, signature verification, disk I/O, process boundaries and circuit admission. The experimental index has a fixed graph and a known set of readers. It has no expiry scheduler or recovery procedure. A stale row could outlive a visit. The [running implementation](../decisions/0098-nested-readers.md) checks current local rosters and deadlines on each dependent operation. The control IDS can see the reader and each group consulted. It needs no foreign authorization calls.
