# 0103. Show recent notes on direct launch with remembered access

Accepted on 2026-12-24. Extends [collection permissions](0101-notes-access.md) and the [portable host turn](0058-portable-host-interface.md).

## Problem

A returning participant already allowed the editor to list notes. Opening the editor showed a blank page and required another click to see any saved work. Issuing a service request on every opening frame would also affect previews, invocations from another application and recovery.

## Decision

A [signed declaration](../../crates/trust-app-runtime/src/admission/declaration.rs) can name one button with `list_on_open` if it explicitly requests `list-items` for the collection. The first guest turn stays free of effects. The [Linux host](../../runtime/tn-app/src/desktop/dispatch.rs) may activate this button once after direct launch when it exists, every editable field is empty and the current participant rule already grants the list. Carry that decision through the ordinary list checks. Refuse any different proposed effect. An absent grant leaves the ordinary control available for an explicit request.

Skip the automatic action for a temporary run, preview, invocation, redraw or imported surface. Other hosts may leave the button for the participant. The renderer knows neither the application name nor the button number.

## Rationale and consequences

The [Notes guest](../../applications/notes/src/lib.rs) groups the list, editor, save result and navigation separately. The host orders up to 32 returned references by the titles it has most recently learned from this release's successful reads and writes. Unfamiliar revisions keep provider order with generic labels. This is local recency within a bounded result. A provider-wide modification order would need additional information.

Opening the editor under a remembered grant can now contact the provider. Listing reveals no additional note bodies. Selecting a reference still goes through the read policy. A new release needs its own collection grant. The [service test](../../tests/application-runtime/notes.py) checks the return visit, order, selection, blocked and separate profiles and recovery with a draft.
