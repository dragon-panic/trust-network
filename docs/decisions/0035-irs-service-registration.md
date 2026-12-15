# 0035. Resolve public service profiles and endpoints through the IRS

Accepted on 2026-12-14.

Jo has an Archive provider's GUID and a block hash. The [client](../../crates/trust-client/src/lib.rs) originally asked the Identity Resolution Service (IRS) which Identity Data Service (IDS) hosts the provider's public descriptors, then asked that IDS for the endpoint. That discovery path requires a storage operator to maintain an IDS account. An outage at that IDS can make a working Archive unreachable to new clients.

## Decisions

- Extend [IRS recognition](0005-collection-resolution.md) with a public set of service registrations keyed by the offering identity. A subject can register zero or more exact, versioned profiles. Each profile lists supported [connection methods](0023-connection-methods.md). Several profiles may share an endpoint. The set describes services the identity operates. Its subscriptions, preferred suppliers and private collection assignments stay private.
- The identity signs its registrations for the selected network. The IRS verifies the recognized key, orders updates and withdrawals, and signs a fresh, request-bound answer containing the credential and current registrations from one subject snapshot. Keep changes to routes, keys and collection assignments independently revisioned. Require a new signature on registrations after key replacement.
- Treat the IRS as a specialized directory keyed by GUID. Its `identity-directory/1` profile retains network authority over recognition, recovery, visibility and conflicting evidence. A [general directory](0033-record-directory.md) can help discover potential suppliers by hash. Its advertisements cannot substitute for an IRS answer. Neither service needs the other to start.
- Follow the pinned network attachment to reach the IRS. For a known service GUID, verify the IRS answer, select the requested profile and connect directly. Bind the selected service profile to authenticated dispatch. Keep circuit admission and authorization for the requested operation separate from registration.
- Make public descriptor collection placement optional. An operator can publish richer descriptions in IDS and quote terms directly. This revises the required descriptor lookup in [ADR 0016](0016-context-preferences.md). Preserve credential and exact profile pins. If a participant explicitly pins a detailed descriptor, verify it before using that preference. A route change cannot silently replace a pinned statement.
- Keep [collection resolution](0005-collection-resolution.md) authoritative for item requests. An identity advertising an IDS does not thereby assign its collections to that service. A public service registration cannot redirect a read or write to another collection host.

## Consequences

An Archive provider can enroll, advertise a profile, change endpoints and serve blocks without an IDS. A client opening a share still requests the item from its assigned IDS first. If the reply contains an [Archive link](0032-ids-stream-references.md), the client resolves the supplier directly through the IRS.

Public service registrations reveal which profiles share an identity. Operators wanting independent identities can enroll them separately. The IRS now handles endpoint changes and carries more data in resolution answers. Bound the registration set and verify each method before attempting a connection.

The [acceptance scenarios](../../features/network/service_registration.feature) exercise this boundary with separate service processes.
