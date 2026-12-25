# 0082. Keep portable views typed and render them locally

Accepted on 2026-12-23. Extends [portable application behavior](0058-portable-host-interface.md) and [host authority](0030-local-application-authority.md).

[ADR 0102](0102-a2ui-compatibility.md) defines local A2UI interchange for these typed views.

[ADR 0084](0084-presentation-bindings.md) specifies the live control bindings.

## Problem

Mira sees one feed link. Before interface 0.10.0, [Publisher](../../applications/publisher/src/editions.rs) cut it into labels to fit terminal rows. A phone cannot reliably distinguish those fragments from separate messages. Conversely, the [terminal](../../runtime/tn-app/src/desktop/console/style/form.rs) guessed which controls belonged together. An application author needs to describe structure without assuming a device or acquiring control over the participant's approvals.

## Decision

Use bounded typed views in the [portable host interface](../architecture/host-interface.md). Carry intact values, groups, reading order, control identity and semantic actions. Keep geometry, widgets, local editing conventions and participant-selected themes in the host. Preserve the plain interaction path. Validate the complete view and its limits before accepting state or proposals. Reject missing required behavior. Version incompatible bindings explicitly.

Treat the renderer as part of the trusted installation. A theme supplies constrained local presentation data. A guest cannot install renderer code, style a protected prompt, read the clipboard or initiate a transfer through layout. Keep identity, verified consequences, confirmation input, cancellation and recovery under independent host control. Bind input to the live instance, displayed frame and current review. A redraw cannot authorize a change.

Allow a restricted [A2UI](https://a2ui.org/specification/v1.0-a2ui/) adapter at the rendering boundary. Map only supported semantics and explicit event fields. Keep catalog selection local. Do not expose the host's private model or a general function bridge. A returned action must pass the same validation as a native event. Keep the existing typed effects and service authority independent of presentation.

## Rationale and consequences

The [two-renderer trial](../experiments/application-presentation.md#one-composer-through-two-renderers) reproduced the composer action, including a multiline draft, with the Basic Catalog. The two screens differed in heading and status roles. A feed address survived as text but lost its copy behavior. A host needs the richer meaning before it selects a widget or an adapter. Report those gaps to implementers. Require an explicit local alternative for any essential behavior an adapter cannot preserve.

Hosts can implement the contract without a web runtime. The [comparison](../../experiments/local-applications/presentation/check.mjs) and its dependencies remain optional under [ADR 0071](0071-ordinary-checks.md). Verify the signed guests and independent comparison host separately. Replacing a theme or [Home](0057-desktop-intents.md) transfers no permissions.
