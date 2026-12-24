# 0014. Let the participant select an identity per application

Accepted on 2026-12-12.

[ADR 0090](0090-network-personas.md) scopes remembered selections and handles to a pinned network authority.

[ADR 0078](0078-runtime-tasks.md) limits child handles to their live parent persona.

A calendar needs a returning user's credential. A list of local key names would also teach it which pen names that user controls. Hiding the list alone leaves an application able to sign by supplying a known public key.

## Decisions

- Keep a persona as a local name for an independent identity. The [participant client](0008-participant-client.md) pins context state to the subject and network credential. A replacement key preserves that state. [IRS recognition](0005-collection-resolution.md), enrollment and [service authority](0003-authorization-intent.md) remain independent for each GUID.
- Extend [agent custody](0013-participant-signing-agent.md). Only a configured manager can request named keys or manage applications. The agent identifies executables and obtains the participant's decision in its own terminal. Store remembered selections by program name, absolute path and subject inside the encrypted vault. The operator's typed policy limits every signature.
- Give ordinary clients only the selected public credential and a signing handle tied to the verified connection. Closing it ends one-time access. Invalidate outstanding handles when the participant switches or removes access. Keep the agent, terminal, management client, host account and executable configuration trusted.
- Show [signed relationships](0011-resource-links.md) and local ownership privately at confirmation. Require consent before [audit delivery](0012-action-execution.md) when the reader and auditor differ.

## Consequences

No network message needs a persona label, parent or application binding. Sharing a credential, recovery arrangement or published link can correlate identities. Peer checks distinguish cooperating programs on Linux. They cannot contain hostile software running under the same account. Existing signatures and open circuits retain their service-defined effect. See the [agent guide](../applications/signing-agent.md), [scenarios](../../features/applications/personas.feature) and [documentation map](../README.md).
