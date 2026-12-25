# 0101. Let a participant remember an editor’s access to the notes collection

Accepted on 2026-12-24 for the Linux desktop. Amends [runtime tasks](0078-runtime-tasks.md), [participant rules](0079-participant-rules.md) and [application updates](0086-application-releases.md).

[ADR 0103](0103-list-on-open.md) uses a remembered list decision on direct launch.

## Problem

Mira wants to write two notes, close the editor and come back tomorrow to correct one. Giving Resources permission to list references tells Notes nothing. Remembering a read for the first item cannot cover a new item whose name the host has yet to choose. Giving the whole desktop access would also let an unrelated editor act on the same persona’s notes.

## Decision

Let a signed editor that declares listing, reading, creation and revision offer all four in one application. On an explicit request let the participant remember listing and reading, creation and revision, or both together. Store the two decisions separately in the private profile so either can be removed. Keep one-use answers and item rules. The host can also block both groups across providers, including before the first lookup. Blocks take precedence.

Bind a collection allow to the pinned network, persona, exact application release, IDS profile and credential, and the persona’s named `notes` collection. When the provider is unknown, wait for the first verified list or accepted creation to establish it. Require fresh consent for a new release even where an item rule could follow a verified update. Keep blocks across verified updates in the same installation. Temporary launches cannot save permissions.

Use the [host’s live reference](../../runtime/tn-app/src/desktop/rules.rs) to establish collection membership for reads and revisions. A standalone editor may revise its last successfully read or saved revision. Creating another note asks for a fresh item. An invoked editor stays within the original request. Returning a reference, signing and serving each request retain their own checks.

## Consequences

[Notes](../../applications/notes/src/lib.rs) can browse the same collection as Resources. The host can identify a revision by its first nonempty line when this release already read or wrote it. Keep up to 64 such hints in private local storage. An unfamiliar revision gets a generic label. Listing causes no extra reads to build titles.

A remembered write lets the editor submit changes without showing the proposed text again. Removing it stops future automatic approvals under that rule. It leaves accepted records, local copies and independent rules intact. The [desktop exercise](../../tests/application-runtime/notes.py) checks saved choices, denials, a separate profile and the records at the provider.
