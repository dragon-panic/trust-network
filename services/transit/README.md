# trust-transit

[Live transit](../../docs/services/transit.md) manages a standing relay agreement, a workshop budget, provider allocations and downstream capacity. The [controlled scenarios](../../features/network/transit.feature) keep spending authority and node management separate. See the [virtual links](../../docs/experiments/virtual-links.md#carry-the-note-through-the-relay) for the free relay workload and [screening trials](../../docs/experiments/virtual-links.md#change-carriers-during-playback) for metered fallback.

[Transport](../../crates/trust-transport/) carries the frames. The [Service Host](../service-host/) handles local subprocess relay. [Queued delivery](../relay/) has its own service.

Run `cargo test --locked --offline -p trust-transit --lib` from the workspace root.
