# 0029. Keep the AV1 and Opus delivery profile in Kerux

Accepted on 2026-12-13. [ADR 0070](0070-webm-delivery.md) moves the editions, segment map and delivery out of the application.

An author can encode a film once and make that copy available through several providers. Each viewer has to decode it. Kerux needs a format that permits a cold seek to one encrypted range and continuous presentation after a provider change. The application runner should be able to present the same media from a local file.

## Decisions

Use one WebM rendition with AV1 Main 8-bit 4:2:0 video and Opus audio. Bind the profile to the signed Kerux edition schema. Replace both MPEG-TS schemas under the [pre-release policy](0006-pre-release-compatibility.md). The [archive edition](../../capabilities/webm/src/lib.rs) and [indexed edition](../../capabilities/webm/src/indexed.rs) retain their separate storage layouts. Keep the network, CAS and SDK independent of codecs and rendering.

Every cut carries identical WebM initialization bytes followed by its own clusters on the film timeline. This follows the [WebM initialization and media segment model](https://www.w3.org/TR/mse-byte-stream-format-webm/). Store and account for each complete cut. Emit initialization once for a fresh selection. Preserve its digest in the [output checkpoint](../../capabilities/webm/src/progress.rs) and append only clusters when continuing that selection. Simply concatenating complete WebM files can make a decoder stop early.

## Consequences

A standalone seek carries the track information it needs without a second purchase. Redundant headers increase storage and delivery slightly. The signed logical byte count can exceed continuous output length. Republish pre-production media and update references to the newly signed editions. Existing ciphertext, grants and watchlist pins cannot be reinterpreted under a different schema.

[Framing checks](../../capabilities/webm/src/webm.rs) enforce a narrow container profile. A trusted source is still required for the lab's external decoder examples. Format checks and signatures cannot make a decoder safe for arbitrary input. Kerux owns publication and delivery policy. The proposed runner can expose a generic presentation operation and independently decide which formats and output devices it can safely use.

[Playback guide](../experiments/media-streaming.md#webm-cut-format) · [Indexed scenarios](../../features/applications/indexed_media.feature) · [Archive recovery scenarios](../../features/applications/media.feature)
