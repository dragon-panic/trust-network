# Build a screening room client

A film society has a room with 42 seats. Two groups want to attend. The network’s calculator adds the group sizes. Your application decides whether the total fits. This is a query about capacity. It reserves no seats.

The example adds a Rust binary and two acceptance scenarios to your checkout. Start at the repository root after [setup](../../README.md#build-and-test-on-linux). Use a fresh application name if `applications/seating` already exists. For a client in a separate repository, see the [standalone Cargo workspace](../../tests/architecture/consumer).

## Create the package

The [workspace manifest](../../Cargo.toml) includes `applications/*`. Create `applications/seating/src` and put this in `applications/seating/Cargo.toml`.

```toml
[package]
name = "trust-seating"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[dependencies]
trust-network = { path = "../.." }
```

Add `applications/seating/README.md`. The [architecture check](../../tests/architecture/check.py) expects each package to have a guide. A short one will do.

```md
# trust-seating

Ask the calculator for the total size of two groups and report whether
they fit in a 42-seat room. This query makes no reservation.

Build from the workspace root with `cargo build -p trust-seating`.
Run `target/debug/trust-seating ATTACHMENT WALLET GROUP_A GROUP_B COMMAND [ARG ...]`.
The command connects to the calculator over standard input and output.
```

## Call the calculator

Save this as `applications/seating/src/main.rs`. The [SDK](../../src/lib.rs) reads the public attachment and the caller’s private wallet. The attachment supplies the network ID and the credential the client expects the calculator to prove. The remaining arguments start a process that carries the conversation.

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

The [calculator handler](../../applications/calculator/src/lib.rs) accepts a pair of signed 64-bit integers on a query circuit. Parsing the group sizes as unsigned counts rejects negative attendance. A refused circuit or a failed calculation stops the program before it prints a seating decision.

## Try the boundary

Build once without `--locked` so Cargo records the new package in `Cargo.lock`. The lab provisions a calculator and two callers. Only Mira has permission to use it.

```sh
cargo build -p trust-seating -p trust-calculator -p trust-cli
work=$(mktemp -d)
home="$work/village"
target/debug/trust-share init "$home" --calculator-only
target/debug/trust-seating "$home/attachment.json" "$home/wallets/mira.json" \
  19 23 target/debug/trust-calculator "$home"
target/debug/trust-seating "$home/attachment.json" "$home/wallets/mira.json" \
  19 24 target/debug/trust-calculator "$home"
```

Expect `42 people, fits` and `43 people, too many`. Substitute `observer.json` for `mira.json` to see a circuit refusal. The final `"$home"` is an argument to the calculator server. The client reads only the attachment and the selected wallet from that installation.

## Give the application a scenario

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

In [tests/acceptance/main.rs](../../tests/acceptance/main.rs), add `mod seating;` beside the other modules and `seating: Option<String>,` inside `World`. The harness builds the programs used by its steps. Update the comment about building both programs to include the calculator and seating client. Add these entries to the existing `build.args` array after `"trust-share",` so the test works from a clean checkout.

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

Run the two scenarios, inspect the client’s direct dependencies and check the workspace boundaries.

```sh
cargo test --locked --test spec -- --input features/applications/seating.feature
cargo tree --locked -p trust-seating --depth 1
python3 tests/architecture/check.py
```

Expect two scenarios and six passing steps. The only package directly below `trust-seating` in the tree should be `trust-network`. The [test harness](../../tests) also discovers this file in the default suite. Keep the package, guide, lockfile, feature and step definitions together.

If the society starts taking bookings, two callers could both see the last seat. The service responsible for the room would need to check availability and record a reservation in one decision. The [last-credit scenario](../../features/services/accounts.feature) exercises that same problem for a payment custodian. See the [workspace guide](../architecture/workspace.md) for where to put a provider and its signed records.

## Open one film in another application

Mira wants a second player to open one film. Each lab participant has a wallet. Kerux runs with Mira's wallet, the player with its own. The [outside client](../../tests/architecture/consumer/src/main.rs) builds in a separate workspace with just the SDK. It gets the selected edition key from Mira. It knows the watchlist name and accepted edition schemas.

From the repository root, start a fresh lab and publish the short fixture. The share expires in an hour. Keep the signed grant reference so Mira can withdraw it sooner.

```sh
cargo build --locked --offline -p kerux -p trust-cli
cargo build --locked --offline --manifest-path tests/architecture/consumer/Cargo.toml --target-dir target/sdk-consumer
work=$(mktemp -d)
v="$work/village"
k=target/debug/kerux
player=target/sdk-consumer/debug/outside-client
target/debug/trust-share init "$v"
sh experiments/kerux/kerux-fixture.sh "$work/source"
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
