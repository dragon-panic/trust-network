# 0106. Confine automatic app permissions to a disposable desktop

Accepted on 2026-12-25 for the Linux [desktop exercise](../applications/tn-app.md#try-all-the-apps). Extends [host authority](0030-local-application-authority.md), [navigation](0059-desktop-navigation.md), [local observations](0077-local-activity.md) and [management views](0105-manager-views.md).

[ADR 0108](0108-system-manager.md) moves the management destinations into the host. [ADR 0110](0110-system-manager-switching.md) extends Running to include the host workspace.

## Problem

Trying an editor, a private channel and a player in one sitting can require repeated decisions about sample data. An automatic answer applied to every host question could also choose a recipient, purchase a service or abandon a draft. A participant needs to see what each application actually did.

## Decision

Give the [launcher](../../tests/fixtures/desktop.py) a separate build feature and an explicit startup mode. Use a temporary installation, network, signing agent and profile together. Derive the sample paths from the installation. Accept no alternate profile, packages or input paths in this mode. Keep the feature out of ordinary installations. Never store these answers as participant rules.

The [host policy](../../runtime/tn-app/src/desktop/playground.rs) classifies a request by its typed operation. For listed app permissions, supply a one-use answer through the regular validation path. Limit [Files approvals](../../runtime/tn-app/src/desktop/files/mod.rs) to the selected request. Leave explicit blocks, handler and audience selection, destructive changes, spending and changes of trust in force. An unclassified question still reaches the participant.

Start on Applications. Give Home the system shortcuts only. The host supplies the network labels separately to the trusted window and handles a selection against its displayed list. The GTK window owns a persistent sidebar column. Only its toggle changes visibility. Resizing adjusts the width, F2 moves focus locally and the desktop root opens Applications. Host menus occupy the application column. During exclusive reviews the host supplies inert labels and withholds the live Home controls. Switching networks requires confirmation, discards the active stack and resets the log. Reattach sample data only to its original network and persona.

Keep one running instance per application in this session. Selecting the same release resumes the existing page before admission, including at the worker limit. A separate invocation or another release must wait until the existing instance closes. Keep caller and handler paired. Use exact pins for the starter set and the [recognized application identity](0086-application-releases.md) for participant installations.

The trusted window draws Running from the current context’s workers in order of recent use, excluding Home. Keep the list out of Home and the other guests. Resolve a switch or close request against the displayed ticket and the [manager’s page target](0105-manager-views.md). Closing still needs explicit confirmation.

## Rationale and consequences

A host policy can distinguish a request for a list from a decision to remove a release. A script clicking the first positive button cannot. Observer keeps the latest 64 automatic approvals with app name, operation and release prefix. The log excludes review text, drafts and paths. Use the separate activity records to check observed delivery and acceptance. Coverage is partial. Both records end with the session.

The [desktop check](../../tests/application-runtime/desktop_launch.py) opens every application, verifies the selected releases, checks a save and a private inventory request, and changes networks. The [GTK checks](../../tests/application-runtime/window.py) exercise the sidebar at both widths and reject clicks from retired controls. The [ordinary manager check](../../tests/application-runtime/managers.py) still requires explicit approval for the same inventory.
