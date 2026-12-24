# The cost of a visiting seat

In the [sponsorship trial](../../tests/acceptance/channels/sponsorship.rs) the workshop already has a directory, a group, a channel and a local synchronizer. Lee supplies his own workshop key. The cooperative confirms his application digest under the agreed purpose. Once admitted, Lee can open the water channel with the cooperative's network listener stopped.

## Provision once, then synchronize

The [independent vectors](../../interop/federation.py) use fixed test credentials and compact JSON. The workshop provisions a 1,269-byte signed mandate once. The table counts signed inputs delivered to the local adapter under that mandate and the separate group change it produces. Sizes vary with decimal byte values. Transport framing, local registration records and journal overhead are excluded.

| Action | Application | Sponsor evidence | Synchronizer request | Total input bytes | Local group change bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| First admission | 647 | 946 | 670 | 2,263 | 1,006 |
| Shorter term | 0 | 947 | 673 | 1,620 | 1,008 |
| Withdrawal | 0 | 946 | 671 | 1,617 | 1,000 |

First admission creates one local identity and one identity collection assignment. Repeating the request after a lost reply recovers the same signed visit and leaves one member at the same roster revision. Later updates reuse the private mapping. They change the seat without reissuing the identity or its circuit permissions. The two optional private continuity statements add 2,187 bytes and disclose the connection between both credentials to the verifier.

The workshop keeps both subjects, network pins, purpose, mandate, application and signed instructions in its private journal. Subscribers to group changes can correlate a local member, slot, serial and expiry. Closed slots retain their last serial to prevent replay. Direct members and visit slots together have a limit of 1,024, including closed slots. A long-lived visiting group can fill up even when few people remain eligible.

## Check disconnection

On 24 December 2026 the trial stopped the sponsor's network listener and compared its operators' traffic counters before and after three fresh channel opens. All three returned the workshop's signed definition and content key. The counters recorded zero foreign calls. The workshop still checked local circuit admission and group eligibility. These reads exercise authorization and key release. They exclude attachment transfer and cached playback.

The cooperative operator then signs a shorter visit and sends the amendment out of band. At the first Unix second past the deadline a fresh open must fail. The old longer term and the expired amendment both fail on replay. After reconnection a new revision renews the visit. The workshop then [selects another key for the cooperative’s GUID](../applications/federation.md#check-or-replace-a-peer-authority). Replaying the renewal and submitting a fresh withdrawal from the former key both fail. Lee still opens the channel under the approved local term. After the workshop explicitly selects the original key again, its withdrawal succeeds. A separate direct seat then survives withdrawal. Removing that last seat stops fresh reads. Lee keeps his identities and any bytes already obtained.

## Reproduce

Build current programs with the [offline launcher instructions](../../tests/sandbox/README.md). Run from the repository root.

```sh
python3 -B interop/federation.py | cmp - interop/federation.json
cargo test --locked --offline -p trust-tests --test authorization federation
cargo test --locked --offline -p trust-directory --lib peers::
cargo test --locked --offline -p trust-service-host --lib sponsorship
"$HOME/.local/bin/tn-ipc-test" spec features/network/federation.feature
```

Expect five scenarios and 30 steps. To count the signed documents individually, run

```sh
python3 -B - <<'PY'
import json
with open('interop/federation.json') as source:
    for name, value in json.load(source).items():
        documents = value if isinstance(value, list) else [value]
        print(name, [len(json.dumps(d, separators=(',', ':')).encode()) for d in documents])
PY
```

See the [operator guide](../applications/federation.md) and [ADR 0097](../decisions/0097-local-sponsorship.md).
