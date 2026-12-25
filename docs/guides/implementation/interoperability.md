# 16. Implement an independent client

[Reference implementation](README.md) · [Protocol](../internals/interoperability.md) · [Previous · Runtime](runtime.md) · [Next · Reading paths](README.md#reading-paths)

Could Mira use a Python client to get the same answer as the Rust executable? Try it with the [calculator](services.md). Ask three questions on one circuit. Make the middle one overflow. Getting a third answer tells you something that a single successful addition cannot.

## Start with bytes you can compare

Use Python 3, libsodium and the [prepared Rust workspace](../../../CONTRIBUTING.md#prepare-the-workspace). Run these checks from the repository root.

```sh
python3 -B interop/identity_resources.py | cmp - interop/identity_resources.json
cargo test --locked --offline -p trust-tests --test identity_resources
```

The first command succeeds silently when every byte matches. [The Python encoder](../../../interop/identity_resources.py) reconstructs a signed circuit introduction using a public test seed. It checks both the signed value and its reference against [the archive examples](../../../interop/vectors.json). The [Rust tests](../../../tests/integration/identity_resources.rs) exercise the same vocabulary, including restricted openings, signed records and mismatched issuers. Keep the published seeds in tests. Generate fresh credentials and a fresh recipient key for live exchanges.

Compare [`wire.sign`](../../../interop/wire.py) with [`signing_bytes`](../../../crates/trust-crypto/src/lib.rs). Each signs the compact UTF-8 JSON representation of an array with four elements, in order.

```text
["trust-internet-lab/1", schema, issuer, body]
```

For an ordinary opening the schema is `ncs/connect/2`. Encode the [`Connect` fields](../../../crates/trust-protocol/src/lib.rs) in declaration order. They are `profile`, `service_profile`, `network`, `service` and `recipient`. Here the profile is `trust-internet/circuit-json-secretbox/1` and the service profile is `addition/1`. A credential contains `id` then `key`, arrays of 16 and 32 octets. The recipient is the client’s 32-byte ephemeral public key. Both network and service carry complete credentials. Two operators can choose the same GUID and hold different keys. [ADR 0092](../../decisions/0092-network-introductions.md) explains why the signer commits to both parts.

The signed envelope contains `issuer`, `body` and the 64-byte Ed25519 `signature`. The request reference is SHA-256 of the compact envelope, including that signature. Sorting object keys or converting a byte array to a hex string changes those bytes. When two implementations disagree, compare the encoded request before debugging the circuit.

## Speak to the Rust provider

The [independent Python client](../../../interop/control.py) already opens a provider process, signs an introduction and checks the welcome. Reuse its circuit code. Its usual application protocol wraps requests in named operations. The calculator expects a pair of integers directly in the frame body.

```sh
cargo build --locked --offline -p trust-cli -p trust-calculator
home="$(mktemp -d)/village"
target/debug/trust-share init "$home" --calculator-only
PYTHONPATH=interop python3 -B - "$home" <<'PY'
from pathlib import Path
import sys
from control import Client, Denied, load
from wire import encrypt, packet, send

home = Path(sys.argv[1])
roles = load(home / "attachment.json")["roles"]
route = dict(network=roles["network"], host=roles["calculator"],
             command=["target/debug/trust-calculator", home])
wallet = load(home / "wallets/mira.json")

with Client(route, wallet, "Query", "addition/1") as c:
    def add(a, b):
        c.seq += 1
        frame = dict(circuit=c.circuit, sequence=c.seq, pattern=c.pattern,
                     reply=False, body=[a, b])
        send(c.process.stdin, encrypt(c.key, frame))
        return c.response(packet(c.process.stdout))

    print(add(19, 23))
    try:
        add(2**63 - 1, 1)
    except Denied as error:
        print(error)
    print(add(19, 24))
PY
```

Expect three lines.

```text
42
addition overflow
43
```

The Python process uses the local test wallet and the two public pins. The child runs the provider. No Rust library is loaded into the Python client.

## Trace the boundaries

The [packet functions](../../../interop/wire.py) use a four-byte unsigned big-endian length and exactly that many payload bytes. Reject zero and lengths above 1 MiB before allocating a body. A short read can be normal. End of input partway through a packet means truncation.

The first packet carries the signed introduction. On success the provider returns a signed `ncs/established/1` welcome inside an `Ok` result. Its body carries the request reference, a 16-byte circuit ID and an 80-byte sealed key. Check its service signature and the request reference. Only then open the sealed session key with the ephemeral recipient secret. The Python code delegates these operations to libsodium.

Subsequent packets contain a fresh 24-byte nonce and an authenticated secretbox ciphertext. The enclosed JSON includes the circuit ID, sequence starting at one, interaction pattern, reply flag and body. [`Client.response`](../../../interop/control.py) checks that the reply answers this request before interpreting `Ok` or `Err`. Overflow is a correlated application refusal. Sequence three can proceed. A broken pipe leaves the outcome unknown. For a command that moves money, follow the [reconciliation rules](consistency.md) before retrying.

For your next profile, capture a successful exchange, a refusal and a mismatched reply. Build deterministic examples alongside the live checks. [The contribution notices](../../../tests/README.md#follow-one-contribution-stream) show how to test a cursor against a different stream or page size. Keep the same discipline when the answer is a signed history somebody expects to read years later.
