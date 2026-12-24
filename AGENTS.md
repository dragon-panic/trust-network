# Trust Network

Ground changes in [the design and companion documents](docs/README.md#read-the-design) in `docs/design/trust-network-*.md`. Follow [CONTRIBUTING.md](CONTRIBUTING.md) for the workspace, testing and documentation practices shared with contributors.

Use subagents to manage context, making sure each has the right context from above to complete their task.

Always leave main self-contained. Keep current behavior in code and guides, plans and migrations separate, and [record architectural decisions](CONTRIBUTING.md#record-architecture-decisions) after reading the relevant ADRs. Follow the [documentation map](docs/README.md) and verify affected instructions, examples and links against the current tree.

## Running tests

From the repository root, start with the smallest check that exercises the change. Run focused Rust tests that need no sockets with `cargo test --locked --offline` and the relevant package and target filters.

For socket-dependent checks, use the launchers installed for this checkout. Invoke each by its expanded absolute path outside the parent socket filter. Scope reusable approval to that installed binary. Do not fall back to unrestricted execution if a check fails.

### Offline acceptance

The [IPC launcher](tests/sandbox/README.md) allows Unix sockets and blocks IP traffic. Each `spec` or `apps` run verifies the executables against their manifest. It cannot detect source edits.

- Run `python3 -B tests/sandbox/build_spec.py` once if the programs are missing or after changing Rust (including test steps), manifests, lockfiles or embedded data.
- For [local application checks](tests/sandbox/README.md#check-local-applications), add `--apps` to that build and start with `apps` or the affected named check. Rebuild with `--apps` after changing reviewed packages or helper inputs.
- Reuse the same programs when changing feature files, runtime scripts, configuration or test inputs.

Use the [check selection table](CONTRIBUTING.md#choose-checks) for feature paths, offline tiers, architecture, experiments and workspace checks. Default to `spec --development` while editing. To [measure a run](tests/sandbox/README.md#measure-a-run), put `--timings` before the suite.

### Virtual network tests

Use the separate [network lab](tests/netlab/README.md) for UDP and QUIC. Run `~/.local/bin/tn-net-test probe mixed` to check TAP, veth and TUN wiring. For protocol changes, build and run the relevant lab workload too. The probe only tests the links.
