# Repeatable trials

[Start a personal network](../docs/applications/tn-node.md) and repeat the [offline restart trial](network/local.py) with `~/.local/bin/tn-ipc-test experiment experiments/network/local.py` after [sandbox setup](../tests/sandbox/README.md).

Build release binaries with `cargo build --release --locked` from the repository root. Give each driver a fresh work directory. Keep work directories private. They can contain participant wallets, playable shares, provider journals and original media.

| Area | What to run |
| --- | --- |
| [Identity](identity) | [Changing a player, routing to two providers and moving a collection](../docs/experiments/identity-resources.md) |
| [Network](network) | [Screening costs and season economics](../docs/experiments/kerux-experiments.md) |
| [Storage](storage) | [Indexed reads, discovery and paid partial custody](../docs/architecture/cas-swarm-walkthrough.md) |
| [Kerux](kerux) | [Paced archive screening](../docs/applications/kerux-hardening.md), [indexed media](../docs/applications/kerux-indexed.md), [operator exit and purchase costs](../docs/experiments/kerux-exit.md) |
| [Interoperability](../interop) | [Rust and Python archive conformance](../docs/services/archive.md) |

The default acceptance run excludes the long feature files here. The [workspace guide](../docs/architecture/workspace.md) lists their commands. Published measurement files record particular runs. Use new output paths for comparisons.
