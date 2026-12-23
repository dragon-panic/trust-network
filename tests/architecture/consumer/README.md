# Outside client

This workspace depends only on `trust-network`. Its [program](src/main.rs) accepts a trusted public attachment, a signer (a lab wallet path or `--agent SOCKET`) and a command that connects to a calculator. It asks for 19 + 23 through an authenticated query circuit. It never imports a provider, test helper or provisioning package.

After [setup](../../../GETTING_STARTED.md#build-on-linux), run from the repository root. This starts a calculator subprocess for one call and prints `42`.

```sh
cargo build --locked -p trust-cli -p trust-calculator
work=$(mktemp -d)
target/debug/trust-share init "$work/home" --calculator-only
cargo run --locked --manifest-path tests/architecture/consumer/Cargo.toml -- \
  "$work/home/attachment.json" "$work/home/wallets/mira.json" \
  target/debug/trust-calculator "$work/home"
```

For agent use, replace the wallet argument with `--agent SOCKET`. The client calls `agent.persona(None, false)` for the selected initial credential. Select Mira for this fixture. Configure the executable and [connect rule](../../../docs/applications/signing-agent.md#specify-applications-and-targets) first. For an operator attachment, use `agent.persona(Some(&authority), false)` to resolve the network's current credential. The [process test](../agent.py) supplies that policy and verifies refusal for an unrelated target. In calculator mode the rest form the command that opens the provider stream. Only the calculator needs the home directory argument. Run `"$HOME/.local/bin/tn-ipc-test" architecture` to check both Mira’s result and the observer’s refusal.

The [signing trial](../agent.py) uses `--observed-circuit SOCKET` to discard one introduction and issue two calculator queries on the next. Its `--lock-circuit SOCKET` variant needs agent lock permission. It locks between queries, checks that a new signature fails and completes the second query on the original circuit.

In player mode, insert `--watchlist EDITION_KEY` before the provider command. The client reads one verified entry over a circuit to the IDS and checks its edition key, schema and note. [Run the complete example](../../../docs/applications/first-application.md#open-one-film-in-another-application), including the refusal after withdrawal.

The [agent walkthrough](../../../docs/applications/signing-agent.md#specify-applications-and-targets) installs separate calendar and publisher copies. Use `ATTACHMENT --persona SOCKET` for a local signing probe, `--different` to request another choice or `--network` with an operator attachment to check recognition. The program prints the selected GUID. Each input line names a service role from the attachment, and the client prints `signed` or `denied` for a circuit introduction. Type `close` to release the handle. The probe sends no introduction to a provider. The `--check-denials` test mode verifies that ordinary clients cannot use management or named-key APIs.

The [personal network trial](../../../experiments/network/local.py) uses `ATTACHMENT --personal SUBJECT_GUID` to check the public placement, service profile and IDS route against a trusted attachment without a participant key.

Run `outside-client --private` to check that a standalone application can sign and authenticate a private record with only the SDK.

The [background trial](src/read_task.rs) uses `ATTACHMENT --read-task SOCKET` with a disposable local IRS and IDS, the initial owner credential and two test personas. Its built-in declaration selects the Friday note and a task reply. The native host keeps the agent handles and restricted routes. It pins the [delegated read](../../../docs/decisions/0080-delegated-reads.md) to a fresh task instance for up to 60 seconds and permits no onward handoff. It checks a swapped reference, a broader opening, cancellation and a change of persona. Only the valid task returns the signed record digest and text. The [Notes driver](../../application-runtime/read_task.py) runs this same code through the test service fixture on the CLI and desktop installation.

The [password terminal check](../passwords.py) invokes the standalone client with signing permissions and verifies that an unlocked vault still refuses its metadata request.

The [item scenarios](../../../features/services/item_data.feature) run `ATTACHMENT --item WALLET ADDRESS [SUPPLIER_GUID ...]` with direct and Archive delivery. The output is provisional until the process exits successfully. The separate `--document` fixture opens a signed note with an exact attachment, seeks to the tail and interrupts a full read. It reopens the same revision on a fresh circuit, reuses cached blocks and verifies the complete payload before emitting it.

The [Directory scenario](../../../features/services/record_directory.feature) uses `ATTACHMENT --directory WALLET PROVIDER_GUID` with the same fixture against local and peered providers. Only the chosen provider needs to admit the reader.
