# Test local IPC with IP sockets disabled

The signing agent binds a Unix socket and checks the peer's UID, PID and executable. A sandbox that denies `bind` or `getsockopt` prevents that check, even in a writable directory. This Linux launcher runs both sides together and keeps the actual agent policy in force.

## Run

Use the installed launcher from a host terminal or as a separately approved test command. On its own it runs the [architecture checks](../architecture/README.md), then the seven [participant](../../features/applications/tn.feature) and eight [persona](../../features/applications/personas.feature) scenarios. Every invocation first [tests the boundary](probe.py), including a separate client process, Unix peer credentials, a FIFO, a refused socket bind outside the writable tree and four denied IP socket attempts.

```sh
~/.local/bin/tn-ipc-test probe
~/.local/bin/tn-ipc-test
~/.local/bin/tn-ipc-test architecture
~/.local/bin/tn-ipc-test spec features/applications/personas.feature features/network/networks.feature
~/.local/bin/tn-ipc-test experiment experiments/identity/tn.py
~/.local/bin/tn-ipc-test workspace
```

Use repository-relative paths. Combine several features or unattended experiments in one invocation to share a build. The workspace command copies the mounted source trees into `/work/target/checkout` before running `cargo test --workspace --locked --offline`. This keeps late documentation tests on the same sources as the initial build while you keep editing. Each run starts with an empty build directory and discards it at exit. Test output goes to the terminal. There is no interactive input from the host. The agent checks create their own controlling terminal.

## Install a trusted copy

Follow the [Linux setup](../../README.md#build-and-test-on-linux), including fetching both Cargo workspaces. Use a Linux host with unprivileged user namespaces, a merged `/usr`, system Rust, Cargo, Python and native build tools under `/usr`, a C compiler, libseccomp headers and [Bubblewrap](https://github.com/containers/bubblewrap) with `--ro-bind-fd` and `--disable-userns`. Tested with Bubblewrap 0.13.1. The sandbox does not mount a personal rustup installation.

Review [the launcher](launcher.c) and [build command](build.sh). From the repository root, install once as your own user. Keep the destination outside directories writable by the coding agent.

```sh
tests/sandbox/build.sh
install -D -m 0700 target/tn-ipc-test "$HOME/.local/bin/tn-ipc-test"
"$HOME/.local/bin/tn-ipc-test" probe
```

The build records absolute paths to this checkout and the cached Cargo registry. Rebuild and review before replacing the installed executable if either moves or the launcher changes. Changes to test selectors in [run.py](run.py) take effect inside the sandbox on the next invocation.

When using Codex with restricted networking, give recurring approval only to the installed binary's **absolute path**. Run that command outside the parent socket filter because child processes inherit restrictions. Bubblewrap applies the test policy before starting any project code. A failed setup stops the run. Keep general network access disabled. An approval for a writable checkout script, a compiler or an arbitrary command runner would let other commands run outside both sandboxes.

## What a test can reach

- The launcher starts a fresh network and PID namespace, clears the environment, closes extra descriptors and disconnects stdin. A [seccomp filter](https://man7.org/linux/man-pages/man3/seccomp_rule_add.3.html) permits only Unix socket creation and blocks io_uring. Even loopback TCP and UDP are unavailable.
- The source trees, manifests, `/usr` and cached Cargo registry are read-only. The host home, Git metadata, agent settings, host `/tmp`, runtime directory and host build output are absent. Keep private files and live host sockets out of the mounted source and dependency trees. Read-only mounts can still expose existing contents.
- The test workspace is `/work`. A private tmpfs at `/work/target` holds builds, homes and socket files. Both `TMPDIR` and the guest `/tmp` point into that tree. The tests use real processes, executable files and `/proc` inside this namespace. They cannot contact another installation through the host's abstract socket namespace.
