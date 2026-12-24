# 0069. Ask the club at each opening

Accepted on 2026-12-21. Extends [item readers](0025-item-readers.md), [private readers](0018-private-readers.md), [desktop Files](0061-desktop-file-access.md) and [individual works](0068-individual-works.md).

[ADR 0093](0093-private-channels.md) applies these decisions to private author streams under a workshop policy.

## Problem

Jo leaves on Friday. His personal invitation to a rehearsal should keep working. His club seat should stop opening new programs. Lee joins on Saturday. The club offers its archive to newcomers, except for private rehearsals. A public notice can point to either program.

## Decision

Keep named invitations fixed. For a changing audience, use a separate [community service](../../services/keydesk/src/community.rs). Its operator holds the program keys, sees requests and can read protected material. The publishing user chooses whether to entrust the operator. A club can use a different operator from the IDS and the Archive. The existing purchase desk checks an individual purchase and withdrawal. That decision cannot establish who belongs to the club today.

Pin one network, roster authority and desk per journal. Only the authority can change a person's roles. Bind each signed seat to a credential, two independent permissions, an inclusive deadline and a per-person revision. The authority can publish. Every other publisher needs a current editor seat. Even the authority needs a reader seat to open through the desk. A publisher signs their own work. The desk confirms their editorial authority without giving them the club's signing key.

Order admissions and publications together. Compare the start of the current continuous reader admission with the original release sequence for that revision. A timely renewal preserves admission. Expiry, replacement credentials and loss of the reader role break continuity. Retrying the same publication keeps its sequence. The publisher can explicitly allow earlier issues. The rule applies to a particular release, including all its members.

Keep the [three decisions](../applications/communities.md) separate. The publisher signs an encrypted program and grants the desk one item read. The publisher releases the corresponding key to the desk. A public selection can cite the ordinary address independently. The desk checks the exact record and live grant at the pinned provider and assignment on publication and each fresh opening. Recheck membership after the IDS reply. Fail closed when either service is unavailable. Use a fresh program key on every community edit.

## Consequences

The desk is a trusted online dependency for new access. Protect the journal like a key store. Removing an editor stops future releases. It leaves prior releases in force. A withdrawal at the IDS stops fresh openings. The desk or a reader can keep material already obtained. Reordering a playlist leaves retained streams and their keys intact. Publish distinct newly protected bytes for a confidential new cut.

The [roster scenario](../../features/applications/publications.feature) covers authority, conflicting changes and retries. The [desktop exercise](../../tests/application-runtime/community.py) checks the four participants, desk, public selection, named invitation and offline copy.
