# 0084. Bind displayed actions to their live targets

Accepted on 2026-12-23. Extends [navigation](0059-desktop-navigation.md), [typed views](0082-application-views.md) and [feed setup](0083-feed-setup.md).

## Problem

Two feeds can read “Canal personal”. Changing the English heading in the [composer trial](../experiments/presentation-composer-baseline.md) caused the host to infer the address of a named feed. A correct proposal for the built-in feed then failed verification. On a [narrow screen](../experiments/presentation-terminal-baseline.md) two Home buttons with identical text moved the current-page indicator to the wrong button. In [Files](../experiments/presentation-window-baseline.md) a translated answer could silently skip an edit.

## Decision

Carry the relationships in the [versioned guest frame](../../applications/guest-kit/wit-host/host.wit). A navigation binding pairs a live button with a shortcut from this instance. A public post binding pairs a button and a multiline field with a destination. The operation fixes the audience to everyone. Check the whole view, supply protected text in the host and compare the proposal with the binding in the frame that the participant activated. Preserve the independent authority and recovery checks in [ADR 0083](0083-feed-setup.md). Reject conflicting relationships or a substituted operation. A local edit or redraw confers no authority.

Keep the original destination discriminant and exact name bytes. Give labels and field values independent byte limits under one aggregate limit. Render accessible relationships from the verified field ID and host explanation. Keep Files questions and decisions typed through the window channel. Translate line commands at the console boundary.

## Rationale and consequences

A dictionary of recognized captions would still make a translator responsible for identifying a feed. Reserving button numbers would make two independent authors coordinate implementation details. Separate bindings let the [runtime](../../crates/trust-app-runtime/src/view.rs) and [comparison host](../../tests/architecture/compat/src/presentation.rs) check one bounded list and keep ordinary controls simple.

Bindings introduced world 0.11.0. [Application messages](0085-local-message-catalogs.md) advance it to 0.12.0. Rebuild, inspect and admit packages for that world before disclosing state. A release digest change also changes the scope of saved rules. Neither control identity nor installation authority travels in a language preference. No new service, operating system interface or device operation is required.
