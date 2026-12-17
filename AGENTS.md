# Trust Network

## Know the theory
Ground with docs/trust-internet-design.md and docs/trust-internet-publishing.md

## Keep main current and self-contained

Always leave `main` in a state where someone new to the project can understand, build, run and test the system from the code and documentation alone. Treat both as the authoritative description of the system as it exists today. Keep them in sync.

- Write READMEs, guides, code comments, examples and test descriptions in terms of current behavior, constraints and responsibilities. Update or remove stale explanations wherever they appear.
- Follow the [documentation map](docs/README.md) when placing or naming documents.
- Confine phase numbers, progress reports, change summaries, former designs and migration instructions to dedicated plan or migration documents. Keep the rationale and history of architectural decisions in [ADRs](docs/decisions/).
- Explain current rules and their practical consequences where readers need them. Never require someone to reconstruct the design from Git history, ADRs or plans to understand how the system works.
- Before finishing, read the affected code and docs from a newcomer's perspective. Check that the instructions, examples and links work against the current tree.

## Architecture decision records

Keep architecture decision records (ADRs) in [docs/decisions/](docs/decisions/). Read the relevant ADRs before proposing or changing the architecture.

Write an ADR when a change establishes or revises a lasting constraint, such as which service owns a decision, what the SDK exposes, which crates may depend on one another, or how signed records and journals remain compatible. Routine fixes that follow an existing decision need no new ADR.

- Use the next four-digit number and a short, lowercase, hyphenated filename. Follow [0001-workspace.md](docs/decisions/0001-workspace.md) for the format.
- State the status and date. Describe the problem, the decision, why it was chosen, and the consequences. Link to relevant code or tests where useful.
- Mark open proposals as proposed. When a decision replaces an accepted ADR, write a new record and link the two. Preserve the earlier rationale.

## Offline IPC tests

When the [offline IPC launcher](tests/sandbox/README.md) is installed for this checkout, run socket-dependent checks through the absolute path to `~/.local/bin/tn-ipc-test`. Use `spec` with repository-relative feature paths, `architecture`, `experiment` with unattended Python scripts, or `workspace`. The installed launcher runs outside the parent socket filter and starts a dedicated sandbox with IP sockets disabled. Keep reusable approval scoped to that installed binary. Do not fall back to unrestricted execution when a check fails.
