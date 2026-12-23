# 0077. Observe a caller's own work through the participant SDK

Accepted on 2026-12-22 for local session review and opt-in exchange. Extends [the participant client](0008-participant-client.md). The wider [application policy proposal](0072-application-permissions.md) remains open.

[ADR 0078](0078-runtime-tasks.md) distinguishes declared requests, admission, local approval and observed use.

## Problem

After a crash, a saved proposal proves the client prepared an instruction. The provider may have received it, refused it or never seen it. Even two deliveries of the same instruction can produce just one accepted edit. Showing a button press, a signature or an open circuit as an accepted edit would mislead the participant.

## Decision

Keep [typed observations](../../crates/trust-client/src/activity.rs) in the public SDK. The caller explicitly supplies one trace for its own action. Each session has a fresh identity and monotonically increasing sequence. The action and each attempt refer to their starting events. Keep local observations out of network statements, guest interfaces, reusable credentials and portable preferences.

Record a dispatch after the [transport](../../crates/trust-transport/src/lib.rs) writes and flushes the complete frame. A lost reply leaves the outcome unknown. For an IDS submission record the verified revision and signed envelope digest. Count matching acceptances once per network. An inspection of an earlier revision is a separate observation. The [lost reply test](../../tests/acceptance/tn/notes/retry.rs) compares the SDK's count with outbound requests, provider history and change notices.

For an item read grant, [the SDK](../../crates/trust-client/src/resources.rs) records the reader GUID, deadline and a separate correlation tag only after the IDS returns the expected reference. A withdrawal records the tag only after verifying the provider’s signed receipt for that grant. The tag is the SHA-256 digest of the UTF-8 text `activity/grant/1/` followed by the lowercase hexadecimal grant reference. It cannot be used as the grant reference. These observations can reveal a relationship. Keep them within the same private reporting boundary. [Exporting a file](../../applications/tn/src/records.rs) records a separate local result on the recipient’s installation. It sends no acknowledgment to the owner.

The host can identify its admitted guest. The signing agent authenticates its peer independently. Keep agent decisions separate unless the actual connection supplies evidence linking them. A caller's clock and action ID cannot establish this link. A report of a signature requires verification against the request. It implies no provider contact.

An explicit [private activity exchange](../protocols/activity.md) uses the [ordered IDS log](0073-ids-contributions.md). A device can prepare a producer statement without the owner's key. Keep signed submissions pinned to their original destination and authority. Keep the signing queue, delivery attempts and synchronization failures outside the reported actions. Only an authorized reader with the relevant stream keys can build a local review copy. Filter before retaining observations. Reviewing that copy requires no live connection.

## Rationale and consequences

The SDK already checks assignments and signed replies for both clients. It can observe the operation at that boundary without exposing plaintext to another monitor. Callers control recording, retention and display. A bounded [desktop session](../../applications/tn-app/src/desktop/observe.rs) can be reviewed locally. A [CLI capture](../../applications/tn/src/activity.rs) ends with the command. Each can lose observations. Show gaps, truncation and limited coverage.

Optional recording failure must leave the command result intact. Failure of the [mandatory agent audit](0013-participant-signing-agent.md) still withholds the signing reply. Failure to save a required [pending instruction](0074-command-idempotency.md) still blocks submission. The [desktop restart tests](../../tests/application-runtime/notes.py) exercise these boundaries independently. Session history can disclose relationships and timing. Keeping or sharing a copy outside the session is a separate decision.
