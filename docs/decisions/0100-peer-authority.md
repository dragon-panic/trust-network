# 0100. Choose one peer authority per network GUID

Accepted on 2026-12-24. Amends [scoped federation](0026-scoped-federation.md) and [sponsorship](0097-local-sponsorship.md). Replaces the attachment suspension rule in [ADR 0049](0049-irs-resource-store.md). Uses [stable command identities](0074-command-idempotency.md).

## Problem

Oaxaca and Portland claim the same network GUID with different keys. One workshop could accept Oaxaca for Jo's credential and Portland for Lee's placement. Both signatures verify, yet a link containing that GUID gives the reader no way to tell which community the workshop recognizes. Trying to join Portland also used to disable an existing Oaxaca attachment.

## Decision

Let each network operator choose one current credential for each foreign GUID. Reserve the network's own GUID for its own authority. Keep a private [IRS journal](../../services/directory/src/peers.rs) per peer GUID, shared across subjects, collections, both directions of federation and sponsored visits. The first approved operation records the exact credential at revision 1. Check each subsequent decision against that choice. A rejected rival claim cannot change it. An accepted decision can finish if the operator changes the choice after the check. If storage fails after the first choice, that choice survives for the retry.

Require an [explicit replacement](../applications/federation.md#check-or-replace-a-peer-authority) with the current revision and both keys. Keep the history for the installation lifetime. Scope agreement histories and revision checks to the complete credentials. A different authority cannot inherit the previous authority's evidence, revision sequence or mandate. Deliberately choosing the original key again makes its still-live decisions usable again. Existing local enrollments, direct seats and time-limited visits are independent local decisions. A superseded sponsor cannot renew them.

Keep a participant's [attachment](../applications/invitations.md#resolve-a-changed-network-key) separate from the operator's decision. Refuse a conflicting join, show both fingerprints and leave the installed attachment usable. Keep explicit replacement, independent fingerprint verification and endpoint approval. A replacement in a participant home cannot change an operator's peer choice.

## Rationale and consequences

A GUID-qualified link continues to resolve in the selected context. A [signed introduction](0092-network-introductions.md) and grants still bind the complete authority. Different communities can decide differently about a fork. To engage both branches as distinct networks in the same installation, one must use another GUID. No external adjudicator is required.

The [federation scenarios](../../features/network/federation.feature) exercise replacement. The [attachment scenarios](../../features/network/devices.feature) exercise conflicting invitations. Keep peer journals with the directory during [operator recovery](../../tools/tn-node/src/recovery.rs).
