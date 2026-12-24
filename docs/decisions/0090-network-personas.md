# 0090. Choose the program's persona before resolving it in a network

Accepted on 2026-12-24. Amends [persona selection](0014-personas.md) and [task custody](0078-runtime-tasks.md).

[ADR 0096](0096-private-channel-apps.md) applies these boundaries to shared channel views.

## Problem

Mira has a different identity at Home and Workshop. If her editor sends the Home GUID to the workshop's IRS to find out whether it can use that identity, a refusal still discloses the GUID. A name such as `home` can also refer to another attachment after a reinstall.

## Decision

Keep the [agent's choice](../../runtime/tn-agent/src/personas.rs) under the program name, executable path and complete pinned issuer credential. The [SDK](../../src/agent.rs) supplies that pin before requesting a subject, then resolves only the selected subject through that authority. Offline use selects the initial key in the same scope without contacting the IRS. An explicit selection without an authority has a separate binding. Never consult that binding for a network request.

Show the pin in the agent terminal when approving a binding. Keep it with the live handle, child tasks and session answers. Check the full pin on tasks, private collection requests and [signed introductions](0092-network-introductions.md). Changing the binding closes handles in that scope. Replacing a desktop discards the old pages and pending approvals, including a request to sign a note. The old draft stays in its [private store](0034-sandbox-storage.md).

## Consequences

The participant chooses again for each new authority, even if they intend to reuse a credential. A trusted manager can preselect one through `tn program --network NAME`. These choices are local. A native client still has to verify assignments and the peer on each circuit. The agent cannot infer the destination from a portable record. A signature already released retains its effect.

See the [persona scenarios](../../features/applications/personas.feature) and [installed editor checks](../../tests/application-runtime/notes.py).
