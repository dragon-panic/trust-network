# 0039. Let an Archive buy and resell blocks under its own identity

Accepted on 2026-12-16.

Jo watches the opening of a film through a neighborhood Archive. Lee asks for the same blocks after Jo has gone home. Today the [operator](../applications/tn-node.md#offer-a-cached-block) can explicitly acquire, advertise and evict each block. Automating those decisions requires a clear answer to who pays for a miss, who advertises the resulting inventory and what a supplier can learn about Jo.

## Decisions

- Give each participating Archive its own [registered service identity](0035-irs-service-registration.md), credentials, inventory, policy and accounts. It can serve many customers, including other Archives. Co-location with a customer confers no signing or spending authority.
- Let an Archive quote delivery it can source. Keep local presence checks and quotes [read-only](0002-ddd-cqrs-event-sourcing.md). An accepted delivery order can trigger an acquisition within the operator's standing limits. The Archive chooses its suppliers, buys as itself, verifies the bytes and records each downstream delivery separately. It bears the cost of a purchase that earns no downstream fee.
- Let the operator automatically retain and advertise eligible verified holdings, subject to capacity, expiry and independent [retention obligations](0031-stream-shares.md). A customer can choose a different Archive or buy directly. A [sandbox cache or offline pin](0034-sandbox-storage.md) creates no provider inventory.
- Keep discovery optional. Use signed, expiring [Directory records](0033-record-directory.md) for availability. Allow compact descriptions of coverage across groups of ciphertext hashes. Each hash remains independently verifiable and purchasable. A grouping conveys no authority to buy or disclose other blocks.
- Keep applications, libraries and media as ordinary [IDS resources](0032-ids-stream-references.md). Publishers control disclosure of their resource links and keys. Archive needs neither a description of the resource nor its key. The same block operations serve public and private resources.

## Consequences

An upstream seller sees the purchasing Archive. The Directory sees the advertising Archive. Neither needs the original customer's credential. The serving Archive can still associate customers with requests. Grouping reveals relationships between hashes, and anyone with a published key can recognize public material. Timing, endpoints and payment records can also correlate activity. Anonymous [transport](0023-connection-methods.md) is separate work.

Demand can create additional suppliers while their caches remain available. A publisher that needs guaranteed coverage can still purchase retention. The [execution plan](../../plans/archive-distribution.md) tests the cost of both discovery and delivery before settling on a grouping format.
