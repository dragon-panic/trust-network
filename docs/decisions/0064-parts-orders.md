# 0064. Review each parts instruction separately

Accepted on 2026-12-21.

A carpenter can price a hundred jobs from one catalog. Asking the supplier to calculate each total would disclose a hundred choices of part and quantity. A stock inquiry reveals less, but the supplier can still identify the buyer and charge for the answer. A missing receipt leaves the buyer unable to tell whether another click would buy a second unit.

## Decision

Keep calculation in the [portable guest](../../applications/guest-kit/panels/src/lib.rs). The [trusted host](../../applications/tn-app/src/desktop/commerce.rs) verifies a selected supplier publication and shows its signer, exact revision, unit price and validity dates. Using a historical price requires confirmation. The guest receives the approved quote. No catalog or estimate can choose an order recipient.

An operator configures the supplier credential, per-operation prices, ceiling and expiry separately. The host displays the actual instruction with both parties, part, price, ceiling, expiry, session, operation and reservation if applicable. A reservation covers one unit. Signing requires the selected persona, a fresh host approval and the [agent](../applications/signing-agent.md) with the explicit desktop orders option. The agent limits signatures to the subject's orders collection and the parts operation schema. The host checks the content. A guest receives no key or signed instruction.

Use the same [order journal](../../applications/tn-app/src/estimate/orders.rs) as the independent service exercise. Persist the exact operation before signing and mark dispatch before exposing the signed request. Check status by request digest. Accept only a matching receipt from the selected supplier with the expected result fields and charge. Keep an uncertain operation pending across restarts. Block another order until it resolves. A rejected purchase leaves its reservation available for cancellation or a fresh decision.

## Consequences

The local adapter exchanges signed files with a [simulated desk](../../experiments/local-applications/parts.py). The desk sees the payer and part, never the draft quantity or customer. Protect the profile and the exchange files. Dispatch and receipt journals contain readable approved instructions. Losing a reply can delay the next order indefinitely. The user can still calculate offline. This trial introduces no service protocol or general spending permission. See [application authority](0030-local-application-authority.md) and [screening approvals](0062-screening-approval.md).
