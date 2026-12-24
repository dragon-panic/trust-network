# 0046. Discover resources through signed publications

Accepted on 2026-12-17.

The grower sends Jo a recording before deciding whether to announce it. María later recommends the first cut in her directory. The grower replaces the recording and publishes a correction. Jo needs to see which cut María reviewed, find the correction and keep following the grower if María drops the recommendation. A listing of the grower's storage would disclose drafts and explain none of those choices.

[ADR 0093](0093-private-channels.md) applies these decisions to private author streams under a workshop policy.

## Decisions

- Treat a publication as an ordinary signed, versioned IDS resource. Its publisher selects and describes resources, including applications and other publications. An entry can reference another author's work. Keep the work's own metadata and authorship evidence separate from the publisher's description and any independently signed review.
- Give an identity one optional, well-known publication called **home**. Derive its address in the selected recognition network. Allow any publication form there. A visitor can read its entries under its access policy. Every other discovery path starts with a reference. Keep [owner discovery](0009-collection-discovery.md) and delegated collection listing separate. Add no public inventory of resources or publications.
- Keep [stable and exact links](0011-resource-links.md) independent of the host. A person with a direct address can request the resource without consulting any publication. A reference grants no access to its target. An unlisted address can travel. Restricted material needs actual access controls.
- Use one document format and one refresh rule for singles, sets, ordered lists and feeds. Each edition contains the publisher's current selection. Give each entry an ID unique within the publication and keep it through edits and moves. A separate announcement gets a new ID even if it references the same work.
- When the signed edition changes, the reader verifies the whole document and compares entries locally. The form tells the reader how to present the result. A feed highlights previously unseen entries in the publisher's chronology. Publishers should retain older feed entries so occasional readers can catch up.
- Let the reader keep a follow in a [private collection](0017-private-collections.md). The reader chooses which changes to surface and whether to traverse references. Following home follows that publication alone by default. A personal feed combines selected sources locally. Saving a follow creates no publisher-side registration, service grant, membership or payment.

## Consequences

The same editor can publish field notes, a directory or a homepage. A replacement reader can interpret the same subscriptions. A custom homepage application can appear as an entry. Opening home gives it no [execution authority](0030-local-application-authority.md).

Publishers must choose what to reveal about each target before distributing an entry. A public description can disclose a sensitive relationship even when the target is restricted. Removing a reference changes that publication alone. An exact link can detect substitution but needs [separate retention](0031-stream-shares.md) to keep the reviewed edition available.

An entry added and removed between two visits can escape the reader entirely. A skipped edition alone cannot tell Jo whether he missed an essay or a spelling correction. The reader can report what changed between the copies it has seen.

The [participant guide](../applications/publications.md) describes the address and signed format. The [reader trials](../experiments/publications.md) cover refresh and exit. [ADR 0047](0047-public-mirrors.md) covers distribution.
