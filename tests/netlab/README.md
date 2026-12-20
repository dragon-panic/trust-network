# Test UDP and Trust Network on private virtual links

One Linux host runs a laptop, a relay and a workshop host. Each gets a separate network stack. Cut the laptop's rooftop connection and watch its packets disappear while the leased line and the independent carrier continue to work. The two-machine calculator uses authenticated QUIC. The [private LAN reader](../../docs/applications/tn-node.md#serve-one-reader-on-a-private-lan) uses separate installations with local agents.

## Install

Use an ordinary user on Linux with unprivileged user and network namespaces, a merged `/usr`, `unshare` with `--kill-child`, Bubblewrap with `--disable-userns`, iproute2 with netem seed support, a C compiler, libseccomp headers and system Python with `os.setns`, `os.unshare` and `socket.IP_PKTINFO` (tested with Python 3.14). The kernel needs network namespaces, veth and netem. TUN and TAP also require the [TUN driver](https://docs.kernel.org/networking/tuntap.html) and access to `/dev/net/tun` at launch.

Review the [entry point](launcher.c), [supervisor](supervisor.py), [packet forwarder](wire.py), [machine probe](machine.py) and [build](build.sh). From the repository root run

```sh
tests/netlab/build.sh
install -D -m 0700 target/tn-net-test "$HOME/.local/bin/tn-net-test"
"$HOME/.local/bin/tn-net-test" direct veth
```

The binary embeds the three Python programs and the absolute path of this checkout. Each workload selector also requires Linux openat2 and Bubblewrap with `--ro-bind-fd`. Rebuild, review and reinstall after changing them. Keep the installed copy outside directories writable by the coding agent. Limit recurring approval to its absolute path. Run that binary outside any parent socket filter. The [IPC launcher](../sandbox/README.md) intentionally blocks UDP and remains the runner for ordinary workspace, architecture and IPC checks.

## Run

```sh
"$HOME/.local/bin/tn-net-test" probe veth
"$HOME/.local/bin/tn-net-test" probe tun
"$HOME/.local/bin/tn-net-test" probe tap
"$HOME/.local/bin/tn-net-test" probe mixed
"$HOME/.local/bin/tn-net-test" lab tap,veth,tun
```

| Link | Side 0 | Side 1 | Mixed medium |
| --- | --- | --- | --- |
| A | Laptop `roof0` · 10.77.1.1 | Relay `west0` · 10.77.1.2 | TAP |
| B | Relay `east0` · 10.77.2.1 | Workshop `line0` · 10.77.2.2 | veth |
| C | Laptop `alt0` · 10.77.3.1 | Workshop `alt0` · 10.77.3.2 | TUN |

Each link uses its own /30. The default is veth. A single medium selects it everywhere. A comma-separated triple sets A, B and C independently. `direct` takes a single medium, creates only the two endpoints of C, probes both directions, cuts C, restores it and repeats at MTU 1280 before returning to 1500.

`probe` checks all three links, interrupts each one in turn, drops outbound traffic on A with the device up, clears the impairment and disables C. Each numbered datagram goes to UDP port 44440. The receiver checks the source, sequence, destination and ingress interface. The supervisor compares the device counters around each probe. A run requires a final `ready` event and exit status zero. See the [report and independent checker](../../docs/experiments/virtual-links.md).

`lab` performs the same checks and stays open for line commands. Start with

```text
up C
down A
check
up A
mtu A 1280
shape B 1 blackhole
check
shape B 1 clear
check
quit
```

`up` and `down` change both directions. On veth the first endpoint goes down and both lose carrier. On TUN and TAP the forwarder continues draining packets and discards them. `mtu` sets both ends to 1280 or 1500. `shape` acts on the sending side. Choose `slow` for 20 ms delay with 2 ms jitter and a 40 Mbit/s cap, `loss` for 10 ms delay with loss, duplication and reordering, `blackhole` for total loss or `clear` to remove netem. `check` verifies the current topology, allowing missing packets on a sender configured for random loss. EOF also ends the session.

## Use preconfigured guest devices

In a pair of disconnected Linux VMs, give each guest one private adapter besides loopback. Connect the adapters to each other on an isolated segment. Assign a private IPv4 /30, disable IPv4 and IPv6 forwarding and omit default routes. Run the first command on the laptop and the second on the host, replacing `ens3` with the local name on each.

```sh
python3 experiments/network/lab/guest.py ens3 10.77.3.1/30 10.77.3.2
python3 experiments/network/lab/guest.py ens3 10.77.3.2/30 10.77.3.1
```

The [read-only check](../../experiments/network/lab/guest.py) reports the guest as owner, its link type and the connected route. It verifies carrier, forwarding, the source address and the selected egress. The VM operator controls the wiring and cleanup. Follow the [private LAN reader setup](../../docs/applications/invitations.md#prepare-the-laptop) with these addresses and device names. The launcher creates its own disposable topology for automated trials. The [recorded results](../../docs/experiments/virtual-links.md) come from namespaces on one host.

Run `python3 -B experiments/network/lab/test_lab.py` offline to check example guest configurations, saved reports and refusals for altered results.

## Run the signed calculator

Build the [workload](../../experiments/network/lab/direct.rs) in this checkout with the [workspace prerequisites](../../GETTING_STARTED.md#build-on-linux). Keep Cargo's default target directory. After installation run

```sh
cargo build -p trust-tests --example direct-link --locked --offline
"$HOME/.local/bin/tn-net-test" quic veth
"$HOME/.local/bin/tn-net-test" quic tun
"$HOME/.local/bin/tn-net-test" quic tap
```

Each run performs the direct probes first. The supervisor then duplicates every packet the laptop sends on C. The workload requires a final `calculator` event with `saturated_at` 8, `answer` 42, `executions` 1 and successful exit. The `ready` event alone establishes only the wiring. See the [measured trials and transcript checks](../../docs/experiments/virtual-links.md#resolve-a-service-and-call-it-across-link-c).

## Read a note

Install the reviewed [network](#install) and [IPC](../sandbox/README.md#install-a-trusted-copy) launchers. Both use files from `target/debug/acceptance/` for this case. The [builder](../sandbox/build_spec.py) publishes one set. Run the following from the checkout in a host terminal.

```sh
python3 -B tests/sandbox/build_spec.py
tests/netlab/run.sh --notes
```

The [runner](run.sh) prints a private output directory, runs the [device feature](../../features/network/devices.feature) and direct note workloads, saves each launcher's stdout and exit status, then compares the four reports. Check the saved example offline with this command. To check a fresh run, pass the printed directory after `--compare`.

```sh
python3 -B experiments/network/lab/check.py --compare experiments/network/lab
```

The comparison prints elapsed seconds for each workload. FIFO starts before hashing the shared programs and launching the two roles, and ends when both exit. The network measurement runs from `ready` through the final `note` event, including guest verification. Both measurements include fresh installations and the service restart. They exclude launcher setup, isolation and wiring probes, and unrelated Cucumber scenarios. Durations can differ across successful runs.

The checker expects `fifo.log`, `note-veth.jsonl`, `note-tun.jsonl`, `note-tap.jsonl` and their adjacent `.exit` files. Each exit file must contain zero. The checker requires the IPC isolation probe and live FIFO pair, each requested virtual device and bidirectional workload traffic, matching SHA-256 digests for the four programs, manifest and [script](../../experiments/network/lab/note.py), and the complete [permission sequence](../../docs/experiments/virtual-links.md#read-one-signed-note). Keep stderr separate. Only the confined guests run the workload. Each network guest verifies its four read-only executable mounts against the pinned manifest.

For a single path use the installed launcher directly. Changing a medium invokes no Cargo commands. Run the separate live control in the IPC sandbox to see a second success rejected when the owner skips withdrawal. This control builds from source.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/devices.feature
"$HOME/.local/bin/tn-net-test" note veth
"$HOME/.local/bin/tn-ipc-test" experiment experiments/network/lab/note_fifo.py
```

## Isolation

The launcher starts a fresh user, network, mount and PID namespace. The supervisor uses administration rights inside that environment to create private devices and adjust queues. It uses fixed system programs, with no checkout code or user-selected commands. The TUN and TAP cables copy IP packets or Ethernet frames directly between two descriptors. A congested cable can drop packets.

Each probe runs in Bubblewrap with a private PID namespace and temporary filesystem, read-only system files, dropped capabilities and a filter permitting Unix sockets and IPv4 UDP. The machines have no physical interface, default route or host bridge. The probe checks forwarding, routes, socket denials and mounts before sending data. Traffic stays on the host. On supervisor exit the private PID namespace ends and its processes and device descriptors disappear. A failed setup stops the test. Never retry with isolation disabled.

For `quic`, the launcher opens only `target/debug/examples/direct-link` in the checkout, disallows symlinks throughout that path and mounts the regular executable read-only by descriptor. The machine probe checks isolation before replacing itself with that executable. Only the two machine sandboxes run the workload. Source, registry, operator homes and host devices stay outside them. Each machine gets private writable storage in `/tmp`. The supervisor passes public pins and signed applications between their standard streams before releasing the laptop. It reads a bounded result from each machine. A 60-second alarm limits the unattended trial.

## Test the live relay

The three-machine workload and console use ordinary debug builds with the relay executable. Run

```sh
set -eu
cargo build --locked --offline -p tn -p tn-node -p tn-agent
cargo build --locked --offline -p trust-tests --example note-reader --example live-relay
out=$(mktemp -d)
for medium in veth tun tap mixed; do
    "$HOME/.local/bin/tn-net-test" relay "$medium" > "$out/$medium.jsonl"
    python3 experiments/network/lab/check.py --relay "$medium" < "$out/$medium.jsonl"
done
```

The [three-machine trial](../../docs/experiments/virtual-links.md#carry-the-note-through-the-relay) checks every reader outcome plus independent traffic on A and B and no use of C. The relay receives a public authority and transport pins, never the signed note, persona keys or enrollment application over the setup pipe.

## Screen a film and account for the trip

Install FFmpeg under `/usr` with the libaom AV1 encoder, libopus, AV1 and Opus decoders and the lavfi test sources. Run the [full matrix](run.sh) in a host terminal with the installed launcher. Build the workloads once. The runner gives each invocation a fresh topology and checks the resulting report offline. With no arguments it also compares the four note reports. It prints a new output directory. Give it one medium or a triple to narrow the run.

```sh
python3 -B tests/sandbox/build_spec.py
cargo build --offline --locked -p tn -p tn-agent -p tn-node
cargo build --offline --locked -p trust-tests --example direct-link --example note-reader --example live-relay --example workshop-screen
tests/netlab/run.sh
tests/netlab/run.sh mixed
tests/netlab/run.sh tap,tun,veth
```

When a parent sandbox filters sockets, keep permission scoped to the installed launcher. Build inside the checkout. Invoke the absolute path of the installed launcher separately for each trial. Do not give the wrapper script reusable permission to run outside the sandbox.

```sh
cargo build --offline --locked -p trust-tests --example workshop-screen
"$HOME/.local/bin/tn-net-test" screen-a mixed
"$HOME/.local/bin/tn-net-test" screen-b mixed
"$HOME/.local/bin/tn-net-test" screen-exit mixed
"$HOME/.local/bin/tn-net-test" race mixed
"$HOME/.local/bin/tn-net-test" capacity mixed
"$HOME/.local/bin/tn-ipc-test" experiment experiments/network/lab/fifo.py
```

| Selector | Intervention | Required outcome |
| --- | --- | --- |
| `screen-a` | Cut A after a partial dispatch. On veth remove both lab-owned interfaces. Hold back permission to buy C until the player pauses. | The first order on C recovers the interrupted dispatch. The resumed bytes, decoded video and audio match uninterrupted playback. |
| `screen-b` | Reserve C in advance and cut B. | Keep the same edition, grant and partial output. Charge only the downstream bytes admitted on C. |
| `screen-exit` | Leave A and B up. Withdraw the relay and stop its process. The class has no money for C. | Refuse paid carriage and use a separately signed free offer. Finish with zero charges. |
| `race` | Add a second laptop with A2 on 10.77.4.0/30 and C2 on 10.77.5.0/30. Send simultaneous signed orders over C and C2. | Exactly one order for the last decimal GB fits. Repeated receipts leave 20 cents settled. |
| `capacity` | Five backlogged senders on the relay share one downstream limit on `west0`. Change local priority, then cut the line rate to 40 Mbps. | Check the signed departure samples, received payload and playback deadlines against the [measured results](../../docs/experiments/virtual-links.md#measure-the-shared-line). |

A screening success requires the final `replacement` event and exit status zero. A failed probe, timeout, reported error or missing event invalidates a run. Logs on stderr can include interrupted streams during deliberate cuts. Capture stdout separately. The launcher drops the guest homes on exit. A subsequent run uses fresh keys, even on the same media.

```sh
set -eu
out=$(mktemp -d)
"$HOME/.local/bin/tn-net-test" screen-exit mixed > "$out/exit.jsonl"
python3 experiments/network/lab/check.py --screen-exit mixed < "$out/exit.jsonl"
```

## Use the guest consoles

After building the [live relay](#test-the-live-relay), run `"$HOME/.local/bin/tn-net-test" console mixed`. The supervisor pauses the note trial with Friday granted. It keeps both local signing agents, the network operator, relay and reader running. Use the following line commands in the shared terminal. Each runs a fixed operation in the named guest.

```text
operator status
operator grants
agent host
agent laptop
reader friday
reader monday
down A
reader friday
up A
reader friday
finish
```

Expect an online operator, one live grant, two unlocked agents, the orchard note, a private Monday, an unavailable Friday and then the same Friday again. Switch either A or B. Both ends of C stay disabled. `finish` or EOF restores the primary links and completes the withdrawal and restart checks. Use `lab` for raw link controls. Neither console accepts shell commands.
