# Application Manager and Network Manager

**Completed 25 December 2026** · Superseded by [System Manager](system-manager.md) · [Upgrade instructions](../docs/architecture/migration.md#system-manager)

A note takes a long time to save. Mira wants to know whether the editor is waiting for the processor or a provider. She should be able to follow the editor into its network activity without revealing her other work to an application she just installed.

Build on the [desktop](../docs/design/trust-network-desktop.md), [allocations](../docs/design/trust-network-resources.md), [connectivity](../docs/design/trust-network-connectivity.md) and [worker measurements](../docs/experiments/runtime-resources.md). Keep both applications replaceable. Keep the [trusted controls](../docs/decisions/0105-manager-views.md) available when an application fails.

## Handoff

This record describes the two guest packages tested at the time. See the current [participant guide](../docs/applications/managers.md) and [runtime checks](../tests/application-runtime/README.md) for their host-owned replacement. The [private view contract](../docs/architecture/host-interface.md#private-management-views) still uses the existing WIT and the application-management feature. General handler support remains independent.

- The signed Applications package kept its identity. NetworkManager signed an empty operation list. Each could be installed separately. Neither was required for startup.
- Application Manager shows recorded service use across releases or for a selected release. Network Manager owns general network configuration and allocation views. The host accepts the [usage request](../docs/architecture/host-interface.md#private-management-views) without passing service records to a guest.
- A large inventory and a 4,000-byte link exhausted a restricted turn. The host now pages the list and the guest accepts links up to 2,000 ASCII bytes. With ten 114-byte labels, a continuation and a full link, the highest observed turn used 168,858 of 200,000 fuel units.
- In the launcher, a two-slot desktop retained the same Notes page through suspension. In a separate close trial, an old answer failed. A fresh one freed the slot. Another run followed a real list request to its IDS and switched to the local desktop. The attachment and its observations disappeared from view. The offline run showed the saved service pin with session recording disabled.

The [form comparison](../docs/experiments/a2ui-compatibility.md#signed-applications) matched all 21 packages. GTK recovered the Reader draft and cancelled a network switch. The independent guest and native builds, compatibility, installed applications, release distribution, isolation, activity, Notes, resource, manager, development and architecture checks passed. The trusted views stay available at the worker limit. Live remote capacity and aggregate charges remain unknown.

## Completed acceptance checks

- [x] Extend the signed Applications guest into **Application Manager**. Retain the release identity and the separate requests for inventory and review. Cover reviewed local packages as well as participant installations. Show version, signer, offline status, permissions, storage and update information where available. Exercise refusal, launch, offload and recovery. Never return a draft to the manager.
- [x] Show live pages under their release with observed CPU, wait, memory, budget, delay and playback. Inspect, favor, suspend, resume and close a selected page. Preserve the draft through suspension. Warn before closing, expire stale selections, keep invocation pairs intact and retain host recovery at the worker limit. Opening ten pages must still buy one CPU share.
- [x] Ship **Network Manager** separately. Show the selected connection, pinned services, storage and delivery limits, observed application traffic, available evidence about compute and costs, and a way to choose another network. Follow a running application to its own traffic. Distinguish configuration, attempts, replies and missing measurements. Check offline use, a real provider interaction and a change of context.
- [x] Use bounded local views. Opening a view contacts no provider and grants no access to observations. A guest may ask to show the network chooser. Only the participant selects a destination. Reject extra input, wrong access, unknown sections and stale controls. Use the same host decisions from text and GTK.
- [x] Exercise both signed packages in [desktop checks](../tests/application-runtime/), add an [acceptance scenario](../features/applications/), reproduce the packages and verify independent builds, compatibility and architecture. Publish the participant guide, interface and limits. Record the results in the handoff.

## Scope for later work

The desktop manages local instances. An accepted remote job can outlive a window. Adding a provider contract for moving that job, buying capacity, changing a route or establishing total spend requires evidence and authority from the provider. The first network views use what the participant already has. They cannot discover a global topology or infer an idle supplier from silence.
