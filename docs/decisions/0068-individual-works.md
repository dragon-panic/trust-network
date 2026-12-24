# 0068. Give each published work an address independent of its listing

Accepted on 2026-12-21. Extends [selections](0046-publications.md), [desktop publication access](0063-publication-access.md) and [release recovery](0067-publication-release-recovery.md).

[ADR 0093](0093-private-channels.md) applies these decisions to private author streams under a workshop policy.

## Problem

Nightingale corrects a sentence and keeps the same announcement. Jo can cite her original words. He can also put her film in another program without copying the film or receiving her Files credentials. A public copy of a private photograph can disclose its embedded location even if the original filename stays private.

## Decision

Keep the existing publication document. Give posts, Markdown, JPEG, PNG, WebM and other files [ordinary resource records](../../src/publications/work.rs) in the author's separate `tn-works` collection. The IDS fixes a collection's definition on first use. Separating the collections preserves existing feeds and allows independent placement disclosure. Extend the desktop agent's publication option with these six record schemas in this collection only. Reading permissions stay independent.

Derive the work key from the SHA-256 digest of the SDK's compact JSON tuple of `tn/work/1`, the originating publication item, entry ID and reference name. Preserve that item through corrections. Other selections can reuse its address without deriving a new key. Sign a post as a UTF-8 value. Sign other works as Merkle streams with independent roots and fresh release material. The IDS can read the submitted work. Keep the original file, private name, protected links and keys out of the new record. Preserve the full bytes by default, including metadata. For a flattened photo, show the author the bounded rendering before signing a new PNG made from its visible pixels.

Use [existing intents](0057-desktop-intents.md) for editors and pickers. The [host](../../runtime/tn-app/src/desktop/publications/works.rs) resolves a returned token against its caller, owner and revision. Saving the work, storing blocks, releasing the work and announcing it in a selection have separate outcomes. Keep the work submission journal and most recent accepted address in the encrypted profile. Recover a missing reply against the signed record before trying another write. A restored address gives no assurance of current availability.

Give Reader page-local choices for the verified document. Bind each choice to the live reader and exact parent. A listing cannot authorize a target. On selection, check the addressed author's own release and show the verified cut, supplier and action before requesting blocks. A saved copy can be verified and opened locally with a historical label. Keep rendering passive. Run native image and recording parsers inside the [restricted decoder](0060-application-sandbox.md). Keep device handles, export paths and delivery credentials out of guest state.

For a [named Files share](../../runtime/tn-app/src/desktop/files/named.rs), keep the ordinary share address in the publication. The reader separately supplies a protected ticket. Recheck the signed share and item permission for the selected persona before opening a member. The share publisher and original work signer can differ. Keep their evidence distinct.

## Consequences

The author can decline a release after saving, or suspend one work while keeping its listing. Copies and keys already delivered survive suspension. The [two-installation check](../../tests/application-runtime/mixed.py) exercises these boundaries, media decoding, metadata removal and historical playback. [The portable interface](../architecture/host-interface.md) moves to 0.8.0 under the [pre-release rule](0006-pre-release-compatibility.md). Rebuild both hosts and the inspected components together.
