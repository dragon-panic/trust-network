# 0049. Keep IRS decisions in the authority's own subject stream

Accepted on 2026-12-17.

[ADR 0091](0091-subject-status.md) adds the subject’s admission status to this stream.

[ADR 0100](0100-peer-authority.md) supersedes the suspension rule below. A rejected invitation leaves the installed attachment active. Independent verification and explicit approval still govern replacement.

A network can describe a credential or placement as a resource under its own identity. Using a normal IDS to decide whether the operator can read or sign that resource would require the answer before the authority could start. We tested whether the resource format still earns its cost with the storage engine inside the IRS.

## Decisions

- Keep [the subject stream](../../services/directory/src/lib.rs) as the one authoritative history of recognition, placement, service registration and scoped federation. Preserve the signed registrations, recovery evidence and consistent lookup snapshot. Share the local event store with other services. Keep generic IDS submissions out of this path.
- Retain [the test profile](../../services/directory/src/resource_trial.rs) for comparison. It puts each complete event and a network-signed resource committing to it in the same append. The network owns the collection, the subject selects the item and the stream position orders decisions. Only the IRS command handlers can submit events. Opening the store needs the local pin. Neither variant contacts an IDS, mirror or introduction service during startup.
- Keep attachment changes local. A new endpoint for the same issuer needs approval under [ADR 0024](0024-invitations.md). A conflicting key for the same GUID suspends use of that attachment until the participant confirms the existing pin or explicitly replaces it after independent verification. Keep prior credentials for historical evidence. No record served by the proposed issuer can approve the replacement.

## Consequences

The [comparison](../../experiments/publications/irs.txt) exercises enrollment, competing assignments, a service registration, rotation, recovery, restart and scoped federation. Both stores produce the same signed answer. One of two concurrent assignments wins. For five events the control used 8,464 bytes and the resource profile used 13,504. Ten signed reads including replay took 177 ms and 471 ms respectively in this local run. The extra envelope increases replay and storage work, leaves the same command handlers in place and still requires an isolated bootstrap path. Keeping the control avoids a second signing operation on each append and a dependency from the IRS to the IDS. The test profile uses a local resource envelope and does not measure a remote IDS.
