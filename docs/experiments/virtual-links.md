# Cut one of three virtual links

The [network lab](../../tests/netlab/README.md) exercises real IPv4 UDP on a single Linux host. The laptop and workshop can each reach the relay. Link C gives them a direct connection. With C down, the kernel cannot route between them through the relay.

After installation, run the following from the repository root with Bash. The launcher writes one JSON event per line. Use a private output directory for each trial.

```sh
set -eu
out=$(mktemp -d)
for medium in veth tun tap mixed tap,tun,veth; do
    "$HOME/.local/bin/tn-net-test" probe "$medium" > "$out/$medium.jsonl"
    python3 experiments/network/lab/check.py "$medium" < "$out/$medium.jsonl"
done
```

The [checker](../../experiments/network/lab/check.py) can also read the recorded [veth](../../experiments/network/lab/probe-veth.jsonl), [TUN](../../experiments/network/lab/probe-tun.jsonl), [TAP](../../experiments/network/lab/probe-tap.jsonl) and [mixed](../../experiments/network/lab/probe-mixed.jsonl) runs without any socket access. Use the first command for one probe report. The second checks all 34 recorded network trials and exercises rejection of altered reports.

```sh
python3 experiments/network/lab/check.py mixed < experiments/network/lab/probe-mixed.jsonl
python3 -B experiments/network/lab/test_lab.py
```

All five configurations delivered 27 probes and blocked seven each. The two-machine `direct` trial passed separately over veth, TUN and TAP.

| Probes | Intervention | Delivered | Blocked |
| --- | --- | ---: | ---: |
| 1–6 | Send in both directions over A, B and C | 6 | 0 |
| 7–30 | Cut each link, test all three, restore and retest the affected pair | 18 | 6 |
| 31–32 | Drop every packet from laptop to relay on A | 1 | 1 |
| 33–34 | Clear the outbound queue rule | 2 | 0 |

In the mixed run the laptop successfully submitted packet 31 to the socket. The relay received nothing within the 150 ms observation window. Packet 32 arrived from the relay on the same cable. This is why a sender needs an independent account of delivery.

