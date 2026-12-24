# Sixty-five writers and sixty-four Directory slots

On 24 December 2026 the [topic trial](../../services/record-directory/src/topic/tests.rs) ran two rounds of announcements for the same 65 simulated writers. With a separate signature from each writer, the last writer received a refusal. A reader who relied on that Directory alone missed the change. With one signature from each of 12 providers, every writer's change contributed to a visible marker.

| Directory work | Per writer | Per provider |
| --- | ---: | ---: |
| Initial announcements, requests | 65 | 12 |
| Slot refusals | 1 | 0 |
| Initial announcements, bytes | 97,453 | 18,614 |
| Cold lookup, pages | 4 | 1 |
| Cold lookup, bytes | 70,528 | 14,028 |
| Renewals with new markers | 64 | 12 |
| Renewal bytes | 96,263 | 18,594 |
| Watch polls to collect renewals | 4 | 1 |
| Watch bytes | 70,640 | 14,170 |
| One further idle poll, bytes | 1,438 | 1,437 |
| Writer changes absent from renewed markers | 1 | 0 |

The service used a fresh local journal, synthetic time and disposable signing keys. The 12 providers split the 65 writers round-robin. Each marker committed to the provider's list of writer IDs and their shared synthetic revision. The reader knew the assignment and verified each marker against that list. Providers renewed accepted announcements ten seconds before expiry. A watch that started at the cold lookup's cutoff saw each renewal once.

When every source has news, polling the watch takes about as many bytes as repeating the lookup. When nothing changes, the Directory can answer with an empty signed page. Each provider marker saves Directory traffic at the price of another question for the provider. Which writers have news? The reader must retrieve and verify the actual contributions separately. A missing provider can hide several writers.

Bytes count compact JSON requests and success or error responses at the Directory handler. They exclude access setup, framing, encryption, circuit admission, IRS resolution and content delivery. The test exercises a single Directory with 65 writer credentials or 12 provider credentials in one process. No participant devices or remote links were timed. The [process scenario](../../features/services/record_directory.feature) separately tests cancellation, withdrawal and a change of Directory.

## Three readers and one active source

In a second trial, three simulated readers and a simulated IDS had each completed a lookup of 17 publishers. One publisher then issued revisions 2 and 3 before anyone checked again. The other 16 stayed quiet.

| One refresh | Directory calls | Bytes | Active source revisions returned |
| --- | ---: | ---: | --- |
| Three periodic lookups | 6 | 60,234 | 3 |
| Three personal watches | 3 | 10,431 | 2 and 3 |
| One shared IDS watch | 1 | 3,476 | 2 and 3 |

A periodic lookup found the latest position. The reader needs the source's own history to see what happened in between. The IDS needed independent observation permission and its own cursor. Trying a reader's cursor produced a gap. Withdrawing permission from the IDS blocked its next poll and left the reader's watch working.

The shared figure covers the IDS credential's call to the Directory. The trial does not relay notices to the readers. A deployment would need to authorize that delivery and account for its cost and the additional operator that can see the activity.

## Repeat the comparison

Run from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux).

```sh
cargo test --locked --offline -p trust-record-directory --lib topic::tests::compare_ -- --nocapture
```

Expect two tests and three rows. The 64-slot quota and the 64-change [watch window](../services/record-directory.md#watch-a-private-topic) limit different things. One publisher can consume the whole change window by renewing its single record. A reader that misses the window must refresh and check saved sources separately.
