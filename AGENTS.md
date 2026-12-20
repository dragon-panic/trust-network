# Trust Network

## Know the theory
Ground with docs/trust-network-*.md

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

## Running tests

From the repository root, start with the smallest check that exercises the change. Run focused Rust tests that need no sockets with `cargo test --locked --offline` and the relevant package and target filters.

For socket-dependent checks, use the launchers installed for this checkout. Invoke each by its expanded absolute path outside the parent socket filter. Scope reusable approval to that installed binary. Do not fall back to unrestricted execution if a check fails.

### Offline acceptance

The [IPC launcher](tests/sandbox/README.md) allows Unix sockets and blocks IP traffic. Each `spec` run verifies the executables against their manifest. It cannot detect source edits.

- Run `python3 -B tests/sandbox/build_spec.py` once if the programs are missing or after changing Rust (including test steps), manifests, lockfiles or embedded data.
- Reuse the same programs when changing feature files, runtime scripts, configuration or test inputs.

Each tier includes the smaller tiers and runs up to four features in parallel. Plain `spec` runs every feature in one process.

| Arguments after `~/.local/bin/tn-ipc-test` | When to use them |
| --- | --- |
| `spec features/services/tracker_time.feature` | Check a specific behavior. Pass one or more repository-relative feature paths, especially for new features. |
| `spec --development` | Default feedback while editing. Includes tracker recovery with synthetic time. |
| `spec --integration` | Check interactions across processes, restarts, permissions and expiry. |
| `spec --system` | Run every offline feature, including real-time tracker recovery, media and large transfers. |

Use `architecture` for dependency and agent checks, `experiment` with repository-relative paths to unattended Python scripts, and `workspace` for a fresh source build with all Cargo tests and doctests. These commands build independently of `spec`. To [measure a run](tests/sandbox/README.md#measure-a-run), put `--timings` before the suite, as in `--timings spec --integration`.

### Virtual network tests

Use the separate [network lab](tests/netlab/README.md) for UDP and QUIC. Run `~/.local/bin/tn-net-test probe mixed` to check TAP, veth and TUN wiring. For protocol changes, build and run the relevant lab workload too. The probe only tests the links.
