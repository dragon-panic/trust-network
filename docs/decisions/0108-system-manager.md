# 0108. Keep System Manager in the desktop host

Accepted on 2026-12-25. Amends [private management views](0105-manager-views.md), [the disposable desktop](0106-disposable-desktop.md) and [the application inspector](0107-application-inspector.md).

[ADR 0109](0109-application-limits.md) scopes individual worker, CPU and background playback limits to one selected release. [ADR 0110](0110-system-manager-switching.md) covers switching between System Manager and guest applications.

## Problem

With the last worker occupied by an editor, opening a manager guest to free a worker can itself fail. Following a save to a provider also crosses the boundary between application and network views. Reconstructing the selection from a row number after another event arrives can show a different request.

## Decision

Give the [host inspector](../../runtime/tn-app/src/desktop/inspector.rs) one full workspace with Applications, Network and Activity. Use the same bounded session and display bindings for the compact inspector. Keep the foreground page and pending invocation separate from the investigation. Bind events by sequence within the active context and worker controls by instance, generation and release. Retire private state on context change. A one-message preview belongs only to its compact inspection.

Keep the [management intents](0105-manager-views.md) and their feature checks. A guest can request a view and receive an acknowledgement or refusal. Inventory disclosure still needs its own approval. The host may show local inventory and measurements directly. Online checks and release changes remain separate decisions.

Migrate [saved shortcuts](../../runtime/tn-app/src/desktop/sidebar.rs) before checking package availability. Replace the first built-in Observer or exact retired manager release with the single host destination. Preserve explicit removals, unrelated pins and the Applications launcher. Never inherit guest grants.

## Rationale and consequences

Following a circuit identity and returning to a specific submission requires only local evidence. Keeping this navigation inside the host makes recovery possible even with a failed Home. Operators can remove the two [independently installed packages](0087-application-builds.md) without replacing any participant application. The [manager checks](../../tests/application-runtime/managers.py) exercise worker controls, private activity and context changes.
