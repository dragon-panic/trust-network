# Live transit

The [transit service](../../services/transit/src/) hosts the operator's forwarding and purchasing decisions. A live relay needs a link to each neighbor and an agreement that covers both directions. A missed call or a refused request can consume capacity. A paid route gives its buyer no right to enroll, read an item or unlock a film.

The participant CLI defaults to [local IPC](../architecture/transport.md). Use the [LAN reader](../applications/tn-node.md#serve-one-reader-on-a-private-lan) for a configured peer. The [workshop lab](../experiments/virtual-links.md#change-carriers-during-playback) composes the Rust transit interfaces with an Archive and the [WebM reader](../../capabilities/webm). It uses simulated accounts and private service installations.

## Install a path

A provider chooses directed links. A [path](../../services/transit/src/path.rs) must start and end at the intended nodes. Each link starts where the preceding one ends. Reject loops, wrong endpoints and frame limits outside the installed QUIC profile. A pool shared across links appears once in the capacity calculation. Ordered QUIC streams repair packet loss within a connection. A failed connection requires fresh sessions and a new binding to an active installation.

The [reader relay](../../experiments/network/lab/relay.rs) starts with a temporary bootstrap allowance and a management service. The NCS authenticates to `node-management/1` on a dedicated connection. A signed activation names the prearranged agreement, laptop certificate digest and expiry. The operator tests the onward connections before admitting reader traffic. A failed setup releases the temporary connections. A repeated activation preserves the meter. The free agreement ends on withdrawal, expiry, exhaustion or process exit.

For an allocated path, verify the workshop's commitment to the provider's signed offer. The provider signs the allocation and names the management key. Only this key can sign a path instruction for the exact allocation. Check both neighbors, lease generation and deadline. The carrier returns a signed installation. Bind it to the live sessions and each direction's labels locally. The screening installs the standing agreement through a public exchange of signed setup records. No path is usable until both authenticated neighbor connections are present.

| Direction | Accepted label | Sent label | Quota |
| --- | ---: | ---: | --- |
| Laptop to relay to workshop | 42 | 17 | Upstream bytes |
| Workshop to relay to laptop | 23 | 81 | Paid or free downstream bytes |

The [forwarder](../../crates/trust-transport/src/link/forward.rs) checks the authenticated stream's generation, label, sequence and bounded length. It reads one complete payload per direction into a buffer of at most 16 KiB. The [operator](../../services/transit/src/carrier.rs) orders admission against withdrawal and quota in the pool journal before the frame goes onward. On a direct link, `Pending::serve_metered` checks outbound service TLS frames at origin. A higher generation supersedes the earlier installation. Reusing an old local handle, a repeated frame or a wrong label cannot renew a grant.

## Account for a class

The treasurer pins buyers and carriers in one signed delegation. Every device gets its own signing key. Before sending an acceptance, reserve centrally with [Budget](../../services/transit/src/budget.rs). Check the provider, quantity, signed terms, dates and delivery ceiling. A promised floor of 10 Mbps cannot meet a request for 12 Mbps even when the line is empty. A default delivery policy authorizes zero new spending. A disconnected buyer needs an existing commitment for its own portion.

The workshop subtracts settled charges and the full maximum of every open commitment. One cent per decimal GB equals one nanocent per accepted byte. A price of five cents per GB and a reservation for 8,000,000 bytes hold 40,000,000 nanocents. A final reading of 1,900,000 bytes costs 9,500,000 nanocents and frees 30,500,000. Keep the original provider's signed offer and the exact commitment, installation, directional frame history and closing reading for a dispute. The [independent examples](../../interop/transit.py) cover these signed terms.

The counted unit is a byte of accepted downstream link payload. It includes service TLS and encrypted application framing. Exclude the link header, packet headers, transport retries, upstream requests and separate management traffic. A new application attempt can legitimately consume more capacity. An Archive dispatch independently attests to an order. Verify the block hash before caching it. Only a complete output segment advances the viewer’s checkpoint.

Send a signed withdrawal for each commitment to its own enforcing operator. Retry the same command if necessary. The operator closes the allocation and returns a signed final reading even after restart. Until the workshop verifies that reading, `balance().pending` shows the outstanding maximum and whether withdrawal is pending. Lease expiry ends forwarding but cannot certify how many bytes were accepted. A missing answer leaves the outcome unknown. Use `reconcile` and `final_reading` with the saved request ID. A refusal for insufficient funds or expired terms cannot trigger a purchase on a different path by itself.

## Compare demand with departures

The [scheduler](../../services/transit/src/capacity.rs) considers one downstream pool per aligned second. Merge routes using the same grant, serve floors first and divide spare capacity by weight up to each ceiling. If the floors do not fit, divide the available bytes equally among unmet floors, redistributing excess from capped queues. Record misses only for eligible backlogged demand. Preserve gaps between samples. A disclosed oversubscription ratio becomes an admission constraint only when the provider accepts a binding ceiling.

Use the [measured workloads](../experiments/virtual-links.md#measure-the-shared-line) to compare eligibility, actual arrivals, interface bytes and deadlines. A host operator keeps the detailed evidence private. The public trial reports contain only aggregate measurements and fixed guest addresses.
