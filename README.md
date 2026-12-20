# Trust Network

Trust Network is a Rust reference implementation of [the Trust Internet](docs/trust-internet-design.md). The goal is to make it affordable for people and small organizations to build distributed applications from services they can choose, combine and replace.

[Save, play and share personal files](docs/applications/files.md) with the signed Files and Viewer packages. The [unattended trial](experiments/local-applications/files.py) runs the complete workflow with local IPC and virtual media devices.

## Start a personal network

Mira can create a network, save a signed note and read it again after a restart on one Linux machine. After [installing dependencies](#build-and-test-on-linux), the entire example runs offline. Use disposable data in a fresh home. The [operator guide](docs/applications/tn-node.md) explains key protection and backups.

Build from the repository root. In **each of three terminals** at that root, use the same environment.

```sh
export PATH="$PWD/target/debug:$PATH"
export TN_HOME="$HOME/.tn-orchard"
```

In the first terminal, initialize once. Choose a passphrase for the signing agent and wait for the operator to report `ready`.

```sh
cargo build --locked --offline -p tn -p tn-node -p tn-agent
tn init --network home
tn start
```

Check the two [IDs and key fingerprints](docs/applications/tn.md#read-ids-and-fingerprints) printed by `tn init`. The network and its storage service (IDS) each have their own ID and key. Use `tn status` to see them again or `tn -o json status` for scripts.

In the second, run `tn-agent serve` and unlock the vault. In the third, run the following commands one at a time. Check requests and type `yes` in the corresponding console. The agent asks before creating the persona, signing the registration and signing the note. The operator approves enrollment and collection placement. Here Mira accepts the home network as recovery signer for her credential.

```sh
tn status
tn persona create personal
tn network enroll personal --network home
tn persona use personal --network home
tn whoami
tn collection create notes --schema personal/note/1
tn collections
key=$(printf Friday | sha256sum | cut -d' ' -f1)
printf 'Meet at the orchard' > "$TN_HOME/friday.txt"
tn put "notes/$key" "$TN_HOME/friday.txt" --schema personal/note/1 --expected 0
tn get "notes/$key"
tn stop
tn agent lock
```

Restart with `tn start` and `tn-agent serve` in their original terminals. Run `tn get "notes/$key"` again in the third. Expect revision 1 and “Meet at the orchard”. The IDS can read this note. Use `tn describe item "notes/$key"` to inspect the signed record and its acceptance receipt. See the [participant guide](docs/applications/tn.md) for working with existing networks and more than one persona.

### Remember your storage service

With both consoles running, give the home IDS a name in `personal@home`. The preview checks the destination and shows the cost and required permissions. It leaves the definition query for an explicit `--execute`.

```sh
storage=$(tn status -o json | python3 -c 'import json,sys; print(json.load(sys.stdin)["storage"])')
tn service add desk "$storage" --profile ids/2
tn service default desk --profile ids/2
tn service preview notes --schema personal/note/1
tn context show
```

[Remember applications and export selected preferences](docs/applications/tn.md#remember-services-and-applications). A preferred service cannot move the notes.

### Reach a reader on another machine

For two Linux machines on a private LAN, use the [operator link policy](docs/applications/tn-node.md#serve-one-reader-on-a-private-lan) and [reader invitation](docs/applications/invitations.md#join-over-a-private-lan). Without an explicit link policy the operator continues to use local IPC. To try a relay, cut a link during playback or test a shared budget on one Linux host, use the [isolated virtual lab](tests/netlab/README.md).

### Attach to another network

Keep the home note and your current context. Get an invitation from the family operator and compare its fingerprint independently. On this Linux host, both participants need access to the [local IPC endpoint](docs/architecture/transport.md).

```sh
tn network join family.json --inspect
tn network join family.json --name family --fingerprint DIGEST
tn network list
```

[Check or issue an invitation](docs/applications/invitations.md) and [choose whether to enroll](docs/applications/tn.md#attach-and-register). A [one-use offer](docs/applications/invitations.md#offer-one-enrollment) asks for separate confirmation. Joining alone adds no personas, permissions or federation agreement. [Read one family note and return home](docs/applications/tn.md#read-a-family-note-and-return-home) even when family goes offline.

To use your home credential at family, [offer just that credential](docs/applications/federation.md). The family operator can accept it and separately allow you to read a note. [Run the offline exercise](experiments/network/personal.py) with two networks and a separate reader.

### Keep selected preferences private

Mira can save the service she chose in an encrypted record on her own IDS. The alias stays local. The agent creates a collection key and asks separately before signing a revision.

```sh
tn private create orchard --cache
tn private publish orchard --include services,apps
tn private show orchard
```

[Preview a restore and work offline](docs/applications/private-collections.md) or [back up one selected software key](docs/applications/signing-agent.md#back-up-one-software-signing-key). The provider can still see addresses, revision counts, times and sizes.

For a disposable login, [create a separately locked password vault](docs/applications/passwords.md). Passwords stay in the trusted agent terminal and encrypted records. You can [move a vault to another IDS and approve a reader](docs/applications/passwords.md#move-to-a-host-and-pair-a-reader).

```sh
tn vault create personal --storage local
tn vault unlock personal
tn password add --vault personal
tn password list --vault personal
tn vault lock personal
```

[Back up and restore a vault](docs/applications/passwords.md#back-up-and-restore-a-vault) before relying on the only installation. A key-only file needs a separate copy of the records.

### Use a second installation

[Bring just `personal` to another installation](docs/applications/tn.md#bring-a-selected-persona-to-another-installation). Start a second home and agent, check the [local IPC endpoint](docs/architecture/transport.md) and public attachment and run `tn persona receive` with a new request filename. On the source, `tn persona send` starts with an empty selection. Choose the keys, contexts and private data explicitly. Verify both fingerprints before accepting. A copied signing key works anywhere it is recognized. For independent withdrawal use a [separate reader](docs/applications/private-collections.md#give-a-separate-reader-access-to-ciphertext).

### Recover without the original installation

Before relying on a sole copy, [set up recovery](docs/applications/recovery.md) with two [independent providers](docs/services/recovery.md). Mira keeps the random words apart from the authenticated card. She backs up selected keys, then saves the encrypted data archive separately. A clean installation needs no working home directory or signing agent to reach either provider.

The [printable drill](docs/applications/recovery-drill.md) and [unattended exercise](experiments/network/recovery.py) reopen Friday’s note after a verified final cutoff, check a family-hosted item and sign a new edit. Without a final cutoff, [rebuild with a fresh network](docs/applications/recovery.md#unplanned-loss) and keep uncertain history isolated. The exercise loses all participant installations on one host. A disaster that takes the host also takes its local pipes.

## Explore the lab

A group can set its own rules for membership and access, hire an archive or a payment provider, and cooperate with other groups on agreed terms. The practical test is what people can keep doing when one of those providers leaves.

Consider a neighborhood film society. A filmmaker wants to sell access to a film. The library wants to list it. Households can store encrypted copies and earn credits for delivery. Can a member finish watching if the filmmaker goes offline? Can the households show what they earned? [Kerux](applications/kerux) lets you run that experiment.

This repository contains a Rust client library (SDK), service implementations, example applications and a local lab. You can run the whole lab on one Linux machine. The experiments use real files and digital signatures. The lab issues its own test credits for payments.

[Build and test](#build-and-test-on-linux) · [Try the applications](#try-the-applications) · [Run or write a scenario](#run-or-write-a-scenario) · [Create an application](#create-an-application) · [Documentation map](docs/README.md)

## How it works

A **trust network** is a group of participants who agree on whose credentials they recognize and who may contact which services. Two networks can recognize selected records from each other while keeping their own rules. The [network scenarios](features/network/networks.feature) show what happens when they disagree.

1. **Identify the parties.** A participant starts with a trusted public file called an *attachment*. It lists credentials for roles such as the network and calculator. Each credential pairs an identity with a public signing key. The [signing agent](docs/applications/signing-agent.md) keeps participant keys in an encrypted vault or uses an external signer. The lab uses disposable private wallets. The [network directory](docs/services/directory.md) recognizes the current signing key and returns the signed profiles and endpoints the participant offers. A storage provider hosts assigned collections. Mira can rotate her key while that provider is offline.
2. **Open a circuit.** The network checks whether the caller may reach the service. The two endpoints establish an authenticated, encrypted conversation called a *circuit*. For example, a reader who knows a ciphertext hash can request a quote. The Archive checks the block order and the IDS controls disclosure of private descriptions.
3. **Exchange evidence.** Each provider makes its own decisions and signs records that others can check. A clearinghouse can establish that a worker earned 90 credits. Only the custodian holding the funds can pay them. If a reply disappears, the caller can retry the same payment instruction without paying twice.

The [economic model](docs/trust-internet-design.md#the-economics-of-infrastructure-and-cooperation) looks at the costs of coordinating independent providers. The [protocol overview](docs/trust-internet-design.md#2-protocol-architecture) describes identity, claims and circuits. The [service profile guide](docs/protocols/service-profiles.md) explains how providers describe their operations, permissions and guarantees.

## Build and test on Linux

Use Rust 1.89 or later with Cargo, a linker and the libsodium and zlib development libraries. The lab uses local files, locks, hard links and named pipes. The full test suite also needs Python 3.8 or later with SQLite, GNU coreutils, qrencode, zbarimg and FFmpeg and FFprobe with libaom-av1 and libopus encoding, WebM segmentation and AV1 and Opus decoding. On Debian or Ubuntu, install the native dependencies alongside Rust with `sudo apt install build-essential libsodium-dev zlib1g-dev python3 coreutils qrencode zbar-tools ffmpeg`.

Run from the repository root. The tests inspect the workspace and a separate SDK client offline, so fetch dependencies for both on the first run.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path tests/architecture/consumer/Cargo.toml
cargo build --workspace --locked
cargo test --workspace --locked
```

The build puts `tn`, `tn-agent`, `tn-node`, `tn-recovery`, `trust-share`, `trust-calculator` and `kerux` in `target/debug/` by default. You can try the applications as soon as the build finishes. The [default tests](tests) include file transfers and media decoding. The [longer experiments](experiments) run separately.

## Try the applications

Each example starts in the repository root and creates its own temporary directory. Keep these directories private. The lab puts several participants’ wallets on one machine so you can play each role. The [independent operator guide](docs/applications/kerux-operators.md) shows how to run services with separate homes and wallets.

To [browse a working network](docs/applications/tn.md#browse-a-working-network), run `python3 experiments/identity/tn.py --browse` after building the workspace. Try `open @report`, `follow inventory`, `actions` and `quit`. The [participant guide](docs/applications/tn.md) covers signing agent setup, wallet import, key rotation and network registration.

To try [independent personas](docs/applications/tn.md#choose-a-persona), run `python3 experiments/identity/tn.py`. A calendar and publisher receive different credentials. Nightingale can publish a link to Mira's report without giving the publisher access to Mira's keys. To choose your own, start the [agent](docs/applications/signing-agent.md#start-and-stop) and run `target/debug/tn persona create personal` and `target/debug/tn persona create nightingale`. Each needs its own network admission.

To try identity resources, [save a film and edit the note](docs/services/identity.md#save-and-reopen-a-film), [open it in a different player](docs/applications/first-application.md#open-one-film-in-another-application) or [move the watchlist while a writer is connected](docs/services/identity.md#move-a-collection-and-reopen-it). Each example provisions its own installation.

### Ask the calculator

Start a small network called a village. The `trust-share` command sets up the lab and calls the [calculator](applications/calculator) as Mira, one of the participants it creates. This example needs no archive or payment account.

```sh
work=$(mktemp -d)
target/debug/trust-share init "$work/village" --calculator-only
target/debug/trust-share calc "$work/village" 19 23
```

Expect `42`. To see who can ask the question, run `tests/architecture/verify.sh`. It starts the calculator as a separate process. The [independent SDK client](tests/architecture/consumer) gets 42 for Mira and a circuit refusal for a registered observer.

### Run a transfer

Mira publishes a file for a named reader and hires an inspection service called the *runner* to report its size and digest. The archive holds encrypted blocks. The private ticket contains the decryption key. The reader checks the file against the runner’s signed result before acknowledging pickup.

```sh
bin=target/debug/trust-share
work=$(mktemp -d)

"$bin" init "$work/village"
dd if=/dev/urandom of="$work/cut.bin" bs=1024 count=45 status=none
"$bin" share "$work/village" "$work/cut.bin" "$work/ticket.json" --to reader
"$bin" status "$work/village"

"$bin" fetch "$work/village" "$work/ticket.json" "$work/copy.bin" \
  --as reader --receipt "$work/receipt.json"
cmp "$work/cut.bin" "$work/copy.bin"
"$bin" status "$work/village"
"$bin" verify "$work/village/attachment.json" "$work/receipt.json"
```

The offer reserves enough for at least 60 KiB of inspection. The first `status` shows 120 credits reserved and a runner balance of zero. After pickup, `cmp` succeeds silently. At two credits per started KiB, the 45 KiB inspection earns 90 credits. The second `status` shows one job and no outstanding reservation. `verify` checks the payment and the release of the remaining 30 credits using just the public attachment and receipt.

Repeat the `fetch` command with the same paths to recover the receipt without a second payment. See the [file-sharing guide](applications/trust-share) for interrupted uploads, audits and pickup from another machine. The `share` command accepts files up to 16 MiB. For larger files, try [indexed storage](docs/architecture/cas-swarm-walkthrough.md).

### Change archive hosts

The reader keeps the same ticket when the encrypted file moves to another archive. The second host signs its own retention receipt. This experiment takes the first host offline and recovers the file from a Python/SQLite host by purchasing its blocks directly.

```sh
cargo build --release --locked
work=$(mktemp -d)
python3 interop/experiment.py setup --directory "$work"
python3 interop/experiment.py migrate --directory "$work"
cmp "$work/source" "$work/restored"
target/release/trust-share verify "$work/village/attachment.json" "$work/posting"
```

The [Archive service guide](docs/services/archive.md) includes the wire format, signed examples and conformance tests for both implementations.

### Stream a Kerux film

Generate a four-second AV1 and Opus film in WebM, publish it and issue a viewing pass. Ask [Kerux](applications/kerux) for the third second alone. Segment numbering starts at zero.

```sh
work=$(mktemp -d)
v="$work/village"
k=target/debug/kerux
t=target/debug/trust-share
"$t" init "$v"
sh experiments/kerux/kerux-fixture.sh "$work/source"
"$k" publish "$v" "$work/source/film.m3u8" 'Night screening' "$work/edition"
"$k" admit "$v" "$work/edition" reader --bytes 2000000 "$work/pass"
"$k" play --start 2 --count 1 "$work/edition" "$work/pass" "$work/receipts" \
  "$v/attachment.json" "$v/wallets/reader.json" -- "$t" serve "$v" > "$work/seek.webm"
cmp "$work/seek.webm" "$work/source/cut-02.webm"
```

A silent `cmp` confirms the selected segment matches the source. Continue with [catalog browsing and playback](docs/applications/kerux-streaming.md), [recovery after a lost reply](docs/applications/kerux-hardening.md) or [buying delivery from households](docs/applications/kerux-indexed.md#buy-access-and-play-from-households). The [organizer exit trial](docs/experiments/kerux-exit.md) tests whether a member can finish the film after losing the studio, a catalog and a delivery provider.

## Run or write a scenario

For repeated Linux checks, [install the offline launcher and build the acceptance programs](tests/sandbox/README.md#build-once-and-run-scenarios). Use `~/.local/bin/tn-ipc-test spec --development` for short checks, `spec --integration` for broader process coverage and `spec --system` for every offline feature, including real-time recovery and media transfers. Rebuild the programs after changes to compiled inputs. The [measurements](docs/experiments/offline-tests.md) separate test time from compilation.

A scenario describes an outcome in a plain-text file using a format called Gherkin. The [Cucumber test runner](tests/acceptance/main.rs) matches each `Given`, `When` and `Then` to a Rust function. Each scenario gets a fresh temporary directory. Select a file with `--input` or match a scenario title with `--name`.

```sh
cargo test --locked --test spec -- --input features/applications/file_sharing.feature
cargo test --locked --test spec -- --name 'Friday editor'
cargo test --locked --test spec -- --name 'Reserving the last credits'
```

The [Friday editor](features/services/production.feature) collects the result for the cut that was ordered even after a new cut is published. The [credit race](features/services/accounts.feature) puts two callers in competition for the same funds.

To write a scenario, combine [existing steps](tests/acceptance/file_sharing.rs) around a new question. Can the reader still collect after Mira spends bandwidth auditing the archive? Try it under `target/` before adding it to the suite.

```sh
trial=$(mktemp -d target/scenario.XXXXXX)
cat > "$trial/audit.feature" <<'EOF'
Feature: Auditing and pickup have independent orders

  Scenario: A reader can collect after Mira audits the file
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And Mira audits one block of her retained inventory
    Then the audit consumed bandwidth with the full reservation still open
    When the reader fetches the share after both clients restart
    Then the destination file matches its source byte for byte
    And the retained evidence accounts for a single 90 credit fee
EOF
cargo test --locked --test spec -- --input "$trial/audit.feature"
```

Check for **one scenario and seven passing steps**. Use paths relative to the repository root. An unmatched path can report success with zero scenarios. To include a scenario in the default run, save it in a `.feature` file under [features](features). A missing step definition fails the run.

## Create an application

Start with a decision the application needs to make. For a film society with 42 seats, the calculator can add two group sizes. The society decides whether everyone fits. A seating inquiry needs no access to the calculator’s keys or journals.

[Build a screening room client](docs/applications/first-application.md) walks through a complete Rust example. You’ll create an application package, call the calculator through the SDK and add two scenarios for the last available seat and the first person over capacity.

[Open one Kerux film in another player](docs/applications/first-application.md#open-one-film-in-another-application) with an item grant. The independent player can read the selected note. A separate society client can [follow the list](docs/applications/first-application.md#follow-the-societys-watchlist) and keep reading after Mira withdraws updates.

- **For a standalone client**, depend on the [root SDK](src/lib.rs). The [outside client](tests/architecture/consumer/src/main.rs) shows how to load a trusted attachment, open a circuit with an agent signing handle or a lab wallet and send a query.
- **For a workspace application**, put application-specific choices in `applications/<name>/`. Reuse [capabilities](capabilities) for tasks such as reading encrypted objects. The [lab](tools/trust-lab) provisions demonstration identities separately.
- **For a new service**, identify who has authority to make the decision. A room operator accepting bookings must check capacity and claim the seats together. The [workspace guide](docs/architecture/workspace.md) maps those responsibilities to packages and explains dependency rules.

## Explore the implementation

Each stateful Rust service keeps its own journal of committed events. In the lab, look under `village/providers/<provider-id>/`. A household stores its custody journal in its own home. A command checks current state under a lock and can append an event. A query reads that history to answer a question such as how much credit remains available. Payment and household custody can reuse a cached view and replay the remaining events. If the cache is missing or damaged, they rebuild from the journal.

| Question | Further reading |
| --- | --- |
| Which package owns a decision? | [Workspace map](docs/architecture/workspace.md) and [dependency checks](tests/architecture) |
| How can Mira withdraw Jo’s editorial permissions while letting him read? | [Authorization and service profiles](docs/protocols/authorization.md) and [collection scenarios](features/services/authorization.feature) |
| How does the network find a participant’s signing key? | The [directory](services/directory/README.md) returns the recognized credential directly. The [identity data service](services/identity/README.md) supplies signed descriptors. |
| What survives a crash or a lost reply? | [Event store](crates/trust-store), [recovery scenarios](features/network/event_history.feature) and [architecture decisions](docs/decisions/) |
| How does an earned fee become a payment? | [How services work together on a file inspection](docs/architecture/service-composition.md) and [the Rust accounting scenarios](features/services/accounts.feature) |
| How do households earn credits for storing and delivering files? | [Paid storage walkthrough](docs/architecture/cas-swarm-walkthrough.md) |
| What does a month of viewing cost under different offers? | [Screening and pricing experiments](docs/experiments/kerux-experiments.md) |
| Which results can I reproduce? | [Experiment guide](experiments) and [milestones](MILESTONES.md) |
