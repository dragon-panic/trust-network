# 0057. Run the reference desktop as an ordinary application

Accepted on 2026-12-21.

A participant chooses a desktop to organize work and an editor to write letters. If the desktop alone can launch the editor, inspect the participant's keys or pass files between applications, replacing it means replacing the trusted part of the installation. If choosing an editor also grants it future reads, an innocent preference becomes a standing disclosure.

## Decisions

- Offer the same sandbox interface and permission checks to every package. The participant can choose any admitted, compatible application for Home. This is a startup preference. It gives the application no extra imports, access to other views, inventory of identities, authority to run code or power to approve requests. Apply the same rule to a bundled application and to a replacement.
- Keep terminal input, rendering, protected indicators, the chooser, policy settings, confirmation, exit and recovery in the [trusted host](0030-local-application-authority.md). The desktop supplies navigation and content within the bounds of its grants. The host composes separately owned views and routes input to the focused one. Ensure the participant can choose another Home even if the current one cannot start.
- Let an application express an intent by action, accepted inputs and expected result. Match locally admitted declarations without [running candidates](0012-action-execution.md). Treat declarations of actions offered separately from requests for capabilities. Keep the binding to any service profile explicit. Local navigation needs no network message.
- Let the participant remember a handler for an action and type within a [persona and network context](0016-context-preferences.md). Bind the local choice to an inspected release. Recheck compatibility, availability and policy on use. A changed or missing release returns to the chooser. A default cannot grant permission, silently select a paid provider or suppress inspection of a consequential operation.
- Bind the request, any proposed effects and the return destination to the live instances and context. Check each application's access independently. Follow [sandbox storage](0034-sandbox-storage.md) for shared work. An accepted service result can be referenced. A draft, handle, signing credential or caller's grant cannot travel with it. Expire outstanding local requests on replacement, loss of authority or cancellation. Reconcile already dispatched operations separately.

## Consequences

An alternative desktop can be useful with a short list of participant-selected shortcuts. A more ambitious one must explain why it wants additional access. Replacing Home leaves other applications' private state and the participant's handler preferences in place. The host needs a usable recovery path and enough information to distinguish packages behind a single [agent client](0014-personas.md).

This decision concerns local composition. Agent policy, service authorization, signed formats and worker admission remain independent. The [desktop companion](../design/trust-network-desktop.md) describes the experience. [ADR 0058](0058-portable-host-interface.md) addresses replacing the host itself. The [desktop trial](../experiments/local-applications.md#signed-friday-editions) exercised both Homes with both editors against local services.
