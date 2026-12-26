# 0109. Set application limits within the desktop budget

Accepted on 2026-12-25. Extends [desktop budgets](0104-desktop-budgets.md) and [System Manager](0108-system-manager.md).

## Problem

A participant can inspect Notes while Quill is in front. Changing a shared profile to restrain Notes also restricts Quill and Home. Using the foreground page to choose a target can change the wrong application.

## Decision

Keep the [desktop budget](../../runtime/tn-app/src/desktop/capacity/menu.rs) shared. Bind [app limits](../../runtime/tn-app/src/desktop/inspector/limits.rs) to the selected signed release in this network and persona. Share its worker limit, CPU ceiling and background playback choice across all its pages. Display both the chosen value and the effective limit.

Keep overrides in the desktop process across worker teardown. Clear them when the context changes or the desktop exits. Another release starts with the desktop defaults. Keep the settings and the controls in the host.

## Rationale and consequences

Closing and reopening a worker cannot recover a larger allowance. A participant can lower the worker limit without losing an open draft. Admission checks the limit before loading private state. The [scheduler](../../crates/trust-app-runtime/src/resources/mod.rs) preserves CPU time already charged and redistributes spare time within the admitted mode. A turn can still finish over its target. Existing limits on replies, cancellation, memory and authority remain in force.

The [resource checks](../../tests/application-runtime/resources.py) exercise two pages of one release, a second editor, a stale selection and a reset. The [manager checks](../../tests/application-runtime/managers.py) change profiles while a release has a lower or higher CPU ceiling.
