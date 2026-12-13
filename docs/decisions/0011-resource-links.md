# 0011. Address resources independently of hosts and index named relationships

Accepted on 2026-12-12.

An extension can have one fixed target under [ADR 0004](0004-profile-resources.md). A journal entry needs several targets that may change over its life. Jo can also assert a relationship between two records neither of which he controls.

## Decisions

- Serialize stable and exact links as [resource addresses](../../crates/trust-protocol/src/resources/address.rs) relative to a recognition network. A qualified address must match an explicitly selected network. Keep providers and local aliases out of signed links.
- Allow named links in a signed document. Use the same form for a separate relationship record with a source and a named target. Its owner signs the assertion. Preserve fixed targets for `Content::Linked` extensions.
- Update the local reverse index on every append. Filtered subscriptions include departures from a result set. Separate a departure from deletion. Limit reverse queries to selected collections with list authority.

## Consequences

A move leaves addresses intact. A stable link follows the current signed value under the expected schema. An exact link can fail when the current value changes. Reading the source reveals the signed addresses to that reader, while reading any target still requires its own authority. A query for backlinks discloses the target to each selected source.
