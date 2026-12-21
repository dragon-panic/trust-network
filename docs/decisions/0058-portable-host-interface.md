# 0058. Specify the application interface independently of the host

Proposed on 2026-12-20.

A participant can replace [Home](0057-desktop-intents.md) yet still depend on a particular runner. If every editor understands our terminal commands, local paths and worker pipes, a phone developer must reproduce our Linux installation or persuade every editor author to port their software.

## Decisions

- Define an optional, versioned local interface for independently implemented hosts and guests. Publish the [WIT definition](../../experiments/local-applications/wit-host/host.wit), [behavioral contract](../research/host-interface.md) and compatibility cases together. Start with the exact draft version. [Pre-release compatibility](0006-pre-release-compatibility.md) still applies.
- Specify semantic input, views, state, proposed effects and their outcomes. Keep process boundaries, engine, language, rendering toolkit, transport between worker and host, and platform integration local. Use the same interface for the reference desktop and independently authored applications.
- Separate required and optional features from permission. Reject missing requirements before disclosing state. Allow a local refusal even when an operation is supported. Preserve [host authority](0030-local-application-authority.md) and [independent resource access](0034-sandbox-storage.md) across implementations. Changing hosts transfers no local grants or live references.
- Require independent implementations to demonstrate the same guest behavior under the same inputs and policy. Two front ends sharing a dispatcher test presentation. An independent host must implement its own validation, authorization and lifecycle. Evaluate its isolation and deployment assumptions separately.

## Consequences

A developer can target the common controls and add explicit requirements for specialized work. A small host may support only the core. Participants need to see which features a package requires and which the host supplies. Choosing a host remains a trust decision because that software handles private data and decisions.

This proposal establishes no new network protocol. It leaves the [existing Linux runner](../applications/tn-app.md), private fixture interfaces and platform admission policies in place. The [application platform trial](../../plans/application-platform.md) will test the draft before a stable interface is proposed.
