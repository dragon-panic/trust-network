# 13. Build a native client

[Reference implementation](README.md) · [Protocol](../internals/clients.md) · [Previous · Recovery](recovery.md) · [Next · Network services](services.md)

Friday’s screening room has 42 seats. Mira has 19 names on her list. Jo has 23 on his. A calculator can tell Mira how many people to expect. The decision to let another person in belongs to whoever controls the door. Keep that distinction in mind when deciding what to put in a client.

Start with the [outside client](../../../tests/architecture/consumer/src/main.rs). It lives in a separate Rust workspace. Its [manifest](../../../tests/architecture/consumer/Cargo.toml) declares a single dependency, the [public SDK](../../../src/lib.rs). You can build the client without linking the calculator, the directory or the lab that issues the test credentials.

## Run one query as two people

From the repository root, use Bash and the [cached workspace dependencies](../../../CONTRIBUTING.md#prepare-the-workspace). The first build supplies the lab and provider. The second builds the client from its own lockfile. Both use the root target directory.

```sh
cargo build --locked --offline -p trust-cli -p trust-calculator
manifest=tests/architecture/consumer/Cargo.toml
cargo tree --locked --offline --manifest-path "$manifest" --depth 1
cargo build --locked --offline --manifest-path "$manifest" --target-dir target

village="$(mktemp -d)/village"
target/debug/trust-share init "$village" --calculator-only
ask_calculator() {
    target/debug/outside-client "$village/attachment.json" \
        "$village/wallets/$1.json" target/debug/trust-calculator "$village"
}
ask_calculator mira
ask_calculator observer
```

Mira gets `42`. The second command exits unsuccessfully with `circuit permission denied`. The provider and client both report the refusal on standard error. The [lab setup](../../../tools/trust-lab/src/lib.rs) registered both identities. It allowed Mira to contact the calculator. The observer can read the same public attachment and launch exactly the same provider executable. Knowing the address buys no admission.

## Follow the call

Find the last branch of `query` in the client. This is the working call, with the two numbers already supplied.

```rust
let answer: i64 = with_channel(
    &peer,
    pins.role("network")?,
    &actor,
    pins.role("calculator")?,
    "addition/1",
    |channel| channel.call(Pattern::Query, &(19_i64, 23_i64)),
)?;
```

There are three separate inputs here.

- **Who do I expect?** [`Attachment::from_json`](../../../crates/trust-client/src/lib.rs) decodes a public role map obtained through a trusted channel. Each `role` lookup yields a GUID and public key. Inspect `"$village/attachment.json"` to find the roles. If somebody can replace the attachment, they can change whom you expect to answer.
- **Who am I?** The actor implements [`Signer`](../../../crates/trust-crypto/src/lib.rs). In this disposable village the client opens a wallet file. Keep that file private. The service sees the signed introduction. It never receives the wallet through this protocol.
- **How do I reach them?** [`with_channel`](../../../crates/trust-transport/src/lib.rs) starts the command in `peer` and connects its standard streams. The calculator receives the village path as its own argument. Choose this command locally. Running a command supplied in a link would let the sender execute a program on your machine.

[`Opening::begin` and `Opening::finish`](../../../crates/trust-protocol/src/lib.rs) connect those choices. Mira signs the network and service credentials, circuit and service profiles, and a fresh recipient key. The calculator signs a welcome bound to that exact request. Once the client verifies it, the closure sends an encrypted query. The tuple determines the request shape. The annotation `i64` tells the SDK how to decode success. The `?` propagates failure before the application uses the number. When the closure returns, the helper closes the pipes and waits for the child.

## Make the decision local

Build the [standalone seating client](../../applications/first-application.md#create-a-standalone-client) to take two counts from the command line. Parse each as `u32` and widen to `i64` for the query. Compare the returned total to 42. Try 19 and 24, then change the capacity to 43. The same service answer now supports a different decision. A negative count should fail before the provider starts.

For a participant installation, [configure the signing agent](../../applications/signing-agent.md#specify-applications-and-targets) for the executable. [`Agent::persona(Some(&authority), false)`](../../../src/agent.rs) selects a subject on the pinned network and resolves its current credential. Use that signer with [`Authority::channel`](../../../crates/trust-client/src/lib.rs) when the network advertises the service. The SDK resolves the requested profile and checks the resulting credential against your pin. A provider can move without your client accepting a different key.

[ADR 0008](../../decisions/0008-participant-client.md) explains the SDK boundary. The practical test is whether a new client can do its job using the same public requests as everyone else. If it needs a provider’s journal to tell whether the room is booked, the [service](services.md) still owes it an answer.
