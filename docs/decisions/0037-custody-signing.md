# 0037. Authorize retention and delivery separately in the signing agent

Accepted on 2026-12-14.

A buyer using the [signing agent](0013-participant-signing-agent.md) needs to order [storage and delivery](0031-stream-shares.md) without releasing a wallet to the client. Signing an opaque payment reference would hide the supplier, deadline and cost from the person making the decision.

## Decisions

Keep [custody contracts](../../crates/trust-custody/src/lib.rs) independent of the household, settlement and journal implementations. The SDK, trusted client and agent can verify the same types. Use `custody/2` and sign the exact inventory under `swarm/retention-agreement/2`. Derive coverage against the authenticated index at the buyer. A supplier needs no indication of which hash may be the root. Use distinct manager operations for retention and delivery. Verify the signed provider terms and reconstruct the exact obligation before approval. Bind the delivery ceiling to the signed order. A receipt requires its own approval. Keep customer orders, funding, dispatch and final settlement as separate evidence.

## Consequences

A delegated resource client cannot sign arbitrary financial statements. A trusted manager still needs a durable session to account for simultaneous orders and lost replies. Inspect the payer, destination, amounts and expiry before approving. The [agent exercise](../../experiments/storage/agent-market.py) uses a refusal and a successful purchase with the participant wallets removed.
