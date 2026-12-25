# Repeatable trials

[Start a personal network](../docs/applications/tn-node.md) and repeat the [offline restart trial](network/local.py) with `~/.local/bin/tn-ipc-test experiment experiments/network/local.py` after [sandbox setup](../tests/sandbox/README.md).

Use the same launcher for [private storage](identity/private_collections.py) and [family access](network/personal.py). It builds the commands offline. Each trial creates disposable installations and checks its own results.

To [follow Friday’s note through the implementation](../docs/guides/implementation/README.md#follow-fridays-note), run `~/.local/bin/tn-ipc-test experiment experiments/network/friday.py`. The [trial](network/friday.py) compares stable and pinned links across a key rotation, an edit and a grant withdrawal.

```sh
~/.local/bin/tn-ipc-test experiment experiments/identity/tn.py experiments/network/local.py experiments/identity/private_collections.py experiments/network/personal.py
```

The [loss drill](../docs/applications/recovery-drill.md) checks a deliberate retirement with each provider surviving in turn, a rebuild under fresh authority and refusal of damaged inputs.

The [publication trials](../docs/experiments/publications.md) compare warm mirrors, simultaneous expiry and direct reads with up to 100 independent readers. Run the [load](publications/load.py) and [expiry](publications/expiry.py) scripts through the same launcher.

Use the [virtual network lab](../tests/netlab/README.md) for [QUIC, signed notes, workshop screenings, buyer races and shared capacity](../docs/experiments/virtual-links.md) on veth, TUN and TAP.

The [offline test timings](../docs/experiments/offline-tests.md) separate Cargo compilation from acceptance work. The [recorded runs](sandbox/) can be inspected without running the test suite.

## Longer experiments

Build release binaries with `cargo build --release --locked` from the repository root. Give each driver a fresh work directory. Keep work directories private. They can contain participant wallets, playable shares, provider journals and original media.

| Area | What to run |
| --- | --- |
| [Graphical applications](graphics/) | [Replay the valley and chart, compare displays and measure software drawing](../docs/experiments/graphical-applications.md) |
| [Runtime resources](resources/) | [Measure competing restricted workers, recovery and live data sizes](../docs/experiments/runtime-resources.md) |
| [Local applications](local-applications/) | [Measure desktop startup, memory, idle CPU and selection times](../docs/experiments/local-applications.md) |
| [Identity](identity) | [Changing a player, routing to two providers and moving a collection](../docs/experiments/identity-resources.md) |
| [Network](network) | [Screening costs and season economics](../docs/experiments/kerux-experiments.md) |
| [Storage](storage) | [Compare suppliers and lookup costs](../docs/experiments/block-market.md), [test tracker overload and renewal](../docs/experiments/archive-trackers.md), [indexed reads and paid partial custody](../docs/architecture/cas-swarm-walkthrough.md) |
| [Media](media) | [Paced archive screening](../docs/experiments/media-hardening.md), [indexed media](../docs/experiments/media-indexed.md), [operator exit and purchase costs](../docs/experiments/kerux-exit.md) |
| [Interoperability](../interop) | [Rust and Python archive conformance](../docs/services/archive.md) |

The default acceptance run excludes the long feature files here. The [workspace guide](../docs/architecture/workspace.md) lists their commands. Published measurement files record particular runs. Use new output paths for comparisons.
