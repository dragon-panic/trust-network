# 0083. Choose the public feed before writing

Accepted on 2026-12-23. Amends the confirmation rules in [local authority](0030-local-application-authority.md), [publication access](0063-publication-access.md) and the [personal feed](0081-personal-feed.md). Keeps [separate release recovery](0067-publication-release-recovery.md) and [host-owned views](0082-application-views.md).

[ADR 0096](0096-private-channel-apps.md) applies these boundaries to shared channel views.

[ADR 0084](0084-presentation-bindings.md) specifies the live control bindings.

## Problem

Mira posts every morning to the same people. The old composer asked her to approve saving the work, publishing it and adding it to her feed each time. She had to start a post before she could settle where to work. A standing permission for Publisher to release arbitrary records would also let a mistaken or substituted proposal publish a different draft.

## Decision

Choose or set up a public feed before opening its draft. The personal feed keeps the existing home address. A named feed uses another item in the same collection. Its key is the SHA-256 digest of the UTF-8 bytes of `tn/feed/1:` followed by the exact accepted name. The name is public in the first signed edition. Opening the same name on another desktop for the same persona selects the same destination.

[Setup](../../runtime/tn-app/src/desktop/publications/composer.rs) checks the current selection. Review any new public placement separately because the location covers a collection, including other works. Keep the reviewed assignments, document digest, revision and public sequence in the encrypted profile under the network credential, persona, release digest and feed key. Setting up a feed sends no post. A private follow, a grant and a local request to see an address each have their own scope.

The host recognizes a bounded public composer and gives its explicit **Post publicly to …** action one use. Require a live activation, the displayed audience and destination, and an exact match between the displayed draft and the admitted new text proposal. Recheck the feed and both assignments. A change requires another review. The action covers just this new text, its public release, prepending the accepted reference to this feed and releasing that exact edition. No guest gets a reusable authorization. Keep mandatory signing agent controls independent.

## Rationale and consequences

The [two releases](../../runtime/tn-app/src/desktop/publications/feed.rs) can still succeed independently. Preserve their journals. After a lost reply, inspect the accepted record or decision before continuing. A concurrent addition after the first release can leave a public post off the list. Show that consequence, keep the earlier entries and ask before writing the changed list. Never turn an unpublished edit, a mixed program or a storage purchase into an ordinary post.

The [service exercise](../../tests/application-runtime/presentation.py) checks repeated posts, separate drafts, a lost release reply, a competing desktop and cancellation. The [terminal test](../../tests/application-runtime/reader_services.py) also checks a named feed alongside an unrelated home publication. The [portable contract](../architecture/host-interface.md) describes the tested composer. Other shapes and advanced operations retain their own reviews.
