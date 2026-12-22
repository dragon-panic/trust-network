# 0062. Bind paid screenings to approved suppliers and limits

Accepted on 2026-12-21. Extends [Kerux playback](0029-kerux-webm.md) and [application isolation](0060-application-sandbox.md).

[ADR 0070](0070-webm-delivery.md) assigns the edition and delivery responsibilities to separate capabilities.

## Problem

An archive can debit an allowance before playback reaches the first frame. A household can learn which blocks a viewer wants even if another supplier wins every order. A new seek can repeat both operations. Consent to display a title covers none of these costs.

## Decision

Keep [offline playback](../../tests/fixtures/tn-source.rs) separate from the [live operator adapter](../../tests/fixtures/tn-screen.rs). Install and verify both images independently. Only the operator can supply a network, role names, signed offers and a spending policy. The live adapter binds those inputs and the network credentials to a digest. Each request checks the digest again. A presentation also checks the selected edition and the signed pass. Keep the membership, key service, customer wallet, delivery journal and provider routes outside the guest and decoder.

Use separate host approvals for listing, admission, a membership charge, disclosure to suppliers, delivery charges and reconciliation. Require fresh spending approval for a seek within the same supplier selection. Open the devices before ordering media. Bind household requests to the exact offers the host reviewed. The same restriction applies to relaying a stored acknowledgment. A new operator selection requires fresh disclosure. Checking status cannot order a block.

## Consequences

A disconnected presenter can leave a valid charge or an uncertain order. Preserve the journals and let the viewer inspect totals and reconcile. A paid household replacement needs the operator to name the uncertain request and the viewer to approve the additional exposure. Stopping playback does not withdraw delivered bytes. A [local service trial](../../experiments/local-applications/live.py) runs these decisions with disposable operator wallets and test balances. The adapters share the CLI's signed records, service endpoints and checkpoints.
