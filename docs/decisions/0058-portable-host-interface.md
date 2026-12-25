# 0058. Specify the application interface independently of the host

Accepted on 2026-12-21.

[ADR 0105](0105-manager-views.md) defines the private management views and their navigation boundary.

[ADR 0104](0104-desktop-budgets.md) keeps desktop scheduling and resource observations local.

[ADR 0103](0103-list-on-open.md) permits an optional list activation after direct launch.

[ADR 0102](0102-a2ui-compatibility.md) defines local A2UI interchange for these typed views.

[ADR 0096](0096-private-channel-apps.md) applies these boundaries to shared channel views.

[ADR 0086](0086-application-releases.md) defines the signed release contract and two operations for application management.

[ADR 0078](0078-runtime-tasks.md) separates signed text permissions from interface support.

A participant can replace [Home](0057-desktop-intents.md) yet still depend on a particular runner. If every editor understands our terminal commands, local paths and worker pipes, a phone developer must reproduce our Linux installation or persuade every editor author to port their software.

## Decisions

- Use one versioned local interface for portable sandboxed applications across independently implemented hosts. Publish the [WIT definition](../../guest-kit/wit-host/host.wit), [behavioral contract](../architecture/host-interface.md) and compatibility cases together. Start with the exact draft version. [Pre-release compatibility](0006-pre-release-compatibility.md) still applies.
- Specify semantic input, views, state, proposed effects and their outcomes. Keep process boundaries, engine, language, rendering toolkit, transport between worker and host, and platform integration local. Use the same interface for the reference desktop and independently authored applications.
- Separate required and optional features from permission. Reject missing requirements before disclosing state. Allow a local refusal even when an operation is supported. Preserve [host authority](0030-local-application-authority.md) and [independent resource access](0034-sandbox-storage.md) across implementations. Changing hosts transfers no local grants or live references.
- Require independent implementations to demonstrate the same guest behavior under the same inputs and policy. Two front ends sharing a dispatcher test presentation. An independent host must implement its own validation, authorization and lifecycle. Evaluate its isolation and deployment assumptions separately.

## Consequences

A developer can target the common controls and add explicit requirements for specialized work. A small host may support only the core. Participants need to see which features a package requires and which the host supplies. Choosing a host remains a trust decision because that software handles private data and decisions.

The [two-host comparison](../experiments/local-applications.md#portable-desktop-trial) ran the same Caller and Notes components without translation. The [Linux sandbox](0060-application-sandbox.md) has additional installation requirements. The interface remains pre-release. This decision establishes no new network protocol or stable binary interface.
