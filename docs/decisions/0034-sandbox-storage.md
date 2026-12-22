# 0034. Use service resources across application sandboxes

Accepted on 2026-12-14.

Jo saves a video from Files to a private IDS collection and closes Files. A compatible video player can request the saved revision as Jo and play it on the same installation or another one. The player needs no access to the Files sandbox.

## Decisions

- Applications access shared data through the [IDS](0032-ids-stream-references.md) or another network service, even when both applications, the service and the persona are on one machine. The receiving application opens the resource under its own host approval and the service's access rules. An existing service resource needs no second publication.
- The service provides access to the signed resource. Each application decides which resource schemas and data formats it understands. A player may support ordinary video items, require a [Kerux edition](0029-kerux-webm.md) or lack a required codec. Successful storage and authorized retrieval alone cannot guarantee playback.
- Allow optional private storage scoped to the installation, application and [persona context](0014-personas.md). Private files stay inside that sandbox. Provide no shared folder, transferable file handle, direct export to another app or implicit replication. To make a private result available elsewhere, the application must explicitly write a resource to a service. The owner can keep it private or separately delegate access.
- Let an application request a read-only import of user-selected files or a directory tree. The [host](0030-local-application-authority.md) owns the picker and limits access to the reviewed selection for this operation. The guest receives opaque references. Other applications' private storage and host-managed state remain inaccessible even under a selected parent directory. Reading local files grants no authority to save to IDS, share, spend or monitor future changes.
- The [host](0030-local-application-authority.md) handles local caching, deduplication and synchronization behind the service interface. Applications work with resource addresses, revisions and operation results. Keep cache inventories, pins, provider routes and synchronization mechanics out of the guest interface. A pending local write becomes a saved resource only when the service accepts it.
- A cache hit supplies bytes only after independent authorization. Preserve current-read, offline and conflict semantics. A fresh IDS read still goes to the assigned IDS. A saved revision may reopen offline under the original authorization and key policy. A new application cannot claim a cached copy by supplying its hash or selecting the same persona.

## Consequences

A local service can satisfy both applications without sending payload bytes off the machine. The host can reuse identical verified blocks, while each application sees only resources it can open. A second device can discover the saved item without inheriting the editor's drafts, paths or pending work.

[Files](../applications/files.md) can download an existing share for offline use without writing anything to the recipient's IDS. Editing the download produces private work until the user saves a result to a service. The [storage plan](../../plans/sandbox-storage.md) covers independent access, interrupted saves and cache reuse.

[ADR 0066](0066-playback-position.md) describes how the host remembers playback position across authorized viewers.
