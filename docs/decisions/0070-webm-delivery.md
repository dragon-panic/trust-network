# 0070. Separate WebM editions from the services that deliver them

Accepted on 2026-12-21. Amends [WebM editions](0029-kerux-webm.md) and [paid playback](0062-screening-approval.md) under the [pre-release rule](0006-pre-release-compatibility.md).

## Problem

A household, an Archive and the reader's local cache can supply the same cut. The cut has one duration and byte range. The three sources have different authority, costs and evidence. A new file format or player should have no say in the maximum price Jo approved.

## Decision

[WebM](../../capabilities/webm) owns the two signed editions, playlist import, range validation, initialization check and output checkpoint. Use `media/archive-webm-av1-opus/1` for the bounded Archive object and `media/indexed-webm-av1-opus/1` with `CasV1` for the indexed object. Authenticate the exact edition, root, length and ordered partition before requesting a cut. Preserve the initialization digest across resume. The caller supplies a source for the selected blocks. Native decoding and device access stay in the restricted presentation path.

[Media delivery](../../capabilities/media-delivery) owns admission, metered transfer, zero-price stock access, funded indexed delivery and recovery. Bind an indexed purchase to the signed edition and a custodian-enforced limit. Keep the paid `membership/1` profile and its receipts distinct from [current club membership](0069-community-access.md). Use `SwarmV1` for the household decision envelope. Verify fresh authority for issuance. The operator can check delivery receipts while the key service is down. Neither the SDK nor the desktop runtime hosts these services.

Use the existing IRS and IDS profiles for operator requests and `tn/operators/1` for the local attachment. Keep the experimental catalog in service fixtures. Its commands are outside the reference permission catalog. Participant listings use [publications](0046-publications.md). The receipt and membership schema names follow their owning services. Regenerate pre-release offers, attachments and editions together. A projection with the old digest must rebuild from the journal.

Preserve the [CAS associated data](../protocols/merkle-archives.md#check-a-path) byte for byte. Those bytes authenticate every existing encrypted block, including personal files. Changing them would make retained ciphertext unreadable under its existing address. The historical string is a wire constant with no service, program or installation requirement.

[Portable interface 0.9.0](../architecture/host-interface.md) removes the screening request. A player can propose presentation of a bound recording. In the service exercise the host resolves that binding and offers the available delivery operations. Each disclosure, payment and reconciliation still requires a separate decision. Only the exercise build supplies the metered and cache adapters. The participant installer adds just the presenter and decoder for playback.

## Consequences

The [test package](../../tests/fixtures) owns the process fixture, catalog, watchlist example and two source adapters. Enable `service-fixtures` explicitly to run independent operators. Neither normal workspace builds nor participant installations produce a media service executable. Keep the reviewed [desktop packages](../../applications/guest-kit/fixtures) with the guest kit. The installer can operate without the experiment tree.

The [indexed scenarios](../../tests/acceptance/media/indexed.rs) publish a cut list and exercise cache and output directly. The [paid cases](../../tests/acceptance/media/purchase.rs) buy an edition, force uncertain outcomes and compare the signed statement and balances. The [network lab](../../tests/netlab/README.md) uses the same WebM reader with a different supplier policy. These exercises can change service arrangements without changing the cut format.
