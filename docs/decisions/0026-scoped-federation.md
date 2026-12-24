# 0026. Bind recognition to a named recipient and one record

Accepted on 2026-12-13. [ADR 0097](0097-local-sponsorship.md) replaces the reliance rule. Foreign evidence no longer enters local resolution.

[ADR 0100](0100-peer-authority.md) makes the peer key a shared operator decision across subjects, agreements and visits.

Home can vouch for Mira's signing key without revealing where she keeps her notes. Family must be able to stop using that evidence even when home is unreachable. A signed record alone gives no delivery evidence or bound on reliance.

## Decisions

Keep the [IRS split between key and placement](0005-collection-resolution.md). Wrap one locally issued recognition in a signed agreement naming the receiving authority. Order revisions per issuer, recipient, subject and optional collection. Serialize both export decisions and local reliance decisions in the corresponding subject streams. Require operator confirmation of the exact disclosure and independently pinned peer keys. A recipient signs its decision over the agreement digest.

Apply the time limit on fresh directory queries. Keep the greatest accepted revision after the recipient stops relying. An issuer withdrawal ends that scope permanently at each directory that records it. Refuse unscoped edits there. Keep the ordinary recognition statement and existing private lookup format unchanged.

## Consequences

[Exchange files](../applications/federation.md) can travel while one network is offline. Until delivery or expiry, the recipient may rely on an old key. Acceptance never confers admission, visibility or service permissions. A local enrollment can conflict with an import. A third directory cannot obtain that import as a local statement through this interface. Operators can still copy disclosed information. The [scenarios](../../features/network/federation.feature) exercise the cutoff, retries, conflict and expiry.
