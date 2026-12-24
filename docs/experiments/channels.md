# Friday’s post in two clients

On 24 December 2026 Mira posted “Water crossed the road” in Publisher. Jo opened the same channel in Chat and replied “Turn uphill”. Lee read both in Reader. Mira changed applications and found the reply in Chat. All four views reported zero missing sources.

## Three desktops

The [desktop lab](../../tests/netlab/README.md#try-three-live-desktops) used three isolated Linux installations, independent participant agents, signed packages and two veth links carrying QUIC. The supervisor drove the keyboard and confirmed the prompts. Mira hosted the workshop operator, the IDS and the Directory. The other two machines could reach Mira. Their direct link stayed down.

| Participant and task | Elapsed ms |
| --- | ---: |
| Mira opened Publisher and sent the post | 686 |
| Jo opened Chat, read it and sent a pinned reply | 1,648 |
| Lee opened Reader and read both | 1,307 |
| Mira reopened the channel in Chat | 577 |

The intervals include program startup, Resources, the chooser, audience checks, reading known sources, scripted approvals and shutdown. Each post required one host confirmation of the proposed private operation and a separate signature decision at the agent. Reading through Resources also required confirmation to list and open. There was no human thinking time in the measurement.

During these four actions Jo received 75,021 bytes and sent 51,192. Lee received 51,932 and sent 29,547. The two links together carried 207,692 bytes counting each transfer once. The direct link carried zero. These are device counters including protocol overhead. The three earlier public posts and six public reads were measured in a separate interval. The [application checks](../../tests/application-runtime/channels.py) also exercise the private reading position, cancellation and an agent enabled for public publishing alone. Publisher sent a PNG spanning multiple transfer frames. Declining Reader’s save prompt left no file. A second, approved save matched the original byte for byte. Withdrawal removed the save option and left that earlier copy intact.

## Two bursts from simulated writers

The [replay](../../tests/fixtures/channel-traffic.rs) signs one short message per writer and then one reply per writer to the next person's original. It retries the first signed append once, and compares every visible pin with a cold, merged feed. The number of distinct service wallets is capped at 12. All authors and providers are simulated in one process. The test uses the source IDS journals and signature implementations with in-process placement answers and a fixed workshop policy. There is no roster query, application startup, transport or human prompt in these intervals.

| Writers | Providers | Events | Cold feed bytes | Repeat bytes | Live targeted bytes | Idle poll bytes | Reply median ms | Reply p95 ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 3 | 6 | 41,611 | 1,934 | 43,557 | 1,955 | 81.1 | 81.9 |
| 10 | 10 | 20 | 138,377 | 6,479 | 144,833 | 6,549 | 58.4 | 62.3 |
| 100 | 12 | 200 | 1,380,728 | 64,825 | 1,445,439 | 65,525 | 65.2 | 93.3 |

The byte counts include the JSON request and response at the source. A cold feed asked for one page per author. Repeat refresh asked for another page per author and received no events. A live reader with perfect hints asked twice per author and received one event each time. Idle polling used one `Follow` request per author. There were zero missed or duplicate entries, zero broken reply links and no attachment requests. Read positions survived restoration. A complete scan for every send would require 20,000 page calls at 100 authors, compared with 200 targeted calls. The signed [Directory trial](topic-watch.md) measures the separate cost of obtaining hints, including the refusal at publisher 65. A single Directory key cannot supply per-author announcements for this 100-writer trial.

Reply timing starts before signing and ends after acceptance, a targeted read, verification and decryption. The nearest-rank percentiles cover one reply per author on an unoptimized build. Scheduling and other builds affect these short runs. With synchronous dispatch the largest pending operation was 5,076 bytes and the queue never grew beyond one operation per author. An offline interval can hold that operation indefinitely. The full append exchanges including the one retry cost 80,804, 243,638 and 2,332,974 bytes respectively.

## Recovery and disclosure

The [two-provider exercise](../../features/services/channels.feature) uses separate IDS processes and the [SDK reader](../../tests/acceptance/channels/week.rs). The three-desktop run above tests the signed clients separately. Lee saved his cursor at event 45 and Jo read through 48. Event 49 identified Mira as the author withdrawing photograph 47. Jo learned that from the next source poll before event 50 existed. Lee verified the five remaining entries after the handoff. The fifty events left the definition at revision 1. Replacing the instructor and changing the title then required new workshop decisions. Jo could moderate because the workshop appointed him. The replacement IDS held the live encrypted attachment. The transfer excluded the withdrawn photograph. An old pin and an interrupted range request failed, while Jo kept his earlier deliberate download.

The workshop held [separate screening rights](../protocols/channels.md#retain-one-screening) for fourteen days. The exercise simulates Lee's week away by retaining his cursor. It disconnects Mira, then stops the replacement IDS too. Lee sees a source gap alongside the verified withdrawal. The workshop's own key item, control service and Archive still supply the one-second silent video. The test verifies the entire inventory and compares six decoded frames. The drive check looks for unintended files and the known photograph marker. Copies outside those stores remain beyond the workshop's control.

The group service sees who is being checked. The control provider can read the keys. Directory operators learn publisher identities and timing. The local source list reveals which speakers the participant chose to follow to anyone with access to that file. See [setup costs](workshop-setup.md) and [nested readers](nested-readers.md) for the separate admission and removal work. A live decision has no evidence cache interval. A checked operation can finish. Removal is visible at the next dependent check, and publication pauses during rotation.

The [federation trial](sponsorship.md) provisions the visitor under a local agreement. Lee makes three key requests with the sponsor stopped. None contacts the sponsor. A shorter signed term expires locally. A separate workshop seat remains usable after the visiting seat ends.

## Reproduce

From the repository root build the [offline programs](../../tests/sandbox/README.md) and the [desktop lab](../../tests/netlab/README.md#install) first.

```sh
cargo run --locked --offline -p trust-tests --example channel-traffic
"$HOME/.local/bin/tn-ipc-test" spec features/services/channels.feature
"$HOME/.local/bin/tn-ipc-test" apps channels
"$HOME/.local/bin/tn-net-test" desktops-check veth
```
