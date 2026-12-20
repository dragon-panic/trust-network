# 0050. Separate a signed destination from local carriage

Accepted on 2026-12-19.

A collection owner can change carriers while leaving an edition, provider and assignment in place. An advertised filesystem path means something different on the reader's laptop. Even a service entitled to register a profile has no authority to pick a file or socket on that laptop.

## Decisions

Extend [connection methods](0023-connection-methods.md) with `tn-route/1`. The endpoint is an opaque, canonical lowercase GUID. A signed [registration](0035-irs-service-registration.md) lists methods in preference order. A [placement](0005-collection-resolution.md) contains one locator, with the serialized method as its access point. Verify the original signed evidence before interpreting either. A registration cannot override a placement.

The participant's runtime supplies a [route table](../../crates/trust-transport/src/routes.rs) for a pinned network credential. Match the exact service credential, profile and destination together. Only local configuration supplies a contact for this tuple. A routed attachment cannot select a FIFO from a registration or locator, even if the runtime maps its approved destination to an operator's FIFO. Local-only attachments retain their trusted operator paths. No table, contact or executable travels with a signed assignment.

Keep [client calls](../../crates/trust-client/src/lib.rs) in terms of the actor, network, service and exact profile. A caller may shorten the absolute deadline, raise the minimum payload rate or reduce the spending ceiling. The default allows no new spending. Route selection and further transport checks belong below the application.

## Consequences

Changing a contact leaves the signed placement intact. Replacing a service key requires a matching local rule. Loading a routed pin without installing its local table cannot open a connection. Distinguish an unsupported list, denied route, unreachable contact and explicit refusal. A refusal ends the attempt. The [device scenarios](../../features/network/devices.feature) exercise both policies against the same signed registration.
