# 14. Build a network service

[Reference implementation](README.md) · [Protocol](../internals/services.md) · [Previous · Native clients](native-clients.md) · [Next · Runtime](runtime.md)

Two people ask whether the last seat is available. Both can receive a truthful yes. If both then reserve it, the person at the door has a problem. To see where a service must make that decision, start with one that keeps no business state.

## Run the smallest handler

The [calculator](../../../services/calculator/src/lib.rs) exports `add` for a local caller and `handle` for the provider. Build it and run a normal query and a boundary case in a disposable village.

```sh
cargo build --locked --offline -p trust-cli -p trust-calculator
village="$(mktemp -d)/village"
target/debug/trust-share init "$village" --calculator-only
target/debug/trust-share calc "$village" 19 23
target/debug/trust-share calc "$village" 9223372036854775807 1
```

Expect `42`, then a failed command with `addition overflow`. Both inputs fit in signed 64-bit integers. Their sum in the second call does not. The provider owns that check because any client can send the pair.

```rust
pub fn handle(server: &Wallet, caller: &Caller, (x, y): (i64, i64)) -> Result<i64> {
    caller.for_service(server.credential(), Pattern::Query)?;
    x.checked_add(y).context("addition overflow")
}
```

The local `add` function checks the calculator’s recognized key and calls [`Network::call`](../../../services/service-host/src/lib.rs). The [standalone binary](../../../services/calculator/src/main.rs) instead gives standard input and output, the exposed pair `("calculator", "addition/1")` and a closure calling the same handler to `endpoint::serve`. The [native client](native-clients.md) exercises that second path.

## Put the caller in the right place

```text
signed introduction → select exposed role and profile → check admission
encrypted query     → check circuit and sequence      → construct Caller
Caller + pair       → check target and pattern        → add or refuse
```

Follow [`serve_endpoint`](../../../services/service-host/src/endpoint.rs) into [`Ncs::accept`](../../../services/circuit/src/lib.rs). In the village, the circuit service checks the network pin, current credentials, signature and permission for the caller to reach this service. A separately operated provider can use `Circuit::accept_remote` with its configured authority. For this profile the circuit checks admission again on each operation. Revoke the permission while the client is connected and its next query fails before addition. The [network scenarios](../../../features/network/networks.feature) exercise that cutoff.

[`Circuit::dispatch`](../../../services/circuit/src/lib.rs) constructs `Caller` from the authenticated circuit and received frame. The sender only supplies two numbers as the business request. `Caller::for_service` checks the destination and interaction pattern, refuses a circuit carrying a restricted limit, and returns the actor credential. A service with private records should use the authenticated actor to check rights on the selected record. See the [collection adapter](../../../services/service-host/src/endpoint.rs) for a path that carries limits through to the provider.

## Write a query for the room

