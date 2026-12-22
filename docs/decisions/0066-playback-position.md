# 0066. Keep playback position with the participant

Accepted on 2026-12-21. Extends [desktop file access](0061-desktop-file-access.md) and [sandbox storage](0034-sandbox-storage.md).

## Problem

Jo stops halfway through the second film of a program. The curator puts it first in the next edition. Jo opens the link in another player. A row number now picks the wrong film. A bookmark in the original player's private workspace would require that player to be available.

## Decision

The trusted host keeps the last presented whole second of an approved sealed recording in [encrypted local storage](../../applications/tn-app/src/position.rs). Scope it to the installation, network credential, persona and digest of the original signed stream record. The digest distinguishes signed revisions even if their media bytes match. Clear the position on completion. Keep it separate from delivery, receipts and the authority to keep an offline copy.

Check the authenticated file description and installed helpers before requesting bytes. Ask for an independent read, even on a warm cache. Measure duration in the [restricted decoder](../../applications/tn-app/linux/media/src/main.rs) and show the resume point in the trusted playback prompt. The [host](../../applications/tn-app/src/desktop/activity.rs) owns the presentation and its position. Neither guest receives viewing history.

## Rationale and consequences

The signed stream stays the same through reordering, renewed sharing and a change of player. Another installation starts with no position. This local history reveals activity to a trusted host with the installation key. Removing a download does not withdraw a grant or erase the position. A replacement needs independent authorization before using the recording.

The [position scenario](../../features/applications/personal_files.feature) checks isolation and revisions. The [playlist check](../../tests/application-runtime/playlist.py) stops one player, changes the program and resumes in another under a fresh approval.
