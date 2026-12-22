# What it costs to change a player or move a watchlist

Mira has an entry for Friday. She changes her note to Sunday and edits her calendar. Jo opens the new entry with a separate player. Then Mira moves the list, grants Jo access at the replacement and checks the list again. The signed entry and the referenced edition stay the same.

## Observations

The [ten release runs](../../experiments/identity/collection-costs.json) on 2026-12-12 used five pairs of fresh installations. The Hosts column counts the providers serving the two collections at the start. Each row gives medians over five trials. The private package travels separately from the framed calls.

| Work | Hosts | Lookups | Admissions | Framed B | Package B | Journal B | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Two sources | 1 | 12 | 12 | 92,317 | 0 | 6,570 | 35.505 |
| Two sources | 2 | 12 | 12 | 92,222 | 0 | 6,539 | 33.210 |
| Player | 1 | 4 | 4 | 30,289 | 0 | 1,216 | 11.854 |
| Player | 2 | 4 | 4 | 30,267 | 0 | 1,210 | 11.263 |
| Move | 1 | 10 | 9 | 77,805 | 8,683 | 15,491 | 41.938 |
| Move | 2 | 10 | 9 | 77,768 | 8,638 | 15,454 | 45.112 |

Changing where the calendar lived added no calls. The client resolved each collection separately in both configurations. The two sources had separate cursors. When they share a process, a process outage affects both. These timings include other activity on a single Linux machine. Differences of a few milliseconds tell us little about latency between remote operators.

### What the participants did

| Work | Owner and reader | Network operator | IDS operators |
| --- | --- | --- | --- |
| Two sources | Mira took two schema snapshots, reopened each collection, submitted one signed edit per source, polled each feed and read both revisions. | No administrative change. | Each host admitted requests and retained its edits. |
| Player | Mira signed one item read grant. Jo used his own wallet to open it. | Allowed Jo to locate that collection. | The first host recorded the grant. No export. |
| Move | Mira requested the final export, delivered it privately, granted Jo a new read and took a fresh snapshot. Jo read the same entry. | Temporarily permitted the recipient to locate the source, withdrew that permission after staging and switched the assignment. | The source froze and signed the cutoff. The recipient verified and installed the two-revision history and signed its acknowledgment. |

The player trial measures onboarding a new delegate. It assumes enrollment, circuit permissions and a known item address. Retiring a previous delegate requires a separate [withdrawal](../applications/first-application.md#open-one-film-in-another-application). The move preserves Jo’s directory visibility. Renewing more readers or feeds requires more work. A two-revision export gives no estimate of a large collection's transfer time.

### Counting rules

The [fixture](../../tests/acceptance/resource_operators.rs) starts three processes with separate wallets and homes in both configurations. The network and first IDS are always serving. The second IDS starts ready, serving either no collection or the calendar. The order alternates between pairs. Both begin with one saved entry per collection. Setup and the initial writes precede the timers.

The [driver](../../tests/acceptance/collection_cost.rs) records wall time around the client operations, including local administration, file staging, subprocess startup and verification. The [counters](../../services/service-host/src/directory_host.rs) measure private IRS resolutions and remote admission decisions separately. Each routed opening requests one placement. Each IDS operation asks again. The network checks admission on IDS introduction and dispatch. Staging adds one private resolution from the recipient. In-process checks by the network itself add no remote call.

Framed bytes sum both directions at network and IDS endpoints including length prefixes, introductions and encrypted messages. They exclude FIFO rendezvous, operating system overhead and local file copies. The package column gives its serialized size once. Journal growth sums the changes in JSON file lengths under the three provider directories. This excludes filesystem allocation, wallets and the transfer files. Fresh credentials and locator lengths change the encoded sizes.

## Recovery boundary

In the [handoff scenarios](../../features/network/collection_exit.feature), an old writer lost authority at the freeze. The replacement rejected the old grant. The recipe moved without interrupting the photo or rating cursors. A separate backup through revision 8 omitted a removal at revision 9. The replacement could verify all eight changes and still had to suspend writes. Verification relies on the provider attesting to the history it accepted. There is no independent witness to an omitted suffix. The [recovery procedure](../services/identity.md#recover-from-a-backup) requires a compatible final history. External media and playback rights remain with their own providers.

These results inform [the resource contract](../decisions/0004-profile-resources.md#adoption-evidence) and [directory authority](../decisions/0005-collection-resolution.md#adoption-evidence). For comparison, the [organizer exit trial](kerux-exit.md#direct-irs-recognition-trial) tests independently operated networks and actual media delivery.

## Repeat the comparison

Start at the repository root after [setup](../../GETTING_STARTED.md#build-on-linux). Use a new report path. The [feature](../../experiments/identity/collection-cost.feature) runs one scenario with three steps. The [summary script](../../experiments/identity/summarize.py) uses the recorded trials when called without an argument.

```sh
work=$(mktemp -d)
TRUST_COLLECTION_REPORT="$work/trials.json" cargo test --release --locked --offline --test spec -- --input experiments/identity/collection-cost.feature
python3 experiments/identity/summarize.py "$work/trials.json"
cargo test --locked --offline --test spec -- --input features/network/collection_exit.feature
```
