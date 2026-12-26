# Test UDP and Trust Network on private virtual links

One Linux host runs a laptop, a relay and a workshop host. Each gets a separate network stack. Cut the laptop's rooftop connection and watch its packets disappear while the leased line and the independent carrier continue to work. The two-machine calculator uses authenticated QUIC. The [private LAN reader](../../docs/applications/tn-node.md#serve-one-reader-on-a-private-lan) uses separate installations with local agents.

## Try three live desktops

From the repository root, choose [three GTK windows](#open-three-gtk-windows) or [a private tmux session](#use-the-terminal-desktops). Both use the [Linux dependencies below](#install) and cached [desktop worker dependencies](../../docs/applications/tn-app.md#take-a-seat). The [script](desktops) builds offline. Allow time for the first release build.

Each run creates three identities with empty Notes, posts, publications and private reading collections. Mira hosts the operator, IRS, IDS and public Directory. Jo and Lee reach those services over separate veth links. Each machine runs its own agent, vault, desktop and signed application workers. The lab supplies a finite set of **automatic agent and operator approvals** for disposable keys. You answer the desktop prompts. Use throwaway content. This setup supports text posts and feed reading. It has no Archive, file import, media player or external network.

### Open three GTK windows

In a Linux graphical session with GTK 4 and PyGObject available to `/usr/bin/python3`, run

```sh
tests/netlab/desktops --gtk
```

With the [current launcher installed](#install) and the GTK programs built, use `tests/netlab/desktops --installed --gtk` to skip the build. Each window names its participant. You can leave Jo’s Reader open while you write as Mira.

With an app open, widen its window to see Home beside it. Tile the windows more narrowly and only the focused page stays visible. **F2** switches focus between Home and the app at either width. Shortcuts open in the same participant’s window. **Back** returns to the previous page.

1. In **Mira**, open **Publisher → Personal feed**. Read the setup and location questions, scroll to the end of each review and allow both. Type `The roses are blooming.` in **Post** and choose **Post publicly to Personal feed**.
2. Choose **Show my feed link**, allow the request and choose **Copy address to lab**. This puts the link in a buffer shared by these three windows. The button leaves the system clipboard alone.
3. In **Jo**, open **Reader**. Choose **Paste lab link** beside the empty **Address** field, then **Read public edition or work**. Allow the read, choose **Open post 1** and approve opening and displaying the post.
4. In **Lee**, open **Notes**, type `Orchard gate` and choose **Save note**. Allow listing, reading, creating and revising notes. Choose **Restart** at the top of Lee’s window. Reopen **Notes** and select **Orchard gate** under **My notes**.

**Restart** reopens one desktop with its existing profile and cancels any unanswered review. Closing one window leaves the other windows and the network services running. **Quit lab**, closing the last window or stopping the launcher discards the entire session. Use the terminal desktops for tmux shortcuts, detaching or switching between Personal and Home.

The [GTK relay](gtk_desktops.py) starts one trusted [renderer](../../runtime/tn-app/src/desktop/console/window.py) per participant outside the machines. The [window channel](../../docs/architecture/host-interface.md#linux-window-channel) carries private frames and replies over pipes. Only the host inside each machine checks the ticket and dispatches an action. The machines have no access to your display socket.

### Use the terminal desktops

In a host terminal with tmux installed, run

```sh
tests/netlab/desktops
```

An existing tmux server and personal Trust Network homes stay separate. A window around 110 columns by 32 rows gives Publisher room. Approval needs at least 60 columns.

Press **Ctrl-b**, release it, then press the indicated key. Capital letters use Shift.

| Key | Action |
| --- | --- |
| `1`, `2`, `3`, `4` | Switch to Mira, Jo, Lee or Help. Scroll Help with j and k. |
| `H` | Open host settings. |
| `M`, `J`, `L` | Paste the stable address of that person’s **Personal feed** in a focused text field. |
| `E` | Look up the current person's latest signed home edition through the CLI and paste its exact address. This requires an accepted edition. |
| `R`, `D` | Paste the current person's private reading collection ID or the public Directory ID. |
| `]` | Paste the latest lab copy into an editable field, including a link copied with Ctrl-Y. |
| `[` | Select screen text manually. Move with arrows, press Space to start selecting, move to the end and press Enter. |
| `d` | Detach. Keep the launcher running. Use the printed command to attach again. |
| `q` | End all three machines and discard their data, including keys and drafts. |

In Publisher, Reader and Notes, bars mark editable values such as `| The roses are blooming._ |`. Square brackets mark buttons like `[ Post publicly to Personal feed ]`. The title shows your position among the fields or actions. Press Shift-Tab to go back one control.

Under **Networks**, **Personal** keeps drafts on this device. **Home** is the shared network and starts selected. Press Ctrl-N, move with the arrows and press Enter to switch. The actions under **In Home** include Publisher, Reader, Notes, Applications and Resources. Personal only offers apps that work locally. A star marks the active place and open app while `>` moves with the keyboard. On Home, Publisher asks you to choose a feed the first time. **Personal feed** belongs to the active persona and its posts are public.

Press **F2** to reach the sidebar. Under **Review**, open **System Manager → Activity** to see what this desktop observed. Open **Permissions** to inspect access and change local rules. Press **Ctrl-E** or choose **Applications → Organize sidebar** to move, remove or add shortcuts. Each person can arrange Home and Personal separately.

Within a desktop use Tab or the vertical arrows to move, Enter to open, Ctrl-U to clear a field and F2 to return to navigation. Ctrl-D restarts just that desktop with the same private profile. To start detached use `tests/netlab/desktops --no-attach`.

Press **Ctrl-L** directly in Mira, Jo or Lee to switch that desktop between English and Spanish. Look for **EN** or **ES** in the top bar. In Spanish, Home shows **Redes** and, in a wide terminal, **Elige una aplicación.** The lab starts each profile without [application translation packs](../../docs/applications/languages.md). The Publisher chooser and most application labels stay in English. On a fresh desktop choose **Publisher → Personal feed** to see the setup question in Spanish. Press **Esc** to cancel. The Help window and tmux controls stay in English.

### Save and reopen a note

On Mira’s **Home** desktop open **Notes**, type `Orchard gate`, then press Tab and Enter for **Save note**. At **Host approval**, press **c** to remember reads and writes for Notes in Mira’s `notes` collection. Under **Navigation**, choose **New note**, type `Mill pond` and save it.

Press Ctrl-D to restart Mira’s desktop and open Notes again. The remembered read permission lets the editor show **My notes**. Expect **Mill pond** first, followed by **Orchard gate**. Press Tab and Enter to open **Orchard gate**, edit the text and choose **Save changes**. Both notes stay in Mira’s collection. Neither appears in her feed. If you reopen with an unsaved draft, Notes shows the draft first.

For separate read and write choices or to revoke access, see [local permission rules](../../docs/applications/tn-app.md#make-a-local-permission-rule). Each fresh lab starts with empty profiles and collections.

### Send your first post

1. **Choose Mira’s feed.** Press Ctrl-b then 1 and open **Publisher** on Home. Choose **Personal feed**. Use Down to read each prompt, then y to allow or n to stop. Allow setup and let people find the servers for your feed and works. Setup alone publishes no posts.
2. **Write as Mira.** In **Post** type `The roses are blooming.` Choose **Post publicly to Personal feed**. This action publishes the post and adds it to the feed. Anyone can read and keep it. Look for **Posted to your feed.**
3. **Copy the link.** Choose **Show my feed link** and allow Publisher to see it. With **Feed link** focused, press **Ctrl-Y** directly. The private tmux server keeps the whole address, even when only part fits on screen. Your system clipboard stays untouched.
4. **Read as Jo.** Press Ctrl-b then 2 and open **Reader**. In the empty **Address** field press **Ctrl-b then ]** to paste Mira’s link across desktops. Ctrl-V works only within the desktop that made the copy. Choose **Read public edition or work**, then **Open post 1**. Approve opening and displaying the post. Jo should see “The roses are blooming.”
5. **Use the same link again.** Switch back to Mira and publish `Come see the roses.` on the same feed. With the same terms, setup stays in effect. Jo can read Mira’s feed again at the same address. **Open post 2** now comes first. The original post is still available.

To try a second destination, choose **Switch feed**, type `Plum` in **New feed name** and choose **Create public feed**. This feed has its own draft and address. Use Ctrl-Y to copy its link. The lab shortcuts M, J and L always paste the preset personal feed addresses for Mira, Jo and Lee. Each lab run creates new identities and links.

If a reply is missing, choose **Check last submission** before retrying. Use **F10 → All activity** on each desktop to compare what happened. For a closer look, open **Permissions → By application** and choose **Publisher** on Mira and **Reader and Gazette** on Jo to [inspect each local session](../../docs/applications/tn-app.md#inspect-this-session). Jo can see the local handoff of text. Mira cannot establish who kept a copy.

### Check the desktop lab

With the [reviewed launcher installed](#install) and the programs already built, `tests/netlab/desktops --installed` skips the build. The lab loads eight [reference applications](../../applications/fixtures/) alongside the native programs and the [reviewed inventory](../../runtime/tn-app/linux/reviewed.json). Changes to an installed launcher or build apply to a new session. Older sessions that show **Package or restricted worker unavailable** after a build need a fresh launch. Starting a second session keeps the first available until you end it.

```sh
"$HOME/.local/bin/tn-net-test" desktops-check veth
"$HOME/.local/bin/tn-ipc-test" experiment experiments/network/lab/test_desktops.py
```

The first check uses the [same machines](workloads/desktops.py) and signed guests. Mira saves two notes, reopens Notes and revises one. In Publisher she declines to share server locations and checks that neither a post nor a feed was saved. She retries setup, publishes twice without further desktop prompts and checks that both posts appear once. Jo and Lee each cancel setup, then approve it and write a draft. Each checks that nothing was posted before restarting Publisher and posting to the saved destination.

The workshop also creates a private `#water` channel at setup. The unattended run posts through Publisher, replies through Chat, reads both in Reader and resumes in Chat. It reports [per-action times and separate link counters](../../docs/experiments/channels.md) for the private exchange. Use [Resources and the chooser](../../docs/applications/channels.md) in the interactive lab.

All three publishers copy their feed links in line mode. Each of the other two readers uses the copied address to open the newest post on each feed. The checks open System Manager in Activity and inspect the Publisher and Reader activity views in Permissions. Check for three feeds, six reads and zero traffic on C during the exchanges. At 64 columns the test then captures each terminal’s Ctrl-Y write, checks the whole link and passes those bytes into another desktop’s Reader. Jo opens Mira’s feed, Lee opens Jo’s and Mira opens Lee’s.

The [second check](../../experiments/network/lab/test_desktops.py) uses the [IPC launcher](../sandbox/README.md) with real tmux and simulated desktops. It checks Help, the shortcuts and manual selection. Mira’s simulated terminal answers Ctrl-Y with an address distinct from every shortcut. The check verifies that Jo’s paste arrives intact between bracketed paste markers and the outer terminal receives no clipboard write.

For GTK, run both checks after preparing the programs and installing the launcher.

```sh
"$HOME/.local/bin/tn-net-test" desktops-gtk-check veth
"$HOME/.local/bin/tn-ipc-test" experiment experiments/network/lab/test_desktops_gtk.py
```

The network check uses the actual window streams without a display. Expect one publication, one read and one reopened note. The [widget check](../../experiments/network/lab/test_desktops_gtk.py) uses GTK 4, PyGObject, fonts and `gtk4-broadwayd` on a private display. A scripted lab splits frames across pipe writes. All three windows exercise the relay, including a link copied while Reader is open, a stale frame during restart, a multiline edit and shutdown.

The machine probe checks that the installation lives in each machine's read-only root. Building a replacement host during a session must leave those paths intact. The supervisor exchanges public bootstrap material, then closes setup access and routes terminal or window data. The [lab transport](workloads/desktop_link.rs) carries the local service streams over pinned QUIC links. Only enrollment and initial placement requests are allowed on the temporary setup path. The [production reader link](../../docs/applications/tn-node.md#serve-one-reader-on-a-private-lan) keeps its existing limits.

## Install

Use an ordinary user on Linux with unprivileged user and network namespaces, a merged `/usr`, `unshare` with `--kill-child`, Bubblewrap with `--disable-userns`, iproute2 with netem seed support, a C compiler, libseccomp headers and system Python with `os.setns`, `os.unshare` and `socket.IP_PKTINFO` (tested with Python 3.14). The kernel needs network namespaces, veth and netem. TUN and TAP also require the [TUN driver](https://docs.kernel.org/networking/tuntap.html) and access to `/dev/net/tun` at launch.

Review the [entry point](launcher.c), [supervisor](supervisor.py), [packet forwarder](wire.py), [machine probe](machine.py) and [build](build.sh). To prepare both desktop modes, replace the first command below with `tests/netlab/desktops --gtk --build-only`. This builds the launcher and the programs, including the separate worker-pinned `target/netlab/tn-app` with the `lab-window` feature. Repeat that build after changing the desktop or its worker. From the repository root run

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

Build the [workload](workloads/direct.rs) in this checkout with the [workspace prerequisites](../../GETTING_STARTED.md#build-on-linux). Keep Cargo's default target directory. After installation run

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
python3 -B tests/netlab/workloads/check.py --compare experiments/network/lab
```

The comparison prints elapsed seconds for each workload. FIFO starts before hashing the shared programs and launching the two roles, and ends when both exit. The network measurement runs from `ready` through the final `note` event, including guest verification. Both measurements include fresh installations and the service restart. They exclude launcher setup, isolation and wiring probes, and unrelated Cucumber scenarios. Durations can differ across successful runs.

The checker expects `fifo.log`, `note-veth.jsonl`, `note-tun.jsonl`, `note-tap.jsonl` and their adjacent `.exit` files. Each exit file must contain zero. The checker requires the IPC isolation probe and live FIFO pair, each requested virtual device and bidirectional workload traffic, matching SHA-256 digests for the four programs, manifest and [script](workloads/note.py), and the complete [permission sequence](../../docs/experiments/virtual-links.md#read-one-signed-note). Keep stderr separate. Only the confined guests run the workload. Each network guest verifies its four read-only executable mounts against the pinned manifest.

For a single path use the installed launcher directly. Changing a medium invokes no Cargo commands. Run the separate live control in the IPC sandbox to see a second success rejected when the owner skips withdrawal. This control builds from source.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/devices.feature
"$HOME/.local/bin/tn-net-test" note veth
"$HOME/.local/bin/tn-ipc-test" ipc features/network/devices.feature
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
    python3 tests/netlab/workloads/check.py --relay "$medium" < "$out/$medium.jsonl"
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
python3 tests/netlab/workloads/check.py --screen-exit mixed < "$out/exit.jsonl"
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
