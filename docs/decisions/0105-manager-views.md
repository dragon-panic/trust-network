# 0105. Open private management views in the host

Accepted on 2026-12-25. Extends [desktop intents](0057-desktop-intents.md), [application management](0086-application-releases.md) and [desktop budgets](0104-desktop-budgets.md).

[ADR 0108](0108-system-manager.md) moves the management destinations into the host.

## Problem

A participant may replace the program that organizes the desktop. A list of running applications can reveal private interests. A list of their providers can disclose relationships even when every document is encrypted. A manager also consumes a worker slot. The participant needs a way out when the last slot is occupied.

## Decision

Require the `applications` feature for local management views. Keep ordinary handler negotiation independent so a device without handlers can still offer the views. Use the existing [portable intent](../architecture/host-interface.md) to open a named desktop view. Require a fresh activation, View, Reference, an exact known schema and no input. The host returns an acknowledgement or refusal. It renders the data privately and owns every subsequent selection. Reserve these intents for host navigation. Never resolve them to an installed handler. Any compatible application can request the same views.

Keep [local observations](0077-local-activity.md) and resource readings inside the host. Filter by the active [network and persona](0090-network-personas.md). Show [saved services](0016-context-preferences.md) as local choices. Reading a view must never probe a supplier or spend money. The network chooser owns attachment selection. Each context change discards the previous page stack.

Separate recorded use from network configuration. Application Manager opens [Service usage](../../runtime/tn-app/src/desktop/management/infrastructure.rs) for the current session or a release the participant selected. Count only events attributed to an application release. Keep saved providers, connection settings, allocations and reservations in Network Manager. Provide independent host shortcuts for network and application controls so either view remains available at the worker limit.

Keep inventory disclosure under the signed list operation and participant consent. Retain the separate review operation and trusted confirmation for release changes. Bind live page actions to the selected instance and release. Keep caller and handler together. Closing a page cannot settle an unknown save or revoke an accepted provider operation.

## Rationale and consequences

Application Manager and Network Manager can organize these controls without receiving ambient monitoring authority. Another front end can choose different navigation. Rendering private measurements inside a third-party component would require a separate disclosure contract. Hosts without these views may decline the requests. Preserve F10 and the network picker independently of both guests. The [desktop checks](../../tests/application-runtime/managers.py) exercise the boundary.
