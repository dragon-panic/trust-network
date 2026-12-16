# 0041. Fund each Archive delivery through the payer's custodian

Accepted on 2026-12-16.

An [intermediary](0039-archive-intermediaries.md) can finish buying a block while its customer disconnects. Charging that customer's reservation for the upstream leg would expose the buyer to another seller and transfer the operator's trading risk to the buyer.

## Decisions

Use the [typed custody order and acknowledgment](0037-custody-signing.md) with the Archive's signed per-block price. Each buyer reserves its own credits against the order reference. The custodian enforces an aggregate spending limit across simultaneous orders. Bind the Archive dispatch identifier to the signed reservation. Only after verifying all the bytes can the buyer sign a receipt for that dispatch.

The selling Archive files the signed evidence with a separate clearer. The clearer reconstructs the obligation and signs an exact payment instruction. The custodian verifies that instruction and posts at most once. Each party can verify the instruction and posting. The operator keeps its pending order, verified block and acknowledgment across restart. It reconciles a missing reply against the same reservation.

## Consequences

The selling Archive receives its own payout. The buyer must independently trust the named custodian and clearer. They can correlate payments. The closed credit trial gives the clearer the arbitration role and exposes no disputes. Unacknowledged deliveries earn nothing. Each payer can reclaim an unused reservation after the claim window. The [SDK](../../crates/trust-archive-client/src/paid.rs) keeps payment explicit and the ordinary personal reader accepts only free delivery.
