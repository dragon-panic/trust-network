# 0009. Let the owner rediscover collection assignments

Accepted on 2026-12-12.

A wallet and network attachment identify Mira, but a new device has no local catalog. The exact lookups in [ADR 0005](0005-collection-resolution.md) require the collection ID she is trying to recover.

## Decisions

- Allow only the currently recognized owner to list their assignments over a private IRS circuit. Bind each signed page to the request, network and owner. Return an unresolved ID for a disputed placement. Each page observes its own directory snapshot and uses the last ID as an exclusive lower bound.
- Keep names and descriptions with the [IDS definition](../../crates/trust-protocol/src/resources.rs) so they move with the records. Use collection list authority to disclose that definition. The public descriptor collection is a reserved case.
- Keep the local catalog disposable. Resolve each collection again before use. Never substitute a provider after an outage or resolve an ambiguous name by picking the first match.

## Consequences

The network sees a request to enumerate the owner's assignments. It has no need for their labels or schema lists. An item reader still needs a shared address. A new assignment below a page boundary appears on refresh. A failed IDS can leave part of the catalog unnamed.
