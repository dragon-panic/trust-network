# Trust Network

## Architecture decision records

Keep architecture decision records (ADRs) in [docs/decisions/](docs/decisions/). Read the relevant ADRs before proposing or changing the architecture.

Write an ADR when a change establishes or revises a lasting constraint, such as which service owns a decision, what the SDK exposes, which crates may depend on one another, or how signed records and journals remain compatible. Routine fixes that follow an existing decision need no new ADR.

- Use the next four-digit number and a short, lowercase, hyphenated filename. Follow [0001-workspace.md](docs/decisions/0001-workspace.md) for the format.
- State the status and date. Describe the problem, the decision, why it was chosen, and the consequences. Link to relevant code or tests where useful.
- Mark open proposals as proposed. When a decision replaces an accepted ADR, write a new record and link the two. Preserve the earlier rationale.
