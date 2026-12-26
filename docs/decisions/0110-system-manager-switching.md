# 0110. Include System Manager in Running

Accepted on 2026-12-25. Extends the [temporary desktop](0106-disposable-desktop.md) and [System Manager](0108-system-manager.md).

## Problem

Selecting Notes in Running could move the editor to the front of the worker stack while System Manager still covered the draft. The sidebar highlighted Notes and offered no way back to the investigation.

## Decision

Include the open workspace in the temporary GTK sidebar’s recent-use order. Give it a distinct [host target](../../runtime/tn-app/src/desktop/managers.rs). Show it in Applications → Running as part of the desktop host. Keep worker counts, measurements and limits tied to guest releases.

Switching to a guest brings its page forward. Keep one background investigation in the current context. Rebuild the controls when the participant returns. Closing System Manager ends that investigation immediately. Closing a worker still requires review.

## Rationale and consequences

The host can switch views without allocating a worker or disturbing a pending invocation. The [sidebar checks](../../tests/application-runtime/desktop_launch.py) cover the underlying draft, recent-use order, event selection, independent compact Inspector and network change.
