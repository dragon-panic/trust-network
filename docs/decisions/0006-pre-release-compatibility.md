# 0006. Allow breaking changes before independent deployment

Accepted on 2026-12-12.

The workspace split preserved signed bytes, journals and command lines across builds. We have no independently running installation that needs to keep exchanging data with an earlier build. We can change both ends of an interface together.

## Decisions

- Replace a contract directly when the design calls for it. Update producers, consumers, tests, examples and documentation together. Earlier SDKs, commands, wire formats and persistent data need no support.
- Provision fresh lab and operator homes from current fixtures when formats change. We can omit upgrade tools, dual readers and cross-version test runs.
- Keep the contract precise for participants using the current design. Independent implementations must agree on signed bytes and references. A restart must replay committed events with their original meaning. A key rotation must leave previously accepted evidence verifiable.

This supersedes the cross-build stability requirements in [ADR 0001](0001-workspace.md) and [ADR 0003](0003-authorization-intent.md). [ADR 0002](0002-ddd-cqrs-event-sourcing.md) still governs the integrity of each provider's event history.

## Consequences

A checkout can outgrow an earlier lab's files. For example, changing the directory binding can require fresh enrollment of the test identities. A provider transfer between two installations of the current build still has to work. Revisit compatibility when another operator or application needs to upgrade independently.
