# 0092. Sign the network authority in every circuit introduction

Accepted on 2026-12-24. Amends [restricted openings](0075-profile-capabilities.md), [network personas](0090-network-personas.md) and [recovery bootstrap](0027-recovery-service.md).

## Problem

Two independent issuers can use the same network GUID. If they also recognize the same participant and supplier credentials, an introduction naming only the network GUID could pass admission at either. A participant intending to open a service at Home could be introduced at Workshop instead.

## Decision

Sign the complete network credential in [`ncs/connect/2`](../../crates/trust-protocol/src/lib.rs). The client uses its selected pin. The agent compares a scoped handle with the full signed network credential. A provider chooses among its own configured pins and checks an exact match before asking the selected network for admission. Local admission and the remote IRS verify that match independently. Within an agent policy, restrict a connect rule by its full `issuer` credential. The separate `network` GUID scope remains for operations that carry only a network identifier. Keep the service credential, service profile, mode and ephemeral recipient in the introduction. The welcome's request digest binds the new fields.

Use the same signed form for [recovery](../protocols/recovery.md), direct reader attachment and transit management. These endpoints compare the authority to their own configured credential before applying their existing bootstrap rules. The caller can still introduce a fresh key before enrollment.

## Consequences

The opening discloses the network public key alongside its GUID. Encrypted frames and the private limit exchange keep their current formats. The [pre-release policy](0006-pre-release-compatibility.md) permits replacing the old form across clients and hosts together. See the [collision test](../../tests/integration/authorization/opening.rs) and [independent vectors](../../interop/identity_resources.py).