In a fresh scratch directory, give the lab’s calculator identity a new profile, `room-capacity/1`. The client supplies the two head counts. The service owns the capacity. Use Bash from the repository root with the same [workspace dependencies](../../../CONTRIBUTING.md#prepare-the-workspace). The program uses the repository’s service host directly.

```sh
cargo build --locked --offline -p trust-cli
room=$(mktemp -d)
mkdir "$room/src"
cp Cargo.lock "$room/"
cat > "$room/Cargo.toml" <<EOF
[package]
name = "room"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1"
serde = { version = "1", features = ["derive"] }
trust-circuit = { path = "$PWD/services/circuit" }
trust-service-host = { path = "$PWD/services/service-host" }
EOF
cat > "$room/src/main.rs" <<'RS'
use anyhow::{Context, Result};
use std::{io, path::Path};
use trust_circuit::Pattern;
use trust_service_host::{Network, endpoint};

#[derive(serde::Deserialize)]
enum Query {
    Remaining(u32, u32),
}

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).context("missing village")?;
    endpoint::serve(
        &Network::open(Path::new(&path))?,
        io::stdin().lock(),
        io::stdout().lock(),
        &[("calculator", "room-capacity/1")],
        |_, service, caller, Query::Remaining(a, b)| {
            caller.for_service(service.credential(), Pattern::Query)?;
            let total = a.checked_add(b).context("count overflow")?;
            42_u32.checked_sub(total).context("too many guests")
        },
    )
}
RS
cargo build --offline --manifest-path "$room/Cargo.toml" --target-dir "$room/target"
target/debug/trust-share init "$room/village" --calculator-only
```

The scratch project gets its own lockfile and build directory. Keep the same shell. Send `{"Remaining":[19,22]}` from the [Python client](../../../interop/control.py), then try a crowd of 43.

```sh
PYTHONPATH=interop python3 -B - "$room" <<'PY'
from pathlib import Path
import sys
from control import Client, Denied, load

root = Path(sys.argv[1])
home = root / "village"
roles = load(home / "attachment.json")["roles"]
route = dict(network=roles["network"], host=roles["calculator"],
             command=[root / "target/debug/room", home])
with Client(route, load(home / "wallets/mira.json"), "Query", "room-capacity/1") as c:
    for counts in ([19, 22], [19, 24], [19, 23]):
        try:
            print(c.call("Remaining", counts))
        except Denied as error:
            print(error)
PY
```

Expect `1`, `too many guests`, then `0`. No seats changed hands. The lab gives Mira circuit access to the calculator identity. Reusing that identity for another profile means checking whether the same callers should have access. This handler allows any admitted ordinary caller to ask. For private bookings, check the credential returned by `for_service` against the room’s own permissions.

## Look up a profile

The [catalog](../../../crates/trust-protocol/src/profiles.rs) exposes `profiles::PROFILES`. Look up a canonical name with `profiles::find("collection/1")`. For a signed service descriptor, verify the signer first. Then `descriptor.body.permissions()` maps the lab role `collection` to the same profile. Use the canonical name when issuing a grant.

For an independent profile, verify the signature on `Signed<ServiceProfile>` under an authority you recognize. Then call [`ServiceProfile::validate`](../../../crates/trust-protocol/src/authorization.rs) on its body. The [contract tests](../../../tests/integration/authorization.rs) cover definitions outside the catalog. [Reproduce the printer example](../../../tests/README.md#reproduce-the-signed-resource-examples) to compare Rust and Python.

For a menu of available actions, `profiles::actions` matches the selected schema names against each operation’s required inputs. Each row from `tn actions` includes `definition`, the [profile digest](../../protocols/service-profiles.md#offer-actions-locally) checked by the photo adapter. Matching a menu entry gives the caller no authority to perform that action.

## Give the service its own home

Read [`enroll` and `query`](../../../tests/acceptance/service_registration.rs) as a second implementation. The operator stops both Identity Data Services (IDS). The calculator owner signs a registration. The network recognizes the key and grants Mira contact. The calculator keeps its own wallet and public attachment. It can serve arithmetic without a collection.

The owner advertises `addition/1` and `subtraction/1` at one location. To add a second operation this way, expose the second role and profile together, dispatch by the selected role and check the caller again. For general inputs use `checked_sub`. The scenario uses small fixed operands. Teach the client to request the exact profile and test an unknown version too.

[`Authority::service_change`](../../../crates/trust-client/src/lib.rs) signs the network GUID, subject, credential revision, profile, connection methods and next service revision. Save that statement before calling `register_service`. The [Identity Resolution Service](../../../services/directory/src/lib.rs) records a service event in the owner’s stream. Two profiles can move independently, yet their updates compete for the same next revision. After a lost reply, resubmit the exact statement. A conflicting update needs a fresh lookup. An empty method list withdraws one profile.

After [building the offline checks](../../../tests/sandbox/README.md#build-once-and-run-scenarios), run both registration scenarios.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/service_registration.feature
```

The tests deliver frames one byte at a time, move one profile, restart the directory and require a replacement key to publish fresh routes. [ADR 0035](../../decisions/0035-irs-service-registration.md) explains the cost of this convenience. Anyone who can see the registrations can also see which profiles share an owner. Use separate identities when that link should stay private.

## When the answer changes something

For the last seat, define a reservation command with a stable request ID. Check availability and append the decision together in the room’s stream. Return the same receipt on an exact retry. Reject the same ID with different terms. A separate query can report availability. The [account scenarios](../../../features/services/accounts.feature) put two claimants in competition for a scarce balance. Apply the same test to a one-seat room. [ADR 0074](../../decisions/0074-command-idempotency.md) explains why a new circuit sequence number cannot identify yesterday’s booking.
