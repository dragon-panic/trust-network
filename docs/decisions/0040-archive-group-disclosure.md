# 0040. Let the reader choose whether to disclose adjacent block addresses

Accepted on 2026-12-16.

Jo wants a few seconds of a recording from a supplier that can buy missing blocks. Looking up each block separately can cost a signed advertisement and a Directory lookup for every hash. A coverage mask can amortize both, but someone needs the ordered addresses to interpret it. Sharing the encrypted index key with the supplier would also reveal the rest of the stream.

## Decisions

- Keep the [CAS reader](../../crates/trust-cas/src/read.rs) responsible for authenticating the index. An opt-in reader may give one selected supplier a bounded, ordered list of data addresses. Keep the key, stream metadata, selection range and logical offsets local.
- The [Archive contract](../../crates/trust-archive-contracts/src/group.rs) commits the width, actual count and ordered raw hashes to one lookup key. The [Directory](0033-record-directory.md) carries only an offer reference and coverage bits in its signed value. Each position is meaningful only within that group.
- Bound descriptions independently of storage and delivery. Recompute the key and scope a description to a circuit. A description grants no authority to buy or advertise. Associate a position with a publication only through a verified acquisition under the [operator's policy](0039-archive-intermediaries.md). Keep quotes, dispatches and payments per hash.
- Retain ordinary hash requests, including for the root and continuation pages. The reader and the operator independently select whether to use a grouping. Keep the four-block transfer window independent of that selection.

## Consequences

A supplier can know which ciphertext addresses are neighbors even if the reader never buys those neighbors. Calculating a group may require reading an extra index page. Another reader needs the same width and ordered hashes to find the listing. A dishonest mask can waste a lookup. The buyer still verifies the stock offer and bytes. The [overlap scenarios](../../features/services/archive_groups.feature) exercise the cost of finding and recovering a gap.
