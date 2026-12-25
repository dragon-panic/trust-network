# 0102. Exchange A2UI views through a typed native presentation model

Accepted on 2026-12-24. Extends [the portable host contract](0058-portable-host-interface.md) and [typed views](0082-application-views.md). See the [implementation and migration plan](../../plans/a2ui-compatibility.md).

## Problem

An author can describe an editor in A2UI. A participant wants to use it in the same terminal as Notes, with the same theme and keyboard conventions. In the other direction, an independent display needs to understand a signed guest’s form. Our [Publisher trial](../experiments/application-presentation.md#one-composer-through-two-renderers) mapped a single section outwards. The comparison lost heading and status roles and relied on known button numbers. It cannot establish either general import or a faithful exchange of complete views.

## Decision

Specify a bidirectional [A2UI 1.0](https://a2ui.org/specification/v1.0-a2ui/) profile for application presentation. Publish the supported Basic components, bindings, updates and events. Give additional semantics a distinct [catalog identity](https://a2ui.org/concepts/catalogs/). Require independent examples in both directions before advertising support. A consumer that cannot convey a required interaction must decline that view.

Use one bounded typed model for the [guest interface](../../guest-kit/wit-host/host.wit), native displays and interchange. Keep native rendering, accessibility, editing conventions and participant themes local. Applications can use typed constructors. Translating a view to JSON is necessary only when exchanging A2UI messages. Keep upstream rendering libraries out of the shipped dependency graph.

Export the validated presentation after [local translation](0085-local-message-catalogs.md). Keep private application state, credentials, live capabilities and reviews inside their existing boundaries. A surface can describe an action. Only the host can connect it to an admitted instance and check [the current binding](0084-presentation-bindings.md). A standalone imported form has no service authority.

Allow later catalogs to describe optional components requiring separate host capabilities. For a [drawing area](../../plans/a2ui-compatibility.md#leave-room-for-graphics), exchange its description and accessible alternatives. Keep live handles, drawing batches and frame scheduling outside A2UI. The [graphics experiments](../../plans/graphical-applications.md) will inform a separate decision about the drawing interface and worker lifetime.

## Rationale and consequences

The same text can name two different feeds. Copying the label and assigning a click handler would lose the distinction. Preserving the action relationship lets a native display present the form while the host checks the actual destination. The same separation protects a read-only address and keeps a guest’s Save button distinct from a host approval.

Maintainers take responsibility for catalog versions, local edit synchronization and compatibility tests. Full fidelity may require the extended catalog. Some independent renderers will support only the Basic subset. Keep existing [turn validation](../../runtime/tn-app/src/desktop/console/turn.rs), [service checks](../../tests/application-runtime/presentation.py) and [independent host cases](../../tests/architecture/compat/) in the acceptance criteria.

The [independent producer](../../tests/application-runtime/a2ui_import.py) supplied the same shopping list to line, terminal and GTK displays. The [independent consumer](../../guest-kit/compat/a2ui/consumer.py) reconstructed complete Notes and Publisher forms. In the [signed exchange](../../tests/application-runtime/a2ui_export.py), a new status after editing Notes required a fresh Save click. Declining kept the draft. Replaying a consumed ticket caused no extra write. Both trials use the [versioned subset](../../guest-kit/compat/a2ui/README.md) and the existing guest world.

Expose signed projections only through an explicitly chosen trusted display. The [Linux test stream](../architecture/host-interface.md#local-a2ui-interchange) carries a snapshot alongside private window data. Only the nested projection belongs in the interchange. Incoming producer forms use separate local pipes with no installed guest. Neither path establishes a remote agent connection.