For the interruption check, start `tn-net-test lab mixed` with the [installed launcher](../../tests/netlab/README.md#install). Enter these controls and wait for packet 46.

```text
up C
shape A 0 slow
shape B 1 loss
mtu C 1280
check
shape A 0 clear
shape B 1 clear
down C
check
```

The laptop's A sender reported a 20 ms delay, 2 ms jitter and a 40 Mbit/s limit. The host's B sender reported 10 ms delay, 3% loss, 1% duplication and 5% reordering. Both used seed 774. Packets 39 and 40 crossed C at MTU 1280. Packets 45 and 46 failed after the cut. Interrupting the console with Ctrl-C returned status 130. An immediate `probe mixed` run recreated all six interfaces and passed the 34 checks above.

The eight-byte probe can move more than eight bytes through a device. TAP carries Ethernet headers and may need address resolution. TUN carries IP packets. Counters include other traffic in the interval. These counts establish activity on the selected interfaces. They cannot establish a price, a verified block or an application receipt.

## Resolve a service and call it across link C

Build and install the [two-machine launcher](../../tests/netlab/README.md#install) once. From this checkout run

```sh
set -eu
cargo build -p trust-tests --example direct-link --locked --offline
out=$(mktemp -d)
for medium in veth tun tap; do
    "$HOME/.local/bin/tn-net-test" quic "$medium" > "$out/$medium.jsonl"
    python3 experiments/network/lab/check.py --quic "$medium" < "$out/$medium.jsonl"
done
```

The [workload](../../experiments/network/lab/direct.rs) creates the laptop's two actors on the laptop and the network and calculator credentials on the host. The supervisor passes the host's public transport pins and the laptop's signed applications once. The host registers both actors, permits only Mira to call the calculator and publishes a signed route. This preparation models a pre-enrolled pair. A network invitation and remote enrollment are separate operations.

The machines use `alt0` on UDP port 44443. Both reject a nonexistent interface and the loopback device for that address. The supervisor uses netem to duplicate every outbound packet from the laptop on C. On a fresh [protected link](../architecture/transport.md#protected-direct-link), the client holds eight service streams idle. The ninth attempt hits its 100 ms deadline waiting for credit and never reaches the host. Closing seven streams lets fresh calls through while one remains stalled. QUIC can batch credit updates, so closing one stream need not immediately free a slot at the sender.

The client checks a wrong service transport certificate, a wrong credential with the right GUID, an unauthorized actor and an encrypted request replayed under a fresh welcome. The host counts exactly one calculator execution. It withdraws Mira's permission before sending back 42 for 19 + 23. The next request on the same circuit fails. The host checks the two permission failures and the rejected ciphertext independently.

| Recorded run | Laptop TX / RX bytes | QUIC handshake | Service handshake | Fresh lookup, circuit and first reply |
| --- | ---: | ---: | ---: | ---: |
| [veth](../../experiments/network/lab/quic-veth.jsonl) | 45,202 / 31,923 | 10.045 ms | 23.819 ms | 134.156 ms |
| [TUN](../../experiments/network/lab/quic-tun.jsonl) | 42,822 / 31,286 | 11.496 ms | 23.888 ms | 131.376 ms |
| [TAP](../../experiments/network/lab/quic-tap.jsonl) | 44,602 / 32,031 | 11.422 ms | 23.520 ms | 138.227 ms |

These are single observations from debug binaries on one Linux host. The service timing includes binding verification and TLS on an existing QUIC connection. The last column includes fresh service sessions and local permission withdrawal. Interface totals span all sixteen streams, including unsuccessful trials and transport duplicates, and exclude the preliminary UDP probes. Run the checker on any of the saved files without IP access, for example

```sh
python3 experiments/network/lab/check.py --quic tun < experiments/network/lab/quic-tun.jsonl
```

## Read one signed note

Run the [four-path comparison](../../tests/netlab/README.md#read-a-note). The [offline driver](../../experiments/network/lab/note_fifo.py) launches the same two roles in separate private directories on one account. The reader joins with the local invitation. While the storage circuit is open the driver checks the reader's two FIFO descriptors. The sandbox also verifies Unix peer identity and denies IP sockets.

On QUIC the supervisor prepares two machines. Each guest has a fresh home and vault. The host starts an IRS and an independent IDS. The supervisor transfers the public peer settings, signed invitation, expected fingerprint, three item addresses, two comparison digests and the approved reader's public GUID. It models the independent fingerprint check with a known value. In person, [compare the fingerprint separately](../applications/invitations.md#verify-and-attach-on-the-laptop). All enrollment, discovery, item data and signed receipts travel on C.

The [guest program](../../experiments/network/lab/note.py) checks a wrong fingerprint before creating a pin. The laptop temporarily occupies its own IDS port. The attachment challenge succeeds, delivery shows as pending, and releasing the port lets the client continue with the same saved attachment. Two new personas then race for the same offer on separate circuits over one QUIC connection. Exactly one wins. The other receives an explicit refusal. The winner recovers the same decision through `tn network enroll`. The host checks separate circuit, lookup and grant decisions.

| Stage | Reader observation |
| --- | --- |
| enrolled | The winner resolves to the original credential. The item grant alone leaves the directory circuit closed. |
| directory | Directory admission, lookup and item grant present, IDS circuit refused |
| storage | IDS admission, lookup and grant present, directory circuit refused |
| lookup | Both circuits and grant present, private assignment withheld |
| granted | Friday matches the exact revision, signature, content and IDS receipt. Monday and a collection listing remain private. |
| withdrawn | Friday refused on the open circuit and on a fresh request |
| restart | After both agents and the host services restart, the enrollment receipt matches and both notes remain inaccessible. A separate grant permits a selected range. |

On the LAN the [SDK reader](../../experiments/network/lab/reader.rs) rejects operator administration and a storage write. It also tries the provider-only admission callback with a valid introduction and requires an explicit refusal. It holds its original IDS circuit across the owner's withdrawal. The owner checks that the note and original evidence remain available locally.

The owner publishes a separate streamed item and sends its pinned address and a SHA-256 digest of bytes 131000 through 131199. The reader fetches the two IDS frames that straddle the 128 KiB boundary and checks those 200 bytes. The SDK reserves its whole-payload verification flag for a complete read.

The [checker](../../experiments/network/lab/check.py) requires each ordered observation before comparing common results. Fresh keys, record identifiers and envelope signatures stay inside the trial. Only operation results, the revision number, executable and script hashes and path measurements enter the comparison. A timeout or a vanished provider cannot satisfy an item refusal. The live FIFO control deliberately leaves Friday accessible. The checker rejected the second successful read on 20 December 2026.

### Measurements

On 20 December 2026 all four installations passed the ordered checks on [acceptance build](offline-tests.md#shared-reader-build) `e7557f65d1d15bff`. The four executable hashes, full manifest digest and role script digest matched. The [runner](../../tests/netlab/README.md#read-a-note) measures fresh installations through restart, excluding the IPC probe, other device scenarios and network wiring. Laptop byte counters exclude the UDP probes.

| Saved report | Workload | Laptop TX bytes | Laptop RX bytes |
| --- | ---: | ---: | ---: |
| [FIFO](../../experiments/network/lab/fifo.log) | 1.323 s | — | — |
| [veth](../../experiments/network/lab/note-veth.jsonl) | 6.386 s | 298,018 | 718,028 |
| [TUN](../../experiments/network/lab/note-tun.jsonl) | 6.357 s | 290,456 | 721,866 |
| [TAP](../../experiments/network/lab/note-tap.jsonl) | 6.422 s | 301,243 | 734,820 |

Replay the saved evidence and launcher exits from the repository root without building or opening sockets.

```sh
python3 -B experiments/network/lab/check.py --compare experiments/network/lab
```

Including network setup, the final note events arrived at 6.779, 6.742 and 6.818 seconds on veth, TUN and TAP. Separate debug builds took 12.720, 12.712 and 12.731 seconds respectively in the baseline. The build profile and operations both changed, including the addition of the streamed item. These times cannot isolate the cost of a transport.

## Carry the note through the relay

Use the [relay launcher](../../tests/netlab/README.md#test-the-live-relay). Run the same two reader installations with the laptop on `roof0` and host on `line0`. The supervisor cuts C and takes both `alt0` interfaces down after testing them. Dropping frames at a TAP cable alone leaves its sender free to transmit. The relay experiment requires zero transmitted and received packets on C during the workload.

The [relay process](../../experiments/network/lab/relay.rs) starts with one laptop certificate, pinned host neighbor certificates and a private management service. It admits a limited bootstrap stream to the network service. The host NCS uses a separate, mutually authenticated connection on port 44445 and a signed management request to activate carriage for this laptop. The relay holds both host connections briefly before confirming. It accepts up to 8 MiB of reader traffic in both directions combined on the standing free agreement. Bootstrap streams have a separate 128 KiB limit each. The provider admission callback and participant approvals stay on the host.

On the first attempt the trusted relay answers with its own substitute attachment service. The reader must reject its transport key before sending an introduction or saving an attachment. The next attempt reaches the genuine service through the same neighbor.

The relay sees the neighbors, labels, stream sequence, length, timing and opaque service TLS bytes. The trial checks for selected cleartext markers including the note and the signed introduction fields. It replaces 42 with 17 toward the host and 23 with 81 toward the reader. All seven reader checks must complete. A scan for marker strings provides a diagnostic. The pinned service handshake is what protects the request.

| Recorded run | Bootstrap bytes | Reader to host bytes | Host to reader bytes | C packets |
| --- | ---: | ---: | ---: | ---: |
| [veth](../../experiments/network/lab/relay-veth.jsonl) | 37,438 | 112,025 | 587,443 | 0 |
| [TUN](../../experiments/network/lab/relay-tun.jsonl) | 37,474 | 113,172 | 587,403 | 0 |
| [TAP](../../experiments/network/lab/relay-tap.jsonl) | 37,448 | 111,945 | 587,501 | 0 |
| [Mixed](../../experiments/network/lab/relay-mixed.jsonl) | 37,645 | 113,028 | 587,832 | 0 |

Each row counts accepted link payload, including the TLS sessions. The separate interface counters in the reports include QUIC headers, handshakes and retransmissions. The experiment records no monetary charges.

## Check the shared budget and capacity

Run the [offline scenarios](../../features/network/transit.feature) and the [one-second scheduler tests](../../services/runtime/src/transit/capacity.rs) from the repository root.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/transit.feature
cargo test --locked --offline -p trust-runtime --lib transit::capacity
```

The controlled spending example reserves 20 cents for 4 GB, settles 3 GB for 15 cents and races two buyers after restarting the journal. Only one can reserve 500 MB at ten cents per GB. An unavailable closing receipt keeps those last five cents pending. The workshop checks the original provider, offer, accepted quantity and signature. Settling twice returns the same amount. The frame trial accepts three upstream and five downstream bytes across a restart and charges 25 nanocents. Repeated and misdirected frames cost nothing.

The scheduler counts each grant once, including a grant split across paths. Five equal grants on 100 Mbps reserve 50 Mbps and offer 500 Mbps of sustained ceilings. One, two and five busy grants receive 100, 50 and 20 Mbps each. At 20 Mbps, treating the player like the other nine circuits leaves it 2 Mbps. Prioritizing its 12 Mbps demand leaves 8 Mbps for restores. The other four workshops still get 80 Mbps. At 40 Mbps total all five miss the promised 10 Mbps by 2 Mbps each. The test preserves a missing minute and checks both disclosed and binding ratios. These are controlled departure budgets. A physical device, the player and a clock on a busy host can report different rates.

## Change carriers during playback

Run [the workshop trials](../../tests/netlab/README.md#screen-a-film-and-account-for-the-trip). Each trial uses three disconnected Linux network namespaces, private homes and the same debug executable in different roles. A new signed edition is prepared for each run. Within a run every player and cache uses that exact edition. These measurements come from virtual links on one Linux host.

1. Start the cooperative and laptop before the workshop. Keep C unavailable. The workshop prepares four one-second AV1 and Opus cuts, encrypts and indexes them, and deposits the same ciphertext with two separate Archive providers. The publisher signs one edition. The fixture supplies signed evidence of a pre-existing one-credit membership. No money leaves the lab.
2. Exchange public installation records, the signed offer, acceptance, registration and standing path instruction. The workshop and relay replace their processes. The workshop reopens the local network, enrollment, pass and outstanding commitment. The relay recovers its installation and usage from its own home. Each accepts fresh connections on UDP port 44446. No directory lookup or external name resolution is needed to start the IRS.
3. The laptop opens a protected circuit to the key desk over A and B. The pass and private reader share travel inside it. A second circuit reaches the primary Archive. The [player](../../applications/kerux/src/media/indexed/network.rs) verifies the index and first data block, completes the first segment and begins the next order. The supervisor receives a byte count and timing for this checkpoint. It never receives the reader share or a film block.
4. Restore C. In `screen-a`, keep purchase authority back and break A. In `screen-b`, authorize C first and break B. In `screen-exit`, keep both cables up and withdraw the relay with the budget at zero. An unanswered Archive request gets a 1.2 second deadline. The player process restarts with its original output and private session directory. The primary path closes with a signed reading.
5. A paid reservation holds 40,000,000 nanocents for up to 8,000,000 downstream bytes. Another purchase of that size must fail. The zero-budget case refuses the paid offer and requires a separate free one. Reopen the authenticated Archive circuit over C. The first order must match the interrupted request and recover exactly the same signed dispatch. The player reuses its first two blocks, completes the three remaining segments, and checks decoded raw video and PCM audio against the source.
6. Withdraw the C allocation. Reopen the buyer's journal before recording the receipt. The hold remains pending. Retry the exact withdrawal, recover the signed final count and settle twice. Both settlements return the same amount and the balance includes that charge once. Withdraw viewer admission to the first cache and approve the replacement. Read into an empty session under free carriage on C. Compare both the full WebM files and their decoded tracks.

The screening uses the [guest programs](../../experiments/network/lab/screen/) and [lab supervisor](../../tests/netlab/supervisor.py). The earlier [reader test](#carry-the-note-through-the-relay) uses an NCS management circuit for the cooperative. The screening uses a separately provisioned signed standing contract. Both keep the purchasing key out of the player.

### Reconcile one viewing

Here are the [mixed A-cut events](../../experiments/network/lab/screen-a-mixed.jsonl). A uses TAP, B uses veth and C uses TUN. Times include guest setup and probes.

| Time from launch | Observation |
| ---: | --- |
| 5.704 s | Two verified blocks and 179,128 complete output bytes. A partial third dispatch remains outstanding. |
| 7.006 s | The relay closes after 2,361,905 accepted downstream bytes at zero price. |
| 8.643 s | The player confirms all four blocks, the recovered dispatch, three resumed segments and matching decoded output. |
| 10.305 s | A fresh viewer session completes uninterrupted playback from the replacement cache. |

The host's C interface transmitted 2,001,180 bytes during fallback. Of these, 1,881,256 bytes were [billable service payload](../services/runtime.md#account-for-a-class). The remaining 119,924 bytes include packet and link framing and transport traffic. At five nanocents per accepted byte the provider earned **9,406,280 nanocents**, leaving **30,593,720** available. The two additional verified blocks contributed 524,288 bytes. The service payload includes JSON encoding, the encrypted circuit, TLS, quotes, dispatches and the retry. A repeated application request can cost carriage even when its Archive order settles only once.

| Failure and report | Host TX on C during fallback | Accepted on C | Charge in nanocents | First new block after resume |
| --- | ---: | ---: | ---: | ---: |
| [A · veth](../../experiments/network/lab/screen-a-veth.jsonl) | 1,965,181 | 1,881,933 | 9,409,665 | 811.7 ms |
| [A · tun](../../experiments/network/lab/screen-a-tun.jsonl) | 2,002,073 | 1,882,159 | 9,410,795 | 563.6 ms |
| [A · tap](../../experiments/network/lab/screen-a-tap.jsonl) | 2,027,766 | 1,881,898 | 9,409,490 | 554.5 ms |
| [A · mixed](../../experiments/network/lab/screen-a-mixed.jsonl) | 2,001,180 | 1,881,256 | 9,406,280 | 546.9 ms |
| [B · veth](../../experiments/network/lab/screen-b-veth.jsonl) | 1,964,767 | 1,881,568 | 9,407,840 | 856.1 ms |
| [B · tun](../../experiments/network/lab/screen-b-tun.jsonl) | 2,001,388 | 1,881,468 | 9,407,340 | 547.8 ms |
| [B · tap](../../experiments/network/lab/screen-b-tap.jsonl) | 2,026,854 | 1,881,199 | 9,405,995 | 642.6 ms |
| [B · mixed](../../experiments/network/lab/screen-b-mixed.jsonl) | 2,001,814 | 1,882,003 | 9,410,015 | 550.1 ms |
| [Relay exit · veth](../../experiments/network/lab/screen-exit-veth.jsonl) | 1,965,115 | 1,881,704 | 0 | 609.2 ms |
| [Relay exit · tun](../../experiments/network/lab/screen-exit-tun.jsonl) | 2,002,356 | 1,882,379 | 0 | 558.5 ms |
| [Relay exit · tap](../../experiments/network/lab/screen-exit-tap.jsonl) | 2,028,071 | 1,882,125 | 0 | 547.0 ms |
| [Relay exit · mixed](../../experiments/network/lab/screen-exit-mixed.jsonl) | 2,002,371 | 1,882,261 | 0 | 600.9 ms |

The A-cut veth run removes the lab's veth pair during the transfer. No subsequent counter can be read from that device. Other cuts preserve the interfaces. TAP can register 42-byte Ethernet frames on C before purchase, consistent with neighbor discovery. The checker allows at most four such frames per direction per interval and rejects other early traffic. In the zero-budget runs both directions of A and B retained carrier when the relay stopped.

### Compare the adapters

The [FIFO run](../../experiments/network/lab/fifo.jsonl) uses the offline launcher. The direct and relayed columns use the mixed A-cut recording above. The FIFO application, co-hosted provider and reader share one process. A network guest reports its own Linux high-water resident memory. Timings in microseconds come from one debug run. They include local processing and vary with scheduling and other work on the host.

| Measured quantity | FIFO | Direct replacement | Relayed start |
| --- | ---: | ---: | ---: |
| Local connect or authenticated first hop | 155 µs | 10,777 µs | 10,857 µs |
| Time to first verified block | 286,539 µs | 325,580 µs | 761,626 µs |
| Archive calls in the measured portion | 12 | 12 | 8 through partial dispatch |
| Process peak resident KiB | 29,084 | 33,892 | 19,320 |
| Additional forwarding entries per allocation | 0 | 0 | 2 directional entries |

The FIFO circuit opened 41,020 µs after the start. The direct Archive service opening took 62,346 µs after the first hop. The relay's first service opening took 85,710 µs and reached the key desk. The relayed path includes an extra service circuit and its request for reader material. These timings cannot isolate the cost of TLS alone. The relay reported 16,388 KiB peak resident memory, one allocation shared by two circuits and a largest observed frame of 16,384 bytes. Each live forwarded stream has two independent sequence counters and one bounded payload buffer per direction in addition to QUIC flow control. After the cut the restarted laptop reported five Archive calls and 27,944 KiB peak resident memory. The next verified block arrived 546,869 µs after release to resume. The whole interruption through completion took 2,598,609 µs, including the timeout and recovery.

### Replace the supplier

Both caches already held independent signed storage receipts. Switching required a new service credential, service binding and NCS permission. The first cache's service permission was withdrawn. The viewer used the existing edition, pass and private share. The replacement had no original order history. Its new session and cache began empty. Stock delivery cost zero and the closed carrier reading stayed settled. No unsettled transit credit survived. The trial excludes copying an unavailable archive to an empty provider.

The [subscription scenario](../../tests/acceptance/transit.rs) uses two publishers, two assigned IDS providers and separate grants. Withdrawing the association selection prevents the next poll. The student still receives the grower's second signed revision through the original cursor. The preceding carrier bill stays unchanged.

## Race two laptops

The second machine has its own `roof0` and `alt0` on 10.77.4.0/30 and 10.77.5.0/30. The relay uses `west1` and the host uses `alt1`. Each guest has a fresh signing wallet. Both devices submit their signed orders to one workshop service on UDP port 44447, using different interfaces at the same port. The test uses controlled GB readings and real QUIC messages. No trial transfers a gigabyte of film.

After 3 GB at five cents per GB, both devices request the final 1 GB from another carrier at the same rate. One obtains the workshop's commitment twice by original request ID and the other receives an explicit refusal. The unconfirmed reading blocks the remaining funds. Settling twice leaves 20 cents charged and zero pending. See [veth](../../experiments/network/lab/race-veth.jsonl), [TUN](../../experiments/network/lab/race-tun.jsonl), [TAP](../../experiments/network/lab/race-tap.jsonl) and [mixed](../../experiments/network/lab/race-mixed.jsonl). The [offline scenarios](../../features/network/transit.feature) also double the price, split the final allowance before disconnection and drop a withdrawal receipt.

## Measure the shared line

The [capacity workload](../../experiments/network/lab/screen/capacity.rs) tests scheduling with synthetic UDP payloads. Each of five independently paced senders maintains 128 pending 1,000-byte payloads. All cross a single netem queue on `west0`. The scheduler leaves six percent for packet and link overhead. The relay signs the pool, terms, aligned seconds and departures. The receiving laptop checks the signed observations, counts distinct packets and hashes the playback payload. A 12 Mbps sink needs 150,000 verified bytes per 100 ms. A missed tick here models a playback deadline. The separate screening checks actual AV1 and Opus output.

| Downstream line | Player allocation | Other four workshops combined | Oldest queue delay | Missed playback deadlines | Missed 10 Mbps floors |
| --- | ---: | ---: | ---: | ---: | ---: |
| 100 Mbps, equal circuits | 1.88 Mbps | 75.2 Mbps | 54 ms | 20 of 20 | 0 of 10 |
| 100 Mbps, priority | 12 Mbps | 75.2 Mbps | 54 ms | 0 of 20 | 0 of 10 |
| 40 Mbps, priority | 7.52 Mbps | 30.08 Mbps | 136 ms | 20 of 20 | 10 of 10 |

Each row covers two consecutive one-second intervals in the [mixed run](../../experiments/network/lab/capacity-mixed.jsonl). The first workshop's combined payload stays at 18.8 Mbps in the first two rows. Raising playback priority leaves 6.8 Mbps for its nine restore streams. A 10 Mbps floor alone cannot guarantee 12 Mbps playback. Each grant misses its floor twice at the lower capacity. The peak queued payload across five senders is 640,000 bytes.

Compare [veth](../../experiments/network/lab/capacity-veth.jsonl), [TUN](../../experiments/network/lab/capacity-tun.jsonl) and [TAP](../../experiments/network/lab/capacity-tap.jsonl). The checker permits under ten percent shortfall for departures relative to the payload budget and for arrivals relative to departures. It checks verified playback against the same tolerance, measured interface bytes and the actual netem configuration. The results describe these machines and intervals. They do not promise throughput on a physical link.
