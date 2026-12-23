# 0081. Use the home publication for a personal feed

Accepted on 2026-12-22. Extends [home publications](0046-publications.md), [individual works](0068-individual-works.md) and [release recovery](0067-publication-release-recovery.md).

[ADR 0083](0083-feed-setup.md) amends the confirmation flow for an explicit post in a configured public feed.

Mira wants to send Jo one link and keep posting. Her home can also be a concert program, a private draft or a list of other publications. Signing whatever happens to be there as a new public feed could expose unfinished work.

## Decision

Use the existing stable home address for the personal feed. The [composer](../../applications/guest-kit/desktop/src/editions.rs) supplies the text. The [desktop](../../applications/tn-app/src/desktop/publications/feed.rs) chooses a fresh entry ID and checks the owner's current home. Create a feed for an empty home. Extend an existing feed only when the current signed version matches the public one and the references are pinned posts by the same author. Keep the previous entries in order and prepend the new one. Leave other selections to the full editor.

Keep each post independently addressable. Ask separately about sharing locations, making the post public and putting it on the feed. Approval to add the post covers the new feed record and public release of that same accepted revision at the reviewed assignment and sequence. Check the feed again before writing. A changed list needs a new review.

Keep unfinished steps in the encrypted profile for the network, persona and Publisher release. Unchanged text locates an unfinished attempt. Its generated entry ID identifies the write. Remove the attempt on completion so intentionally posting the same text again creates another entry. Use the existing submission and decision journals to resolve missing replies.

## Consequences

Jo can keep one link as the feed changes. Declining the final question leaves a public post reachable by its own link. The inline document limit still applies. The composer never drops older entries or buys storage to make room. The [desktop lab](../../tests/netlab/workloads/desktops.py) checks both stops, resumption and a second post. The [mixed feed exercise](../../tests/application-runtime/mixed.py) checks protection of an unreleased edit and a public program.
