# 0024. Separate public attachment from enrollment

Accepted on 2026-12-13.

[ADR 0052](0052-reader-attachment.md) extends this decision to a restricted attachment service over a configured LAN link.

[ADR 0100](0100-peer-authority.md) keeps a verified attachment active when another invitation claims the same network GUID with a different key.

A participant needs the same directory pin whether joining their own network from a second installation or using an independent operator. A public invitation can be copied by anyone. Receiving it must disclose no persona inventory or imply authority over a participant.

## Decisions

Use [one public invitation](../../crates/trust-client/src/invitation.rs) for text files, links and QR codes. Include a version, issuer credential, [connection method](0023-connection-methods.md) and optionally an expiring enrollment reference. Require a comparison through a trusted channel and a live challenge to the pinned directory before installing. Keep the installed authority separate from local persona choice, registration, circuit admission, grants, key transfer and recognition of peer records. A changed location for the same pin needs explicit approval.

## Consequences

Another installation can join with an empty agent, or retain existing identities and a selected home. An operator cannot push keys to that installation. An existing credential works only where already recognized. Operators can issue an invitation without maintaining a device registry. The local method requires shared IPC access, including for a scanned invitation.

## Enrollment evidence

Serialize each offer's decisions in a [separate operator stream](../../tools/tn-node/src/requests/offers.rs). Bind the reservation to the signed application, public credential, issuer and offer ID. Only an unexpired available offer can be reserved. Withdrawal and reservation compete for the same decision. The reservation is the approval cutoff. Keep it across interruption, so a retry completes only the same registration. Return a signed decision. Admission remains separate from this restricted enrollment.
