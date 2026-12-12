# 0007. Deliver withdrawals to each relying service

Accepted on 2026-12-12.

[ADR 0003](0003-authorization-intent.md) gives each service responsibility for authorization. A publisher can file a signed withdrawal in an IDS while a collection still accepts the grant. A delegate can stop signing fresh confirmations while households continue accepting earlier ones. The publisher needs to know which decisions have changed.

## Decisions

- Send an authenticated withdrawal directly to every service that can exercise or honor the authority. Identify the exact grant or agreement. Each service orders the withdrawal against its own decisions, persists it and returns signed evidence. Use the [shared receipt](../protocols/authorization.md#deliver-a-withdrawal) or a profile-specific signed decision that identifies the affected authority.
- Verify the service credential, profile and grant independently of the reply. The issuer tracks delivery per recipient. A missing reply leaves delivery pending even when the service has already committed the withdrawal. A retry must recover that decision without affecting a later grant.
- Let an IDS store evidence. It enforces withdrawals for authority over resources it hosts. Other services use their own authorization state and need no lookup of an issuer's revocation collection on each operation.
- For [paid Kerux offers](../applications/kerux-operators.md#withdraw-a-paid-delegation), bind the withdrawal to the signed offer. Identify the delegate and key service from that offer and the households from the signed custody receipts it commits to. Check the local withdrawal state even when a viewer presents a valid earlier confirmation.

## Consequences

Recipients can disagree while delivery is in progress. The publisher must keep enough information to reach every recipient and retry missing acknowledgments. A service can remain unavailable through expiry. A receipt attests to its signer's decision and cannot compel an independent operator to behave honestly.

A decision ordered before withdrawal can finish. Independent grants, existing purchases, issued permits and private copies keep their own terms. Withdrawing a delegation affects later decisions that rely on that delegation. The [operator scenario](../../experiments/kerux/kerux_revocation.py) exercises that boundary across restarts and partial delivery.
