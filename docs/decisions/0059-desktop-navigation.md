# 0059. Bind navigation to the host's selected shortcuts

Accepted on 2026-12-21 following the 2026-12-20 trial.

[ADR 0084](0084-presentation-bindings.md) specifies the live control bindings.

A Home can label and order its buttons differently from another Home. Using a button number to dispatch an application would give a replacement the wrong destination. Supplying page state to draw the sidebar would disclose a draft before the author chose to share it.

## Decisions

The [host](../../applications/tn-app/src/desktop.rs) supplies a list of selected shortcuts to a navigation instance. It accepts a navigation proposal only from a current activation in that instance and resolves the supplied shortcut in the live context. It keeps control IDs local to a frame. Return acknowledgement or refusal to the navigation view. Never return the destination's contents.

Use the [versioned trial world](../../applications/guest-kit/wit-host/host.wit) for the additional types. A change to a WIT variant changes the generated binding even for a guest that ignores the new case. Negotiate optional operations within this version. Keep the [admission and prompt rules](0030-local-application-authority.md) for all components.

## Consequences

[Two Homes](../../tests/application-runtime/desktop_check.py) can use different control IDs and private formats. The host retains a fallback when a package fails. A local launch needs no protocol change. [Independent hosts](0058-portable-host-interface.md) must implement the same disclosure rule when they advertise navigation.
