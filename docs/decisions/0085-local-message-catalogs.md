# 0085. Choose application translations separately from approvals

Accepted on 2026-12-23. Extends [typed presentation bindings](0084-presentation-bindings.md) and [participant rules](0079-participant-rules.md).

## Problem

Mira wants to install a Spanish translation of a signed application without giving the translator an opportunity to replace the program or redefine what she will publish. The [catalog trial](../experiments/presentation-catalogs.md) accepted a grammatically complete claim that publication meant saving privately in both formats.

## Decision

Use versioned message references in the [guest interface](../../applications/guest-kit/wit-host/host.wit). An application identifies the label to replace within a frame, a stable key and named typed arguments. Control IDs continue to route events. Keep default templates, examples and translator context in a signed inventory. Resolve text offline in Rust. Check both the guest frame and the result. Preserve the original field values, identifiers and addresses. Reject attempts to translate a protected group.

For the English and Spanish trial use the small [typed table](../../crates/trust-app-runtime/src/messages.rs). Treat a [translation](../../applications/tn-app/src/desktop/language.rs) as bounded data. Require a separate local choice of translator key and verify the signature, application identity, inventory digest, language and revision. A new release may use the same compatible inventory. A pack cannot supply permissions, shortcuts, control IDs or host messages.

Keep the authority's actual request and its approval separate from every translation. Render public terms from the checked binding. A redraw retires the previous input ticket. If a trusted translation is missing, identify the fallback language. If the host cannot present the terms completely, allow cancellation and withhold approval.

## Rationale and consequences

Simple substitution and two plural forms cover this trial. Checking every argument before showing a view gives more predictable failure behavior than the Fluent prototype. More complex grammar may justify a different catalog behind the same message contract. Signing the inventory and keeping translations outside the application avoids a new installation approval and a change of rule scope for each language. Choosing a translator still requires judgment about their words.
