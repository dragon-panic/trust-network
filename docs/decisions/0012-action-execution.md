# 0012. Separate local action discovery from authorized execution

Accepted on 2026-12-12.

Opening a record can suggest several operations. Trying a remote command to find out whether it works can spend an allowance. The [participant client](0008-participant-client.md) also needs to verify the result without linking an archive provider.

## Decisions

- Match declared input schemas against the local [profile catalog](../../crates/trust-protocol/src/profiles.rs). Show which operations have an installed client, what authority they need and what they produce. Treat a schema match as a candidate only.
- Expose the stateless [audit contract and sampling algorithm](../../crates/trust-archive-contracts/src/audit.rs) through the SDK. Keep custody, grant decisions and accounting in Archive. Use the same signed report for application and SDK callers.
- Require a trusted attachment, verified inventory, selected auditor and explicit execution for a sample. Previewing uses no delivery allowance. A real dispatch can consume bytes even if its reply never arrives.

## Consequences

A software update can add an action adapter without changing stored records. A schema document cannot cause a program to run. An auditor can file a verified report under its own identity, preserving the original signed observations. Retrying the audit can spend a further allowance.
