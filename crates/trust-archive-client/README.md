# trust-archive-client

Use `trust_network::archive::open(&network, &buyer, supplier)` to open an authenticated circuit to the exact [Archive](../../docs/services/archive.md) profile. The SDK checks signed terms and validates every returned block before handing it to the caller. The default buyer accepts zero price. The caller chooses the supplier, hashes and storage term.

For a [paid purchase](../../docs/services/archive.md#pay-for-delivery), use `archive::paid::Account`. Save the signed order before reserving the buyer's funds. Save the verified bytes and signed claim before submitting it for settlement. The caller controls persistence and retries.

Run the [independent buyer scenario](../../features/services/block_market.feature) through the [offline launcher](../../tests/sandbox/README.md).
