# 0093. Keep channel decisions at the workshop and posts at each author

Accepted on 2026-12-24. Extends [publications](0046-publications.md), [individual works](0068-individual-works.md), [community access](0069-community-access.md), [IDS contributions](0073-ids-contributions.md) and [direct groups](0089-network-grants.md).

[ADR 0096](0096-private-channel-apps.md) applies these boundaries to shared channel views.

## Problem

Jo replies to Mira's photograph while they use different providers. They need to agree on a reply target without either speaker controlling the other's copy. A subscriber catching up after a withdrawal needs the signed explanation of the gap. Giving them the old ciphertext can also give them the picture if they have kept Friday's key.

## Decision

Use a restricted profile at the existing IDS. Pin the workshop credential and a fresh channel GUID. Have the workshop sign each successor definition, including the permitted actor, policy, ordering, retention terms and commitments to the topic and content key. Restrict a moderator to presentation and moderation changes. Keep access to the protected fields separate from discovery. The operator holding those fields is trusted with plaintext and knows the timing and identity of requests.

Have the author's assigned IDS check a current workshop decision before accepting the author's signed record. Bind that decision to this network, channel, author, source and policy revision. A fresh operation uses a fresh check. A checked operation can finish at its cutoff. Stop new publications while changing the audience. Retain the ordinary provider acceptance and network evidence. Use one private collection per author and channel so its [handoff](0005-collection-resolution.md) preserves the author's stream. The ordered contribution log in ADR 0073 serves several writers under one owner. Here each owner writes their own sequence and the reader merges the sources.

Give an event a fresh [operation identity](0074-command-idempotency.md) before dispatch. Pin replies and withdrawals to the exact event. A correction preserves the work ID and advances its revision. Allocate that ID before choosing a destination. This leaves the existing public selection-derived addresses unchanged. Use authenticated encryption before payload storage. Bind the ciphertext to its address. Store a retractable attachment separately and keep only its commitment in the event. Check withdrawal on every source request including byte ranges. A provider can retain bytes outside this agreement. Copies already delivered remain with their recipients.

The [local operator](../../tools/tn-node/src/requests/workshop.rs) can hold both workshop and group keys in separate files under a common trusted installation. Its console approves a proposed class and the source list. An approved removal first freezes access, then closes old discovery permissions, changes the roster and distributes new topic rights. Only after those decisions does it release the new key and resume. Persist the exact proposal and replacements for a retry. Leave publication frozen on an incomplete transition. Each layer can also be operated separately through the protocol. Never put either signing key in a participant application.

## Rationale and consequences

Two senders can progress independently while their providers can reach the access authority. The descriptor stays unchanged during a conversation. A topic watch helps a reader find changes. Known sources remain useful during a discovery outage. A reader needs an explicit gap for missing sources and bounded work for broken reply links. Hiding in a moderated view, withdrawing at the source and retiring a channel have different effects. Mirroring or offering a separately retained copy requires another decision.
