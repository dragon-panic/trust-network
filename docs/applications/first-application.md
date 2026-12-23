# Build a native screening room client

This tutorial builds a native executable with the Rust SDK. To write a sandboxed Trust Network application, [build a portable editor](portable-guest.md).

A film society has a room with 42 seats. Two groups want to attend. The network’s calculator adds the group sizes. Your client decides whether the total fits. This is a query about capacity. It reserves no seats.

You can build the client in its own directory with one dependency, the [public Rust SDK](../../src/lib.rs). The lab provides a calculator, two callers and disposable wallets. Your client needs no provider code and can keep its own release schedule. Work from the Trust Network source root in one Bash session after [Linux setup](../../GETTING_STARTED.md#build-on-linux).

## Create a standalone client

Use a private temporary directory for this exercise. In your own project, keep the manifest, source and generated lockfile together. The path below points at this local checkout. Choose a compatible SDK revision deliberately when upgrading because [formats can change](../decisions/0006-pre-release-compatibility.md).

```sh
cargo build --locked --offline -p trust-calculator -p trust-cli
work=$(mktemp -d)
app="$work/seating"
mkdir -p "$app/src"
cat > "$app/Cargo.toml" <<EOF
[workspace]

[package]
name = "trust-seating"
version = "0.1.0"
edition = "2024"
rust-version = "1.89"

[dependencies]
trust-network = { path = "$PWD" }
EOF
echo "$app/src/main.rs"
```

## Call the calculator

Save this at the path printed above. The [SDK](../../src/lib.rs) reads the public attachment and the caller’s private wallet. The attachment supplies the network ID and the credential the client expects the calculator to prove. The remaining arguments start a process that carries the conversation.

```rust
use std::{env, fs};
use trust_network::{Attachment, Pattern, Result, Wallet, with_channel};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let pins = Attachment::from_json(&fs::read(args.next().expect("attachment path"))?)?;
    let caller = Wallet::from_json(&fs::read(args.next().expect("wallet path"))?)?;
    let a: u32 = args
        .next()
        .expect("first group")
        .to_string_lossy()
        .parse()?;
    let b: u32 = args
        .next()
        .expect("second group")
        .to_string_lossy()
        .parse()?;
    let peer: Vec<_> = args.collect();

    let total: i64 = with_channel(
        &peer,
        pins.role("network")?.id,
        &caller,
        pins.role("calculator")?,
        "addition/1",
        |channel| channel.call(Pattern::Query, &(i64::from(a), i64::from(b))),
    )?;
    let result = if total <= 42 { "fits" } else { "too many" };
    println!("{total} people, {result}");
    Ok(())
}
```

The [calculator handler](../../services/calculator/src/lib.rs) accepts a pair of signed 64-bit integers on a query circuit. Parsing the group sizes as unsigned counts rejects negative attendance. A refused circuit or a failed calculation stops the program before it prints a seating decision.

## Try the boundary

Let Cargo create the client’s lockfile on the first build. The server command after the group sizes carries the conversation over standard input and output. Keep the temporary wallets private.

```sh
cargo build --offline --manifest-path "$app/Cargo.toml" --target-dir "$app/target"
cargo tree --locked --offline --manifest-path "$app/Cargo.toml" --depth 1
home="$work/village"
target/debug/trust-share init "$home" --calculator-only
check_seating() {
    "$app/target/debug/trust-seating" "$home/attachment.json" "$home/wallets/$1.json" \
        19 "$2" target/debug/trust-calculator "$home"
}
check_seating mira 23
check_seating mira 24
```

Expect one direct dependency, `trust-network`, then `42 people, fits` and `43 people, too many`. Now run `check_seating observer 23`. Expect a circuit refusal. Both callers are registered. Only Mira may reach the calculator. Try changing the room capacity in your client and rebuilding it. Neither the service nor the network needs to know how many chairs the society owns.

## Use a participant's identity

The direct wallet belongs to this lab. For a native participant client, [configure an agent policy](signing-agent.md#specify-applications-and-targets) for the executable and its intended providers. Use the [outside client](../../tests/architecture/consumer/README.md) to see how `Agent::persona` supplies a signing handle. For a routed service use `Authority::channel` with the trusted network attachment. The [SDK examples](../../src/lib.rs) show how to resolve a collection and handle unavailable providers. Generate local API documentation with `cargo doc --locked --offline -p trust-network --no-deps` and open `target/doc/trust_network/index.html`.

For a reader, start with [signed publications](publications.md#implement-a-reader) and the [public reader API](../../src/publications/reader.rs). To add your program to this repository, see the [workspace exercise](#add-the-client-to-the-workspace) and [contributor guide](../../CONTRIBUTING.md).

## Open one film in another application

Mira wants a second player to open one film. Each lab participant has a wallet. The service fixture runs with Mira's wallet, the player with its own. The [outside client](../../tests/architecture/consumer/src/main.rs) builds in a separate workspace with just the SDK. It gets the selected edition key from Mira. It knows the watchlist name and accepted edition schemas.

Install the [media dependencies](../../CONTRIBUTING.md#prepare-the-workspace). From the repository root, start a fresh lab and publish the short fixture. The share expires in an hour. Keep the signed grant reference so Mira can withdraw it sooner.

```sh
cargo build --locked --offline -p trust-tests --features trust-tests/service-fixtures -p trust-cli
cargo build --locked --offline --manifest-path tests/architecture/consumer/Cargo.toml --target-dir target
work=$(mktemp -d)
v="$work/village"
k=target/debug/service-fixture
player=target/debug/outside-client
target/debug/trust-share init "$v"
sh tests/media/short.sh "$work/source"
"$k" publish "$v" "$work/source/film.m3u8" 'Night screening' "$work/edition"
key=$("$k" watchlist "$v" save "$work/edition" --note 'Friday')
grant=$("$k" watchlist "$v" share "$key" player "$(( $(date +%s) + 3600 ))")
open_film() {
    "$player" "$v/attachment.json" "$v/wallets/player.json" --watchlist "$key" "$k" serve-ids "$v"
}
open_film
"$k" watchlist "$v" withdraw "$grant"
if open_film 2>"$work/refusal"; then exit 1; fi
grep 'resource permission denied' "$work/refusal"
```

The player prints the edition reference and Friday, then receives a refusal. The IDS checks the caller before looking for the key. The player cannot enumerate other titles. Paid playback still needs a separate pass.

## Follow the society's watchlist

The [SDK](../../crates/trust-client/src/resources.rs) wraps a circuit with `resource_channel(network, provider, channel)`. Use credentials from the trusted attachment. Here `player`, `society` and `owner` are clients on three separate circuits. The owner accepts independent grants for listing and subscribing, each issued to the society's GUID.

```rust
let list = Collection::named(mira.id(), "media/watchlist/1");
let film = player.read(list.item(key), "media/watchlist-entry/1")?;
let target = Target::Collection(list);
let mut grants = Vec::new();
for permission in [target.read(), target.subscribe()] {
    grants.push(owner.grant(target, mira.sign(Grant {
        issuance: Id::new()?,
        subject: society_id,
        service: provider.id,
        profile: "ids/2".into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![permission]),
        through,
    })?)?);
}
let initial = society.snapshot(target)?;
let mut next = initial.page.and_then(|page| page.next);
while let Some(after) = next {
    next = society.continue_snapshot(target, initial.cursor, after)?.next;
}
let batch = society.poll(target, initial.cursor)?;
let resumed = society.poll(target, batch.cursor)?;
let receipt = owner.withdraw(list, mira.sign(Revoke { grant: grants[1] })?)?;
assert_eq!(receipt.body.grant, grants[1]);
assert!(society.poll(target, resumed.cursor).is_err());
```

The SDK checks the IDS signature, profile and grant before returning the receipt. Save it if you need evidence of the cutoff. The watchlist withdrawal command prints this receipt as JSON.

Process each page before following its continuation. Commit each batch with its cursor. The [runnable examples](../../tests/acceptance/resource_access.rs) edit an entry before the first poll and withdraw the subscription while the circuit stays open. Listing still works after restart. See [what each grant allows](../protocols/authorization.md#delegate-access-to-identity-resources).

```sh
cargo test --locked --offline --test spec -- --input features/services/resource_access.feature
```

## Add the client to the workspace

Optional contributor exercise. Use a scratch checkout with no existing `tools/seating` package. Copy the client source above into `tools/seating/src/main.rs`. Use the package manifest below so Cargo can inherit the workspace settings.

The [workspace manifest](../../Cargo.toml) includes `tools/*`. Create `tools/seating/src` and put this in `tools/seating/Cargo.toml`.

```toml
[package]
name = "trust-seating"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[dependencies]
trust-network = { path = "../.." }
```

Add `tools/seating/README.md`. The [architecture check](../../tests/architecture/check.py) expects each package to have a guide. A short one will do.

```md
# trust-seating

Ask the calculator for the total size of two groups and report whether
they fit in a 42-seat room. This query makes no reservation.

Build from the workspace root with `cargo build -p trust-seating`.
Run `target/debug/trust-seating ATTACHMENT WALLET GROUP_A GROUP_B COMMAND [ARG ...]`.
The command connects to the calculator over standard input and output.
```

Run `cargo build --offline -p trust-seating` once so Cargo updates the root lockfile. Repeat the [boundary checks](#try-the-boundary) with `target/debug/trust-seating` as the client.

### Give the client a scenario

Create `features/applications/seating.feature`. The first step already exists in [network.rs](../../tests/acceptance/network.rs). It provisions a fresh calculator village for each scenario.

```gherkin
Feature: Check attendance before booking a room

  Scenario: The last seat is available
    Given a village with a client and a calculator
    When Mira checks groups of 19 and 23 for the screening
    Then the seating client reports "42 people, fits"

  Scenario: One person would have to stand
    Given a village with a client and a calculator
    When Mira checks groups of 19 and 24 for the screening
    Then the seating client reports "43 people, too many"
```

In [tests/acceptance/main.rs](../../tests/acceptance/main.rs), add `mod seating;` beside the other modules and `seating: Option<String>,` inside `World`. The harness builds the programs used by its steps. Add these entries to the existing `build.args` array after `"trust-share",` so the test works from a clean checkout.

```rust
"--bin",
"trust-calculator",
"--bin",
"trust-seating",
```

Save the new step definitions in `tests/acceptance/seating.rs`. They run the same binary as the shell example and retain the answer only for this scenario.

```rust
use super::{World, binary};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use std::process::Command;

#[when(expr = "Mira checks groups of {int} and {int} for the screening")]
fn check(w: &mut World, a: u32, b: u32) -> Result<()> {
    let home = w.temp.0.join("village");
    let output = Command::new(binary("trust-seating"))
        .arg(home.join("attachment.json"))
        .arg(home.join("wallets/mira.json"))
        .args([a.to_string(), b.to_string()])
        .arg(binary("trust-calculator"))
        .arg(home)
        .output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    w.seating = Some(String::from_utf8(output.stdout)?.trim().to_owned());
    Ok(())
}

#[then(expr = "the seating client reports {string}")]
fn report(w: &mut World, expected: String) {
    assert_eq!(w.seating.as_deref(), Some(expected.as_str()));
}
```

Run these two subprocess scenarios with the direct Cargo harness in your scratch checkout. Its preparation step builds the additional binaries. The [offline launcher](../../tests/sandbox/README.md) mounts a fixed set of programs for `spec` that excludes the calculator and seating executables. Before contributing scenarios that require additional binaries, account for that [executable list](../../tests/sandbox/launcher.c), the [builder](../../tests/sandbox/build_spec.py) and both test paths.

```sh
cargo test --offline --locked --test spec -- --input features/applications/seating.feature
cargo tree --offline --locked -p trust-seating --depth 1
python3 tests/architecture/check.py
```

Expect two scenarios and six passing steps. The only package directly below `trust-seating` in the tree should be `trust-network`. The [test harness](../../tests) also discovers this file in the default suite. Keep the package, guide, lockfile, feature and step definitions together.

If the society starts taking bookings, two callers could both see the last seat. The service responsible for the room would need to check availability and record a reservation in one decision. The [last-credit scenario](../../features/services/accounts.feature) exercises that same problem for a payment custodian. See the [workspace guide](../architecture/workspace.md) for where to put a provider and its signed records.
